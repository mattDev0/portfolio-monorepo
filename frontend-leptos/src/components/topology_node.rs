use crate::components::EmojiIcon;
use leptos::prelude::*;

#[component]
pub fn TopologyNode(
    #[prop(into)] id: &'static str,
    #[prop(into)] icon: &'static str,
    #[prop(into)] title: &'static str,
    #[prop(into)] tech: &'static str,
    active_node: Signal<Option<&'static str>>,
    selected_node: ReadSignal<Option<&'static str>>,
    set_hovered_node: WriteSignal<Option<&'static str>>,
    set_selected_node: WriteSignal<Option<&'static str>>,
) -> impl IntoView {
    let is_active = move || active_node.get() == Some(id);

    let container_class = move || {
        if is_active() {
            match id {
                "rust" => {
                    "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-accent-orange)] bg-[var(--color-accent-orange-bg)]"
                }
                "java" => {
                    "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-accent)] bg-[var(--color-accent-bg)]"
                }
                "frontend" | "client" => {
                    "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-accent-gold)] bg-[var(--color-hover-bg-strong)]"
                }
                "k8s" => {
                    "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-accent-cyan)] bg-[var(--color-hover-bg-strong)]"
                }
                _ => {
                    "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-accent)] bg-[var(--color-accent-bg)]"
                }
            }
        } else {
            "w-full h-full p-2.5 sm:p-3 rounded-lg border flex flex-col items-center justify-center text-center transition-colors duration-150 cursor-pointer select-none border-[var(--color-border-primary)] bg-[var(--color-bg-surface)] hover:border-[var(--color-border-secondary)]"
        }
    };

    let title_class = move || {
        if is_active() {
            match id {
                "rust" => "text-xs font-semibold text-[var(--color-accent-orange)]",
                "frontend" | "client" => "text-xs font-semibold text-[var(--color-accent-gold)]",
                "k8s" => "text-xs font-semibold text-[var(--color-accent-cyan)]",
                _ => "text-xs font-semibold text-[var(--color-accent)]",
            }
        } else {
            "text-xs font-semibold text-[var(--color-text-secondary)]"
        }
    };

    view! {
        <button
            type="button"
            on:mouseenter=move |_| set_hovered_node.set(Some(id))
            on:mouseleave=move |_| set_hovered_node.set(None)
            on:focus=move |_| set_hovered_node.set(Some(id))
            on:blur=move |_| set_hovered_node.set(None)
            on:click=move |ev| {
                ev.stop_propagation();
                set_selected_node.update(|cur| *cur = if *cur == Some(id) { None } else { Some(id) });
            }
            aria-pressed=move || (selected_node.get() == Some(id)).to_string()
            class=container_class
        >
            <span class="text-base md:text-lg mb-1 text-[var(--color-text-secondary)]"><EmojiIcon glyph=icon /></span>
            <span class=title_class>{title}</span>
            <span class="text-[11px] text-[var(--color-text-muted)] mt-0.5">{tech}</span>
        </button>
    }
}

/// Labelled arrow between two nodes.
#[component]
pub fn TopologyLink(label: &'static str, class: &'static str) -> impl IntoView {
    view! {
        <span class=format!("{class} shrink-0 flex-col items-center gap-1 text-[var(--color-text-muted)]")>
            <span class="text-[11px] leading-none">{label}</span>
            <svg
                class="w-14 h-2"
                viewBox="0 0 56 8"
                fill="none"
                stroke="currentColor"
                stroke-width="1.25"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
            >
                <path d="M1 4h53M50.5 1 54 4l-3.5 3" />
            </svg>
        </span>
    }
}
