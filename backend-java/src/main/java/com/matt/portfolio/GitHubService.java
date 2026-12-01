package com.matt.portfolio;

import com.fasterxml.jackson.annotation.JsonIgnoreProperties;
import com.fasterxml.jackson.databind.ObjectMapper;
import org.springframework.stereotype.Service;
import org.springframework.web.client.RestTemplate;
import org.springframework.http.HttpEntity;
import org.springframework.http.HttpHeaders;
import org.springframework.http.HttpMethod;
import org.springframework.http.ResponseEntity;

import org.springframework.beans.factory.DisposableBean;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.web.client.HttpClientErrorException;
import org.springframework.web.client.HttpServerErrorException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.time.Clock;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

@Service
public class GitHubService implements DisposableBean {

    private static final Logger logger = LoggerFactory.getLogger(GitHubService.class);

    static final String REPOS_URL = "https://api.github.com/users/mattDev0/repos?type=owner&sort=pushed&per_page=4";
    static final int COMMITS_PER_REPO = 10;
    private static final int FEED_LIMIT = 4;

    @Value("${github.token:}")
    private String githubToken;

    @Value("${github.activity.deadline-ms:5000}")
    private long activityDeadlineMs;

    @Value("${github.activity.cache-ttl-ms:600000}")
    private long cacheTtlMs;

    @Value("${github.activity.retry-cooldown-ms:30000}")
    private long retryCooldownMs;

    private final RestTemplate restTemplate;
    private final ObjectMapper objectMapper;
    private final ExecutorService repoFetchPool = Executors.newFixedThreadPool(
        4,
        Thread.ofPlatform().daemon().name("github-fetch-", 0).factory()
    );
    private final Object refreshLock = new Object();
    private volatile CachedActivity cache;
    private volatile Instant nextRetryAt = Instant.EPOCH;
    private volatile Clock clock = Clock.systemUTC();

    private record CachedActivity(List<GitHubCommitActivity> commits, Instant fetchedAt) {}

    private record RepoFetchResult(List<GitHubCommitActivity> commits, boolean succeeded) {}

    private record FetchResult(List<GitHubCommitActivity> commits, boolean complete) {}

    @JsonIgnoreProperties(ignoreUnknown = true)
    public record RepoSummary(String name, boolean fork) {}

    @JsonIgnoreProperties(ignoreUnknown = true)
    public record CommitActor(String date) {}

    @JsonIgnoreProperties(ignoreUnknown = true)
    public record CommitInfo(String message, CommitActor author, CommitActor committer) {}

    @JsonIgnoreProperties(ignoreUnknown = true)
    public record GitHubUser(String login) {}

    @JsonIgnoreProperties(ignoreUnknown = true)
    public record CommitResponse(String sha, CommitInfo commit, GitHubUser author) {}

    public GitHubService(RestTemplate restTemplate, ObjectMapper objectMapper) {
        this.restTemplate = restTemplate;
        this.objectMapper = objectMapper;
    }

    @Override
    public void destroy() {
        repoFetchPool.shutdownNow();
    }

    private String fetchUrl(String url) {
        if (githubToken != null && !githubToken.trim().isEmpty()) {
            HttpHeaders headers = new HttpHeaders();
            headers.set("Authorization", "Bearer " + githubToken.trim());
            HttpEntity<String> entity = new HttpEntity<>(headers);
            try {
                ResponseEntity<String> response = restTemplate.exchange(url, HttpMethod.GET, entity, String.class);
                return response.getBody();
            } catch (HttpClientErrorException e) {
                int status = e.getStatusCode().value();
                if (status == 401 || status == 403 || status == 429) {
                    logger.warn("Authenticated request failed for url: {} ({}). Falling back to unauthenticated. Error: {}", url, e.getStatusCode(), e.getMessage());
                } else {
                    logger.warn("Authenticated request failed for url: {} ({}). Error: {}", url, e.getStatusCode(), e.getMessage());
                    return null;
                }
            } catch (HttpServerErrorException e) {
                logger.warn("Authenticated request failed for url: {} ({}). Error: {}", url, e.getStatusCode(), e.getMessage());
                return null;
            } catch (Exception e) {
                logger.warn("Authenticated request failed for url: {}. Error: {}", url, e.getMessage());
                return null;
            }
        }
        // Fallback or default to unauthenticated request
        try {
            return restTemplate.getForObject(url, String.class);
        } catch (Exception e) {
            logger.error("Unauthenticated request failed for url: {}. Error: {}", url, e.getMessage(), e);
            return null;
        }
    }

    static String commitDate(CommitInfo commit) {
        if (commit.committer() != null && commit.committer().date() != null && !commit.committer().date().isBlank()) {
            return commit.committer().date();
        }
        if (commit.author() != null && commit.author().date() != null && !commit.author().date().isBlank()) {
            return commit.author().date();
        }
        return "";
    }

    private static Instant parseInstant(String date) {
        if (date == null || date.isBlank()) {
            return Instant.EPOCH;
        }
        try {
            return OffsetDateTime.parse(date).toInstant();
        } catch (Exception e) {
            return Instant.EPOCH;
        }
    }

    /**
     * The line to show for a commit, or null to leave it out of the feed.
     * A "Merge pull request #N from ..." commit shows the pull request title, which
     * GitHub puts in the message body. "Merge branch ..." commits (updating a branch
     * from main) carry no new work, so they are skipped, as are merges of bot
     * branches (Dependabot, ImgBot) and ImgBot's own commits.
     */
    static String feedMessage(String fullMessage) {
        String[] lines = fullMessage.split("\\R");
        String first = lines[0].trim();
        if (first.startsWith("Merge pull request")) {
            if (isBotBranchMerge(first)) {
                return null;
            }
            for (int i = 1; i < lines.length; i++) {
                if (!lines[i].isBlank()) {
                    return lines[i].trim();
                }
            }
            return null;
        }
        if (first.startsWith("Merge branch") || first.startsWith("Merge remote-tracking branch")) {
            return null;
        }
        if (first.startsWith("[ImgBot]")) {
            return null;
        }
        return first;
    }

    private static boolean isBotBranchMerge(String firstLine) {
        int from = firstLine.indexOf(" from ");
        if (from < 0) {
            return false;
        }
        String source = firstLine.substring(from + 6).trim();
        String branch = source.contains("/") ? source.substring(source.indexOf('/') + 1) : source;
        return branch.startsWith("dependabot/") || branch.startsWith("imgbot");
    }

    static boolean isBotAuthor(CommitResponse item) {
        return item.author() != null && item.author().login() != null && item.author().login().endsWith("[bot]");
    }

    void setClock(Clock clock) {
        this.clock = clock;
    }

    void clearCache() {
        synchronized (refreshLock) {
            cache = null;
            nextRetryAt = Instant.EPOCH;
        }
    }

    private boolean isFresh(CachedActivity entry, Instant now) {
        return entry != null && cacheTtlMs > 0 && now.isBefore(entry.fetchedAt().plusMillis(cacheTtlMs));
    }

    private boolean isInRetryCooldown(CachedActivity entry, Instant now) {
        return entry != null && now.isBefore(nextRetryAt);
    }

    public List<GitHubCommitActivity> getRecentActivity() {
        Instant now = clock.instant();
        CachedActivity current = cache;
        if (isFresh(current, now) || isInRetryCooldown(current, now)) {
            return current.commits();
        }

        synchronized (refreshLock) {
            now = clock.instant();
            current = cache;
            if (isFresh(current, now) || isInRetryCooldown(current, now)) {
                return current.commits();
            }

            FetchResult result = fetchRecentActivity();
            Instant completedAt = clock.instant();

            if (result.complete() && !result.commits().isEmpty()) {
                List<GitHubCommitActivity> fresh = List.copyOf(result.commits());
                cache = new CachedActivity(fresh, completedAt);
                nextRetryAt = Instant.EPOCH;
                return fresh;
            }

            if (current != null) {
                nextRetryAt = completedAt.plusMillis(retryCooldownMs);
                logger.warn(
                    "Keeping cached GitHub activity after incomplete refresh (complete={}, commits={}); next retry in {} ms",
                    result.complete(), result.commits().size(), retryCooldownMs
                );
                return current.commits();
            }

            return result.commits();
        }
    }

    private RepoFetchResult commitsForRepo(RepoSummary repo) {
        try {
            String commitsUrl = "https://api.github.com/repos/mattDev0/" + repo.name() + "/commits?per_page=" + COMMITS_PER_REPO;
            String commitsJson = fetchUrl(commitsUrl);
            if (commitsJson == null) {
                return new RepoFetchResult(List.of(), false);
            }

            CommitResponse[] commits = objectMapper.readValue(commitsJson, CommitResponse[].class);
            if (commits == null) {
                return new RepoFetchResult(List.of(), false);
            }

            List<GitHubCommitActivity> repoCommits = new ArrayList<>();
            Set<String> seenMessages = new HashSet<>();
            for (CommitResponse item : commits) {
                if (item == null || item.commit() == null || item.commit().message() == null || isBotAuthor(item)) {
                    continue;
                }

                String message = feedMessage(item.commit().message());
                if (message == null || !seenMessages.add(message)) {
                    continue;
                }

                String sha = item.sha();
                String hash = (sha != null && sha.length() >= 7) ? sha.substring(0, 7) : "unknown";
                String date = commitDate(item.commit());

                repoCommits.add(new GitHubCommitActivity(
                    repo.name(),
                    message,
                    date,
                    hash
                ));
            }
            return new RepoFetchResult(repoCommits, true);
        } catch (Exception e) {
            logger.warn("Failed to parse commits for repo {}: {}", repo.name(), e.getMessage());
            return new RepoFetchResult(List.of(), false);
        }
    }

    private FetchResult fetchRecentActivity() {
        List<GitHubCommitActivity> recentCommits = new ArrayList<>();
        long startNanos = System.nanoTime();

        try {
            String rawReposJson = fetchUrl(REPOS_URL);
            if (rawReposJson == null) {
                return new FetchResult(List.of(), false);
            }

            RepoSummary[] repos = objectMapper.readValue(rawReposJson, RepoSummary[].class);
            if (repos == null) {
                return new FetchResult(List.of(), false);
            }

            List<CompletableFuture<RepoFetchResult>> futures = new ArrayList<>();
            for (RepoSummary repo : repos) {
                if (repo == null || repo.fork() || repo.name() == null || repo.name().isBlank()) {
                    continue;
                }
                futures.add(CompletableFuture.supplyAsync(() -> commitsForRepo(repo), repoFetchPool));
            }

            if (futures.isEmpty()) {
                return new FetchResult(List.of(), true);
            }

            boolean complete = true;
            long elapsedMs = TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - startNanos);
            long remainingMs = Math.max(0L, activityDeadlineMs - elapsedMs);
            try {
                CompletableFuture.allOf(futures.toArray(CompletableFuture[]::new))
                    .get(remainingMs, TimeUnit.MILLISECONDS);
            } catch (TimeoutException e) {
                complete = false;
                long finished = futures.stream()
                    .filter(f -> f.isDone() && !f.isCompletedExceptionally())
                    .count();
                logger.warn("GitHub commit fetch timed out after {} ms ({}/{} repos finished)",
                    activityDeadlineMs, finished, futures.size());
            } catch (InterruptedException e) {
                complete = false;
                Thread.currentThread().interrupt();
                logger.warn("Interrupted while waiting for GitHub commit fetches");
            } catch (ExecutionException e) {
                complete = false;
                logger.warn("GitHub commit fetch task failed: {}", e.getMessage());
            }

            for (CompletableFuture<RepoFetchResult> future : futures) {
                if (future.isDone() && !future.isCompletedExceptionally()) {
                    RepoFetchResult repoResult = future.join();
                    recentCommits.addAll(repoResult.commits());
                    if (!repoResult.succeeded()) {
                        complete = false;
                    }
                } else {
                    complete = false;
                    future.cancel(true);
                }
            }

            recentCommits.sort(Comparator.comparing((GitHubCommitActivity a) -> parseInstant(a.date())).reversed());
            return new FetchResult(recentCommits.stream().limit(FEED_LIMIT).toList(), complete);
        } catch (Exception e) {
            logger.error("Failed to fetch GitHub activity: {}", e.getMessage(), e);
            return new FetchResult(recentCommits, false);
        }
    }
}
