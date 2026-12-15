//! Navigation symbols share a 20-unit grid and inherit the row's ink.
use crate::state::Page;
use leptos::*;

pub(super) fn symbol(path: &'static str) -> impl IntoView {
    view! {
        <svg width="17" height="17" viewBox="0 0 20 20" fill="none"
            stroke="currentColor" stroke-width="1.55" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true">
            <path d=path />
        </svg>
    }
}

pub(super) fn page_symbol(page: Page) -> impl IntoView {
    symbol(match page {
        Page::Overview => "M3 3h5v7H3z M12 3h5v4h-5z M3 14h5v3H3z M12 11h5v6h-5z",
        Page::Models => "M10 2l7 4v8l-7 4-7-4V6z M3 6l7 4 7-4 M10 10v8",
        Page::Datasets => "M10 2l8 4-8 4-8-4z M2 10l8 4 8-4 M2 14l8 4 8-4",
        Page::Training => "M2 10h3l3-7 4 14 3-7h3",
        Page::Experiments => "M7 2h6 M8 2v6l-5 7q-1 2 1.5 2h11q2.5 0 1.5-2l-5-7V2 M6 11h8",
        Page::Evaluation => "M3 15a8 8 0 1 1 14 0 M9 12l5-5 M10 13a1 1 0 1 1-2 0 1 1 0 1 1 2 0",
        Page::Checkpoints => "M3 4v5h5 M3 9a7.2 7.2 0 1 1 1 5 M10 6v4l3 2",
        Page::Devices => "M5 4h10q1 0 1 1v10q0 1-1 1H5q-1 0-1-1V5q0-1 1-1 M8 8h4v4H8z M8 2v2m4-2v2M8 16v2m4-2v2M2 8h2m-2 4h2M16 8h2m-2 4h2",
        Page::Logs => "M3 5l5 5-5 5 M10 15h7",
        Page::Settings => "M2 6h3m4 0h9 M2 14h9m4 0h3 M9 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M15 14a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
        Page::About => "M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0 M10 9v5 M10 6v.3",
    })
}
