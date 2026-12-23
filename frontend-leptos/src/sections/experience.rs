use crate::components::SectionHeading;
use crate::config::PortfolioConfig;
use leptos::prelude::*;

#[component]
pub fn Experience(config: &'static PortfolioConfig) -> impl IntoView {
    view! {
        <section
            id="experience"
            class="reveal-in card-surface p-6 md:p-8 rounded-xl"
        >
            <SectionHeading eyebrow="History" title="Experience" />
            <div>
                {config.experience.iter().enumerate().map(|(i, exp)| {
                    let is_last = i + 1 == config.experience.len();
                    view! {
                        <div class="relative pl-6 pb-7 last:pb-0">
                            // Line from this dot down to the next one
                            {(!is_last).then(|| view! {
                                <div class="absolute left-0 top-3 -bottom-3 w-px bg-[var(--color-border-secondary)]"></div>
                            })}
                            <div class="absolute w-2.5 h-2.5 bg-[var(--color-accent)] rounded-full -left-[4.5px] top-[7px] ring-4 ring-[var(--color-bg-surface)]"></div>
                            <div class="flex flex-col sm:flex-row sm:items-baseline justify-between gap-1 mb-1.5">
                                <h4 class="text-[var(--color-text-primary)] font-semibold text-base">
                                    {exp.role.as_str()}
                                </h4>
                                <p class="text-[var(--color-text-tertiary)] text-xs sm:text-sm font-medium">
                                    {exp.company.as_str()}
                                </p>
                            </div>
                            <p class="text-[var(--color-text-tertiary)] text-sm leading-relaxed">
                                {exp.description.as_str()}
                            </p>
                        </div>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}
