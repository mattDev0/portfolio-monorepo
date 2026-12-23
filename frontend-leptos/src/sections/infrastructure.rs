use crate::components::{
    DotAccent, FeedDot, FeedPending, GitHubActivity, Icon, SectionHeading, Sparkline,
    SpotifyPlayer, StaleNotice, TopologyLink, TopologyNode,
};
use crate::constants::get_topology_info;
use crate::spotify::SpotifySignals;
use crate::telemetry::TelemetrySignals;
use leptos::prelude::*;
use portfolio_api_types::NetworkTarget;

#[component]
pub fn Infrastructure(telemetry: TelemetrySignals, spotify: SpotifySignals) -> impl IntoView {
    let (hovered_node, set_hovered_node) = signal(None::<&'static str>);
    let (selected_node, set_selected_node) = signal(Some("rust"));
    let active_topology_node =
        Signal::derive(move || hovered_node.get().or_else(|| selected_node.get()));

    let rust_status = telemetry.rust_status;
    let java_status = telemetry.java_status;
    let telemetry_history = telemetry.telemetry_history;
    let network_status = telemetry.network_status;
    let network_history = telemetry.network_history;
    let rust_health = telemetry.rust_health;
    let java_health = telemetry.java_health;
    let network_health = telemetry.network_health;

    let k8s_box_class = move || {
        if active_topology_node.get() == Some("k8s") {
            "md:flex-[2.5] w-full p-4 rounded-lg border border-dashed transition-colors duration-200 border-[var(--color-accent)] bg-[var(--color-accent-bg)] cursor-pointer"
        } else {
            "md:flex-[2.5] w-full p-4 rounded-lg border border-dashed transition-colors duration-200 border-[var(--color-border-secondary)] bg-[var(--color-bg-surface-deep)] cursor-pointer"
        }
    };

    view! {
        <section id="infrastructure" class="reveal-in space-y-6">
            <SectionHeading
                eyebrow="Observability"
                title="Live Infrastructure"
                subtitle="Real-time health telemetry and network architecture mapping my deployed systems."
            />

            // Architecture Topology - Full Width
            <div class="card-surface p-6 md:p-7 rounded-xl">
                <div class="border-b border-[var(--color-border-primary)] pb-3 mb-6">
                    <span class="text-[11px] font-medium text-[var(--color-text-muted)] uppercase tracking-[0.12em] font-mono">
                        "Deployment Topology"
                    </span>
                    <h4 class="text-base sm:text-lg font-bold text-[var(--color-text-primary)] tracking-tight mt-0.5">
                        "Microservices Architecture"
                    </h4>
                </div>

                <div class="flex flex-col gap-5">
                    // The diagram
                    <div class="w-full flex flex-col gap-5">
                        <div class="flex flex-col md:flex-row items-center md:items-stretch gap-3.5 justify-between">
                            // 1. Client Card
                            <div class="flex-1 w-full flex flex-col justify-center">
                                <TopologyNode
                                    id="client"
                                    icon="🌐"
                                    title="Client Browser"
                                    tech="Rust + Leptos"
                                    active_node=active_topology_node
                                    selected_node=selected_node
                                    set_hovered_node=set_hovered_node
                                    set_selected_node=set_selected_node
                                />
                            </div>

                            // Arrow Client -> Nginx
                            <div class="flex items-center justify-center">
                                <span class="md:hidden text-xs text-[var(--color-text-muted)]"><Icon name="arrow-down" /></span>
                                <TopologyLink label="HTTPS" class="hidden md:flex" />
                            </div>

                            // 2. Gateway Card (Firebase Hosting)
                            <div class="flex-1 w-full flex flex-col justify-center">
                                <TopologyNode
                                    id="nginx"
                                    icon="🛡️"
                                    title="Firebase Hosting"
                                    tech="Edge CDN & TLS"
                                    active_node=active_topology_node
                                    selected_node=selected_node
                                    set_hovered_node=set_hovered_node
                                    set_selected_node=set_selected_node
                                />
                            </div>

                            // Arrow Gateway -> Cloud Run
                            <div class="flex items-center justify-center">
                                <span class="md:hidden text-xs text-[var(--color-text-muted)]"><Icon name="arrow-down" /></span>
                                <TopologyLink label="Rewrite" class="hidden md:flex" />
                            </div>

                            // 3. Google Cloud Run (Serverless)
                            <div
                                on:mouseenter=move |_| set_hovered_node.set(Some("k8s"))
                                on:mouseleave=move |_| set_hovered_node.set(None)
                                on:click=move |_| {
                                    set_selected_node.update(|cur| *cur = if *cur == Some("k8s") { None } else { Some("k8s") });
                                }
                                class=k8s_box_class
                            >
                                <div class="flex justify-between items-center mb-3 gap-2">
                                    <span class="text-[11px] font-medium text-[var(--color-text-muted)] font-mono">
                                        "Google Cloud · us-central1"
                                    </span>
                                    <button
                                        type="button"
                                        on:mouseenter=move |_| set_hovered_node.set(Some("k8s"))
                                        on:mouseleave=move |_| set_hovered_node.set(None)
                                        on:focus=move |_| set_hovered_node.set(Some("k8s"))
                                        on:blur=move |_| set_hovered_node.set(None)
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            set_selected_node.update(|cur| *cur = if *cur == Some("k8s") { None } else { Some("k8s") });
                                        }
                                        aria-pressed=move || (selected_node.get() == Some("k8s")).to_string()
                                        class="shrink-0 whitespace-nowrap text-[11px] font-mono text-[var(--color-text-secondary)] bg-[var(--color-bg-tag)] hover:bg-[var(--color-hover-bg-strong)] border border-[var(--color-border-primary)] hover:border-[var(--color-border-secondary)] px-1.5 py-0.5 rounded cursor-pointer inline-flex items-center transition-colors"
                                    >
                                        <Icon name="cloud" class="w-3 h-3 mr-1" />"Cloud Run"
                                    </button>
                                </div>

                                <div class="grid grid-cols-1 min-[360px]:grid-cols-3 gap-2">
                                    <TopologyNode
                                        id="frontend"
                                        icon="🦀"
                                        title="Frontend Service"
                                        tech="Cloud Run"
                                        active_node=active_topology_node
                                        selected_node=selected_node
                                        set_hovered_node=set_hovered_node
                                        set_selected_node=set_selected_node
                                    />
                                    <TopologyNode
                                        id="rust"
                                        icon="🦀"
                                        title="Rust Service"
                                        tech="Cloud Run"
                                        active_node=active_topology_node
                                        selected_node=selected_node
                                        set_hovered_node=set_hovered_node
                                        set_selected_node=set_selected_node
                                    />
                                    <TopologyNode
                                        id="java"
                                        icon="☕"
                                        title="Java Service"
                                        tech="Cloud Run"
                                        active_node=active_topology_node
                                        selected_node=selected_node
                                        set_hovered_node=set_hovered_node
                                        set_selected_node=set_selected_node
                                    />
                                </div>
                            </div>
                        </div>

                        // Connections from Cloud Run to external services
                        <div class="flex flex-col md:flex-row gap-4 justify-between items-stretch">
                            // Arrow Rust -> Spotify
                            <div class="flex-1 bg-[var(--color-bg-surface-deep)] border border-[var(--color-border-primary)] rounded-lg p-3.5 flex flex-col justify-between">
                                <div class="flex justify-between items-center text-[11px] text-[var(--color-text-muted)] mb-2.5">
                                    <span>"Rust Gateway"</span>
                                    <span class="text-[var(--color-accent-orange)] font-mono">"Axum Outbound"</span>
                                </div>
                                <div class="flex items-center justify-between gap-2">
                                    <span class="shrink-0 text-[13px] font-semibold text-[var(--color-text-secondary)]">"Rust API"</span>
                                    <TopologyLink label="OAuth" class="flex" />
                                    <div class="flex-1 min-w-0 max-w-[220px]">
                                        <TopologyNode
                                            id="spotify"
                                            icon="🎵"
                                            title="Spotify API"
                                            tech="Web API v1"
                                            active_node=active_topology_node
                                            selected_node=selected_node
                                            set_hovered_node=set_hovered_node
                                            set_selected_node=set_selected_node
                                        />
                                    </div>
                                </div>
                            </div>

                            // Arrow Java -> GitHub
                            <div class="flex-1 bg-[var(--color-bg-surface-deep)] border border-[var(--color-border-primary)] rounded-lg p-3.5 flex flex-col justify-between">
                                <div class="flex justify-between items-center text-[11px] text-[var(--color-text-muted)] mb-2.5">
                                    <span>"Java Caching"</span>
                                    <span class="text-[var(--color-accent)] font-mono">"Spring Cacheable"</span>
                                </div>
                                <div class="flex items-center justify-between gap-2">
                                    <span class="shrink-0 text-[13px] font-semibold text-[var(--color-text-secondary)]">"Java API"</span>
                                    <TopologyLink label="REST" class="flex" />
                                    <div class="flex-1 min-w-0 max-w-[220px]">
                                        <TopologyNode
                                            id="github"
                                            icon="🐙"
                                            title="GitHub API"
                                            tech="v3 Public REST"
                                            active_node=active_topology_node
                                            selected_node=selected_node
                                            set_hovered_node=set_hovered_node
                                            set_selected_node=set_selected_node
                                        />
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    // Details of the hovered or selected node
                    <div class="w-full bg-[var(--color-bg-surface-elevated)] border border-[var(--color-border-primary)] rounded-lg p-5">
                        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-[var(--color-border-primary)] pb-2.5 mb-4">
                            <div class="flex items-center space-x-2">
                                <span class="inline-flex rounded-full h-2 w-2 bg-[var(--color-status-online)]"></span>
                                <h4 class="text-[13px] font-semibold text-[var(--color-text-secondary)]">
                                    "Topology Inspector"
                                </h4>
                            </div>
                            <p class="text-xs text-[var(--color-text-muted)]">"Hover or tap a node to inspect it"</p>
                        </div>

                        <div class="lg:min-h-[92px]">
                            {move || {
                                active_topology_node.get().and_then(get_topology_info).map(|info| view! {
                                    <div class="grid gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] lg:gap-8">
                                        <div class="space-y-2.5">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <span class="text-[15px] font-bold text-[var(--color-text-primary)]">
                                                    {info.title}
                                                </span>
                                                <span class="bg-[var(--color-bg-tag)] border border-[var(--color-border-primary)] text-[var(--color-text-secondary)] text-[11px] px-1.5 py-0.5 rounded font-mono shrink-0">
                                                    {info.badge}
                                                </span>
                                            </div>
                                            <dl class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 text-xs">
                                                <dt class="text-[var(--color-text-muted)]">"Engine"</dt>
                                                <dd class="text-[var(--color-text-secondary)]">{info.tech}</dd>
                                                <dt class="text-[var(--color-text-muted)]">"Protocol"</dt>
                                                <dd class="text-[var(--color-text-secondary)]">{info.protocol}</dd>
                                            </dl>
                                        </div>
                                        <p class="text-[var(--color-text-tertiary)] text-[13px] leading-relaxed">
                                            {info.description}
                                        </p>
                                    </div>
                                })
                            }}
                        </div>
                    </div>
                </div>
            </div>

            <GitHubActivity />

            // Live system telemetry & Spotify
            <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
                    // Rust Engine
                    <section class="card-surface p-5 rounded-xl relative">
                        <div class="absolute top-0 right-0 p-4 cursor-help group/tooltip">
                            <FeedDot health=rust_health accent=DotAccent::Orange />
                            <div class="absolute right-0 top-8 w-32 scale-0 group-hover/tooltip:scale-100 transition-transform duration-150 origin-top-right rounded-md bg-[var(--color-bg-surface-elevated)] border border-[var(--color-border-secondary)] p-2 text-center text-[10px] text-[var(--color-text-primary)] font-mono shadow-md z-20">
                                "Live Axum Service"
                            </div>
                        </div>
                        <h3 class="text-base font-bold text-[var(--color-text-primary)] mb-0.5 tracking-tight font-sans">
                            "Rust Engine"
                        </h3>
                        <p class="text-xs text-[var(--color-text-muted)] font-sans mb-4 pr-6">
                            "Low-level OS telemetry & Spotify API gateway"
                        </p>
                        <StaleNotice health=rust_health />

                        {move || {
                            if let Some(rust) = rust_status.get() {
                                let cpu_points = telemetry_history.get().into_iter().map(|h| h.cpu).collect::<Vec<_>>();
                                let mem_points = telemetry_history.get().into_iter().map(|h| h.memory).collect::<Vec<_>>();
                                let cpu_str = format!("{:.1}%", rust.cpu_usage_percent);
                                let cpu_width = format!("width: {}%", rust.cpu_usage_percent);

                                view! {
                                    <div class="font-mono text-xs space-y-3.5 mt-2">
                                        <div class="flex justify-between border-b border-[var(--color-border-primary)] pb-2">
                                            <span class="text-[var(--color-text-muted)] font-sans">"OS"</span>
                                            <span class="text-[var(--color-text-primary)] font-medium">{rust.os_info}</span>
                                        </div>

                                        <div class="border-b border-[var(--color-border-primary)] pb-2">
                                            <div class="flex justify-between items-center mb-1.5">
                                                <span class="text-[var(--color-text-muted)] font-sans">"CPU utilization"</span>
                                                <div class="flex items-center space-x-3">
                                                    <Sparkline data=Signal::derive(move || cpu_points.clone()) color="var(--color-accent-orange)" max=100.0 />
                                                    <span class="text-[var(--color-accent-orange)] font-semibold">
                                                        {cpu_str}
                                                    </span>
                                                </div>
                                            </div>
                                            <div class="w-full h-1.5 bg-[var(--color-bg-progress-track)] rounded-full overflow-hidden">
                                                <div
                                                    class="h-full bg-[var(--color-accent-orange)] transition-all duration-700 ease-out"
                                                    style=cpu_width
                                                ></div>
                                            </div>
                                        </div>

                                        <div class="flex justify-between border-b border-[var(--color-border-primary)] pb-2">
                                            <span class="text-[var(--color-text-muted)] font-sans">"Threads"</span>
                                            <span class="text-[var(--color-text-primary)] font-medium">
                                                {format!("{} Logical Cores", rust.cpu_core_count)}
                                            </span>
                                        </div>
                                        <div class="flex justify-between items-center">
                                            <span class="text-[var(--color-text-muted)] font-sans">"Memory"</span>
                                            <div class="flex items-center space-x-3">
                                                <Sparkline data=Signal::derive(move || mem_points.clone()) color="var(--color-accent-amber)" max=100.0 />
                                                <span class="text-[var(--color-text-primary)] font-medium">
                                                    {format!("{} MB / {} MB", rust.memory_used_mb, rust.memory_total_mb)}
                                                </span>
                                            </div>
                                        </div>
                                    </div>
                                }.into_any()
                            } else {
                                view! { <FeedPending health=rust_health label="Handshake pending..." /> }.into_any()
                            }
                        }}
                    </section>

                    // Java Infrastructure
                    <section class="card-surface p-5 rounded-xl relative">
                        <div class="absolute top-0 right-0 p-4 cursor-help group/tooltip">
                            <FeedDot health=java_health accent=DotAccent::Online />
                            <div class="absolute right-0 top-8 w-32 scale-0 group-hover/tooltip:scale-100 transition-transform duration-150 origin-top-right rounded-md bg-[var(--color-bg-surface-elevated)] border border-[var(--color-border-secondary)] p-2 text-center text-[10px] text-[var(--color-text-primary)] font-mono shadow-md z-20">
                                "Live Spring Service"
                            </div>
                        </div>
                        <h3 class="text-base font-bold text-[var(--color-text-primary)] mb-0.5 tracking-tight font-sans">
                            "Java Infrastructure"
                        </h3>
                        <p class="text-xs text-[var(--color-text-muted)] font-sans mb-4 pr-6">
                            "Spring Cache engine driving GitHub API events"
                        </p>
                        <StaleNotice health=java_health />

                        {move || {
                            if let Some(java) = java_status.get() {
                                view! {
                                    <div class="font-mono text-xs space-y-3.5 mt-2">
                                        <div class="flex justify-between border-b border-[var(--color-border-primary)] pb-2">
                                            <span class="text-[var(--color-text-muted)] font-sans">"Version"</span>
                                            <span class="text-[var(--color-text-primary)] font-medium">{java.engine}</span>
                                        </div>
                                        <div class="flex justify-between border-b border-[var(--color-border-primary)] pb-2">
                                            <span class="text-[var(--color-text-muted)] font-sans">"Uptime"</span>
                                            <span class="text-[var(--color-accent)] font-semibold">
                                                {format!("{}h {}m", java.uptime_hours, java.uptime_minutes)}
                                            </span>
                                        </div>
                                        <div class="flex justify-between border-b border-[var(--color-border-primary)] pb-2">
                                            <span class="text-[var(--color-text-muted)] font-sans">"Active threads"</span>
                                            <span class="text-[var(--color-text-primary)] font-medium">
                                                {format!("{} Threads", java.active_threads)}
                                            </span>
                                        </div>
                                        <div class="flex justify-between">
                                            <span class="text-[var(--color-text-muted)] font-sans">"JVM memory"</span>
                                            <span class="text-[var(--color-text-primary)] font-medium">
                                                {format!("{} MB / {} MB", java.jvm_memory_used_mb, java.jvm_memory_total_mb)}
                                            </span>
                                        </div>
                                    </div>
                                }.into_any()
                            } else {
                                view! { <FeedPending health=java_health label="Handshake pending..." /> }.into_any()
                            }
                        }}
                    </section>

                    // Network Telemetry
                    <section class="card-surface p-5 rounded-xl relative">
                        <div class="absolute top-0 right-0 p-4 cursor-help group/tooltip">
                            <FeedDot health=network_health accent=DotAccent::Online />
                            <div class="absolute right-0 top-8 w-32 scale-0 group-hover/tooltip:scale-100 transition-transform duration-150 origin-top-right rounded-md bg-[var(--color-bg-surface-elevated)] border border-[var(--color-border-secondary)] p-2 text-center text-[10px] text-[var(--color-text-primary)] font-mono shadow-md z-20">
                                "TCP handshake probes"
                            </div>
                        </div>
                        <h3 class="text-base font-bold text-[var(--color-text-primary)] mb-0.5 tracking-tight font-sans">
                            "Network Telemetry"
                        </h3>
                        <p class="text-xs text-[var(--color-text-muted)] font-sans mb-4 pr-6">
                            "Live round-trip latency, timed by the Rust API with TCP handshakes"
                        </p>
                        <StaleNotice health=network_health />

                        {move || {
                            if let Some(net) = network_status.get() {
                                let google_hist = network_history.get().into_iter().map(|h| h.google_dns).collect::<Vec<_>>();
                                let cloudflare_hist = network_history.get().into_iter().map(|h| h.cloudflare_dns).collect::<Vec<_>>();
                                let aws_hist = network_history.get().into_iter().map(|h| h.aws_us_east).collect::<Vec<_>>();

                                view! {
                                    <div class="font-mono text-xs divide-y divide-[var(--color-border-primary)]">
                                        <NetworkRow target=net.google_dns history=google_hist />
                                        <NetworkRow target=net.cloudflare_dns history=cloudflare_hist />
                                        <NetworkRow target=net.aws_us_east history=aws_hist />
                                    </div>
                                }.into_any()
                            } else {
                                view! { <FeedPending health=network_health label="Ping diagnostics pending..." /> }.into_any()
                            }
                        }}
                    </section>

                    // Live Spotify Session via Rust
                    <SpotifyPlayer
                        spotify_data=spotify.spotify_data
                        local_progress_ms=spotify.local_progress_ms
                        spotify_health=spotify.spotify_health
                    />
            </div>
        </section>
    }
}

/// One probed target: name and address, latency history, latest latency.
#[component]
fn NetworkRow(target: NetworkTarget, history: Vec<f32>) -> impl IntoView {
    let dot_class = if target.status == "online" {
        "h-2 w-2 shrink-0 rounded-full bg-[var(--color-status-online)]"
    } else {
        "h-2 w-2 shrink-0 rounded-full bg-[var(--color-status-error)]"
    };

    view! {
        <div class="flex items-center justify-between gap-4 py-2.5 first:pt-0 last:pb-0">
            <div class="flex items-center gap-2.5 min-w-0">
                <span class=dot_class></span>
                <div class="min-w-0">
                    <p class="text-[var(--color-text-primary)] truncate">{target.name}</p>
                    <p class="text-[11px] text-[var(--color-text-muted)] truncate">{target.target}</p>
                </div>
            </div>
            <div class="flex items-center gap-3 shrink-0">
                <Sparkline data=Signal::derive(move || history.clone()) color="var(--color-accent)" />
                <span class="text-[var(--color-text-primary)] font-semibold w-16 text-right whitespace-nowrap">
                    {format!("{} ms", target.latency_ms)}
                </span>
            </div>
        </div>
    }
}
