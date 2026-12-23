use crate::components::SectionHeading;
use crate::config::PortfolioConfig;
use leptos::prelude::*;

#[component]
pub fn Skills(config: &'static PortfolioConfig) -> impl IntoView {
    view! {
        <section
            id="skills"
            class="reveal-in card-surface p-6 md:p-8 rounded-xl"
        >
            <SectionHeading eyebrow="Stack" title="Technical Skills" />
            <div class="divide-y divide-[var(--color-border-primary)]">
                {config.skills.categories().into_iter().map(|(category, skills)| {
                    view! {
                        <div class="grid gap-2.5 md:grid-cols-[200px_minmax(0,1fr)] md:gap-6 py-4 first:pt-0 last:pb-0">
                            <h4 class="text-sm font-semibold text-[var(--color-text-primary)] md:pt-0.5">
                                {category}
                            </h4>
                            <div class="flex flex-wrap gap-1.5">
                                {skills.iter().map(|skill| {
                                    view! {
                                        <span class="bg-[var(--color-bg-tag)] border border-[var(--color-border-primary)] text-[var(--color-text-secondary)] font-mono text-xs px-2.5 py-1 rounded-md">
                                            {skill.as_str()}
                                        </span>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}
