use crate::components::{EmojiIcon, Icon, SectionHeading};
use crate::config::{PortfolioConfig, ProjectItem, project_link_label};
use leptos::prelude::*;

#[component]
pub fn Projects(
    config: &'static PortfolioConfig,
    selected_tech: Signal<Option<String>>,
    set_selected_tech: WriteSignal<Option<String>>,
    set_show_case_study: WriteSignal<bool>,
    filter_tags: Vec<String>,
) -> impl IntoView {
    let devops_project = config
        .projects
        .iter()
        .find(|p| p.title == "DevOps Control Center")
        .expect("DevOps Control Center project not found in config");

    let toggle_tech = move |tech: &str| {
        if selected_tech.get().as_deref() == Some(tech) {
            set_selected_tech.set(None);
        } else {
            set_selected_tech.set(Some(tech.to_string()));
        }
    };

    let known_tags = StoredValue::new(filter_tags.clone());

    view! {
        <section id="projects" class="reveal-in space-y-5">
            <SectionHeading eyebrow="Selected Work" title="Projects" />

            // Project Filter Controls
            <div class="flex flex-wrap gap-2" role="group" aria-label="Filter projects by technology">
                <button
                    type="button"
                    aria-pressed=move || selected_tech.get().is_none().to_string()
                    on:click=move |_| set_selected_tech.set(None)
                    class=move || filter_class(selected_tech.get().is_none())
                >
                    "All"
                </button>
                {filter_tags.into_iter().map(|tag| {
                    let label = tag.clone();
                    let tag_for_click = tag.clone();
                    let is_active = move || selected_tech.get().as_ref() == Some(&tag);
                    let is_pressed = is_active.clone();
                    view! {
                        <button
                            type="button"
                            aria-pressed=move || is_pressed().to_string()
                            on:click=move |_| toggle_tech(&tag_for_click)
                            class=move || filter_class(is_active())
                        >
                            {label}
                        </button>
                    }
                }).collect_view()}
                // A tag picked on a card that has no button of its own above
                {move || {
                    selected_tech
                        .get()
                        .filter(|tag| !known_tags.with_value(|known| known.contains(tag)))
                        .map(|tag| view! {
                            <button
                                type="button"
                                aria-label=format!("Clear the {tag} filter")
                                on:click=move |_| set_selected_tech.set(None)
                                class=format!("{} inline-flex items-center gap-1.5", filter_class(true))
                            >
                                <span>{tag.clone()}</span>
                                <Icon name="x" class="w-3 h-3" />
                            </button>
                        })
                }}
            </div>

            // Featured Card + Grid Layout
            <div class="space-y-5">
                // Featured Card: DevOps Control Center
                {move || {
                    let current_filter = selected_tech.get();
                    let matches_devops = match &current_filter {
                        None => true,
                        Some(f) => devops_project.tech.contains(f),
                    };

                    if matches_devops {
                        Some(view! {
                            <div class="card-surface p-6 md:p-7 rounded-xl border-[var(--color-border-secondary)]">
                                <div class="flex flex-col lg:flex-row lg:items-center gap-6 lg:gap-8">
                                    <div class="flex-1 min-w-0 space-y-3.5">
                                        <p class="font-mono text-[11px] font-medium text-[var(--color-accent)] uppercase tracking-[0.12em]">
                                            "Featured"
                                        </p>
                                        <h4 class="text-xl md:text-2xl font-bold text-[var(--color-text-primary)] tracking-tight">
                                            {devops_project.title.as_str()}
                                        </h4>
                                        <p class="text-[var(--color-text-secondary)] text-sm sm:text-[15px] leading-relaxed">
                                            {devops_project.description.as_str()}
                                        </p>
                                        {render_tags(devops_project, selected_tech, toggle_tech)}
                                        <div class="flex flex-wrap gap-2 pt-1.5">
                                            <button
                                                type="button"
                                                on:click=move |_| set_show_case_study.set(true)
                                                class="w-full sm:w-auto px-3.5 py-2 bg-[var(--color-accent-solid)] border border-[var(--color-accent-solid)] hover:bg-[var(--color-accent-solid-hover)] text-white rounded-lg text-[13px] font-semibold transition-colors duration-200 cursor-pointer inline-flex items-center justify-center gap-1.5"
                                            >
                                                <EmojiIcon glyph="⚙️" />
                                                <span>"System Design & Demo"</span>
                                            </button>
                                            {render_links(devops_project, "Incident Write-ups")}
                                        </div>
                                    </div>

                                    <a
                                        href="https://devops.mattdev0.tech"
                                        target="_blank"
                                        rel="noopener noreferrer"
                                        aria-label="Open the live DevOps Control Center dashboard"
                                        class="block lg:w-[380px] shrink-0 rounded-lg overflow-hidden border border-[var(--color-border-secondary)] hover:border-[var(--color-border-tertiary)] transition-colors duration-200"
                                    >
                                        <img
                                            src="/dcc-overview-e43bacd8.webp"
                                            width="960"
                                            height="467"
                                            loading="lazy"
                                            alt="DevOps Control Center overview: agent status, running containers, and CPU and memory charts"
                                            class="block w-full h-auto"
                                        />
                                    </a>
                                </div>
                            </div>
                        })
                    } else {
                        None
                    }
                }}

                // Other Projects Grid
                <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
                    {move || {
                        let current_filter = selected_tech.get();
                        config.projects
                            .iter()
                            .filter(|p| p.title != "DevOps Control Center")
                            .filter(move |p| {
                                match &current_filter {
                                    None => true,
                                    Some(f) => p.tech.contains(f),
                                }
                            })
                            .map(|project| {
                                render_project_card(project, selected_tech, toggle_tech)
                            })
                            .collect_view()
                    }}
                </div>
            </div>
        </section>
    }
}

fn render_project_card<F>(
    project: &'static ProjectItem,
    selected_tech: Signal<Option<String>>,
    toggle_tech: F,
) -> impl IntoView
where
    F: Fn(&str) + Copy + 'static,
{
    let emoji = if project.title.contains("Flutter") || project.title.contains("Crispshot") {
        "📱"
    } else if project.title.contains("StatiXOS") {
        "🔧"
    } else if project.title.contains("Portfolio") {
        "🌐"
    } else if project.title.contains("WSL") {
        "🖥️"
    } else if project.title.contains("GitOps") {
        "☸️"
    } else {
        "📁"
    };

    let title = &project.title;
    let description = &project.description;

    let is_card_matched = move || {
        selected_tech
            .get()
            .as_ref()
            .map(|f| project.tech.contains(f))
            .unwrap_or(false)
    };

    let card_class = move || {
        if is_card_matched() {
            "card-surface p-6 rounded-xl border-[var(--color-accent-border)] transition-colors duration-200 flex flex-col justify-between md:[&:last-child:nth-child(odd)]:col-span-2"
        } else {
            "card-surface p-6 rounded-xl hover:border-[var(--color-border-secondary)] transition-colors duration-200 flex flex-col justify-between md:[&:last-child:nth-child(odd)]:col-span-2"
        }
    };

    view! {
        <div class=card_class>
            <div>
                <div class="flex items-center space-x-2 mb-2">
                    <span class="text-base text-[var(--color-accent)]"><EmojiIcon glyph=emoji /></span>
                    <h4 class="text-base sm:text-lg font-bold text-[var(--color-text-primary)] tracking-tight">
                        {title.as_str()}
                    </h4>
                </div>
                <p class="text-[var(--color-text-tertiary)] text-sm leading-relaxed mb-5">
                    {description.as_str()}
                </p>
            </div>
            <div class="space-y-4">
                {render_tags(project, selected_tech, toggle_tech)}
                <div class="flex flex-wrap gap-2">
                    {render_links(project, "Incident Write-up")}
                </div>
            </div>
        </div>
    }
}

fn filter_class(active: bool) -> &'static str {
    if active {
        "shrink-0 whitespace-nowrap px-3 py-1.5 rounded-md font-mono text-xs font-medium border transition-colors duration-200 cursor-pointer bg-[var(--color-accent-solid)] border-[var(--color-accent-solid)] text-white"
    } else {
        "shrink-0 whitespace-nowrap px-3 py-1.5 rounded-md font-mono text-xs font-medium border transition-colors duration-200 cursor-pointer bg-[var(--color-bg-surface)] border-[var(--color-border-primary)] text-[var(--color-text-tertiary)] hover:text-[var(--color-hover-text)] hover:border-[var(--color-border-secondary)]"
    }
}

/// Tech tags of a project. Each one filters the list when clicked.
fn render_tags<F>(
    project: &'static ProjectItem,
    selected_tech: Signal<Option<String>>,
    toggle_tech: F,
) -> impl IntoView
where
    F: Fn(&str) + Copy + 'static,
{
    view! {
        <div class="flex flex-wrap gap-1.5">
            {project.tech.iter().map(|tech| {
                let tech_str = tech.as_str();
                let is_active = move || selected_tech.get().as_deref() == Some(tech_str);
                let tag_class = move || {
                    if is_active() {
                        "border font-mono text-[11px] px-2 py-0.5 rounded-md cursor-pointer transition-colors duration-150 bg-[var(--color-bg-tag-active)] border-[var(--color-accent-border)] text-[var(--color-accent)]"
                    } else {
                        "border font-mono text-[11px] px-2 py-0.5 rounded-md cursor-pointer transition-colors duration-150 bg-[var(--color-bg-tag)] border-transparent text-[var(--color-text-secondary)] hover:text-[var(--color-hover-text)] hover:border-[var(--color-border-secondary)]"
                    }
                };
                view! {
                    <button
                        type="button"
                        aria-pressed=move || is_active().to_string()
                        on:click=move |_| toggle_tech(tech_str)
                        class=tag_class
                    >
                        {tech_str}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

/// Repository link, plus the incident write-up link when the project has one.
fn render_links(project: &'static ProjectItem, incidents_label: &'static str) -> impl IntoView {
    let links = [
        Some((project_link_label(project), project.link.as_str())),
        project
            .incidents_link
            .as_deref()
            .map(|url| (incidents_label, url)),
    ];

    links
        .into_iter()
        .flatten()
        .map(|(label, url)| {
            view! {
                <a
                    href=url
                    target="_blank"
                    rel="noopener noreferrer"
                    class="flex-1 sm:flex-none justify-center whitespace-nowrap px-3 sm:px-3.5 py-2 border border-[var(--color-border-secondary)] rounded-lg text-[13px] font-medium text-[var(--color-text-primary)] hover:text-[var(--color-accent)] hover:border-[var(--color-accent-border)] hover:bg-[var(--color-accent-bg)] inline-flex items-center gap-1.5 transition-colors duration-200"
                >
                    <span>{label}</span>
                    <span aria-hidden="true">"→"</span>
                </a>
            }
        })
        .collect_view()
}
