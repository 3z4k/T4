//! Application shell: grouped sidebar, contextual top bar, status bar and the
//! global command palette.

use leptos::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::components::{Icon, Logo, ToastHost};
use crate::pages::PageView;
use crate::state::{AppCtx, NavGroup, Page};

fn save_ui(ctx: AppCtx) {
    let mut settings = ctx.settings.get_untracked();
    settings.sidebar_collapsed = ctx.sidebar_collapsed.get_untracked();
    settings.sidebar_width = ctx.sidebar_width.get_untracked() as f32;
    ctx.settings.set(settings.clone());
    spawn_local(async move {
        let _ = api::save_settings(settings).await;
    });
}

#[component]
pub fn AppShell() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let resizing = create_rw_signal(false);
    let start_x = create_rw_signal(0.0);
    let start_w = create_rw_signal(196.0);

    if let Some(window) = web_sys::window() {
        let handler =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
                let meta = ev.meta_key() || ev.ctrl_key();
                let key = ev.key();
                if meta && key.eq_ignore_ascii_case("k") {
                    ev.prevent_default();
                    ctx.command_open.update(|v| *v = !*v);
                    return;
                }
                if meta && key.eq_ignore_ascii_case("b") {
                    ev.prevent_default();
                    ctx.sidebar_collapsed.update(|v| *v = !*v);
                    save_ui(ctx);
                    return;
                }
                if meta {
                    if let Some(page) = Page::ALL
                        .into_iter()
                        .find(|p| p.shortcut() == Some(key.as_str()))
                    {
                        ev.prevent_default();
                        ctx.navigate(page);
                    }
                }
                if key == "Escape" {
                    ctx.command_open.set(false);
                }
            });
        let _ =
            window.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
        handler.forget();
    }

    let on_move = move |ev: web_sys::PointerEvent| {
        if resizing.get_untracked() {
            let delta = ev.client_x() as f64 - start_x.get_untracked();
            let width = (start_w.get_untracked() + delta).clamp(172.0, 260.0);
            ctx.sidebar_width.set(width);
        }
    };
    let on_up = move |_| {
        if resizing.get_untracked() {
            resizing.set(false);
            save_ui(ctx);
        }
    };

    view! {
        <div class="app" on:pointermove=on_move on:pointerup=on_up>
            <Sidebar resizing=resizing start_x=start_x start_w=start_w />
            <div class="main">
                <Topbar />
                <main class="content">
                    {move || {
                        if ctx.ready.get() {
                            view! { <PageView /> }.into_view()
                        } else {
                            view! {
                                <div class="boot">
                                    <Logo width=52 />
                                    <div class="boot-text">"Starting the T4 engine…"</div>
                                </div>
                            }
                                .into_view()
                        }
                    }}
                </main>
            </div>
            <CommandPalette />
            <ToastHost />
        </div>
    }
}

#[component]
fn Sidebar(
    resizing: RwSignal<bool>,
    start_x: RwSignal<f64>,
    start_w: RwSignal<f64>,
) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let width = move || {
        if ctx.sidebar_collapsed.get() {
            52.0
        } else {
            ctx.sidebar_width.get().clamp(172.0, 260.0)
        }
    };
    let nav_btn = move |page: Page, right_tag: Option<String>| {
        view! {
            <button
                class="nav-item"
                class:active=move || ctx.page.get() == page
                aria-label=page.title()
                data-tip=move || {
                    if ctx.sidebar_collapsed.get() {
                        match page.shortcut() {
                            Some(k) => format!("{}  ⌘{k}", page.title()),
                            None => page.title().to_string(),
                        }
                    } else {
                        String::new()
                    }
                }
                aria-current=move || (ctx.page.get() == page).to_string()
                on:click=move |_| ctx.navigate(page)
            >
                <span class="nav-icon"><Icon name=page.icon() size=14 /></span>
                <span class="nav-label" class:hide=move || ctx.sidebar_collapsed.get()>
                    {page.title()}
                </span>
                {if page == Page::Training {
                    view! {
                        <Show when=move || ctx.active_run()>
                            <span class="nav-live-dot" title="Training active"></span>
                        </Show>
                    }.into_view()
                } else {
                    ().into_view()
                }}
                {if let Some(tag) = right_tag {
                    view! {
                        <span class="nav-tag" class:hide=move || ctx.sidebar_collapsed.get()>
                            {tag}
                        </span>
                    }.into_view()
                } else {
                    page.shortcut().map(|k| {
                        view! {
                            <span class="nav-kbd" class:hide=move || ctx.sidebar_collapsed.get()>
                                {format!("⌘{k}")}
                            </span>
                        }
                    }).into_view()
                }}
            </button>
        }
    };

    let group_block = move |group: NavGroup| {
        let collapsed = move || ctx.sidebar_collapsed.get();
        view! {
            <div class="nav-group">
                <div class="nav-group-label" class:hide=collapsed>
                    {group.label()}
                </div>
                <For
                    each=move || Page::ALL.into_iter().filter(move |p| p.group() == group)
                    key=|p| p.slug()
                    let:page
                >
                    {nav_btn(page, None)}
                </For>
            </div>
        }
    };

    view! {
        <aside
            class="sidebar"
            class:collapsed=move || ctx.sidebar_collapsed.get()
            style=move || format!("width:{:.0}px", width())
        >
            <div class="mac-title-spacer" data-tauri-drag-region=""></div>
            <div class="brand" data-tauri-drag-region="">
                <div class="brand-left">
                    <div class="brand-logo"><Logo width=20 /></div>
                    <div class="brand-text" class:hide=move || ctx.sidebar_collapsed.get()>
                        <strong>"T4 Studio"</strong>
                    </div>
                </div>
                <button
                    class="icon-btn side-collapse"
                    class:hide=move || ctx.sidebar_collapsed.get()
                    title="Collapse sidebar (⌘B)"
                    aria-label="Collapse sidebar"
                    on:click=move |_| {
                        ctx.sidebar_collapsed.update(|v| *v = !*v);
                        save_ui(ctx);
                    }
                >
                    <Icon name="panel-left" size=14 />
                </button>
            </div>

            <div class="side-quick">
                <button
                    class="side-new-btn"
                    title="New training run (⌘4)"
                    on:click=move |_| ctx.navigate(Page::Training)
                >
                    <span class="nav-icon"><Icon name="t-run" size=12 /></span>
                    <span class="side-new-label" class:hide=move || ctx.sidebar_collapsed.get()>"New run"</span>
                    <span class="nav-kbd" class:hide=move || ctx.sidebar_collapsed.get()>"⌘4"</span>
                </button>
            </div>

            <nav class="nav" aria-label="Primary">
                {[NavGroup::Workspace, NavGroup::Tools].into_iter().map(group_block).collect_view()}
            </nav>

            <div class="sidebar-bottom">
                {nav_btn(Page::Settings, None)}
                {nav_btn(Page::About, Some(format!("v{}", env!("CARGO_PKG_VERSION"))))}
                <Show when=move || ctx.sidebar_collapsed.get()>
                    <button
                        class="nav-item"
                        data-tip="Expand  ⌘B"
                        aria-label="Expand sidebar"
                        on:click=move |_| {
                            ctx.sidebar_collapsed.update(|v| *v = !*v);
                            save_ui(ctx);
                        }
                    >
                        <span class="nav-icon"><Icon name="panel-left" size=14 /></span>
                    </button>
                </Show>
            </div>

            <div
                class="resizer"
                class:hide=move || ctx.sidebar_collapsed.get()
                on:pointerdown=move |ev: web_sys::PointerEvent| {
                    ev.prevent_default();
                    resizing.set(true);
                    start_x.set(ev.client_x() as f64);
                    start_w.set(ctx.sidebar_width.get_untracked());
                }
            ></div>
        </aside>
    }
}

#[component]
fn Topbar() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let live_pct = move || {
        let st = ctx.status.get();
        if st.total_steps == 0 || !matches!(st.state.as_str(), "running" | "paused" | "starting") {
            0.0
        } else {
            (st.step as f64 / st.total_steps as f64 * 100.0).clamp(0.0, 100.0)
        }
    };
    let live_summary = move || {
        let st = ctx.status.get();
        if !matches!(st.state.as_str(), "running" | "paused" | "starting") {
            return None;
        }
        let loss = st.loss.map(|v| format!("loss {v:.4}")).unwrap_or_default();
        let tps = st
            .tokens_per_sec
            .map(|v| format!("{v:.0} tok/s"))
            .unwrap_or_default();
        let mut parts = vec![format!("{}/{}", st.step, st.total_steps)];
        if !loss.is_empty() {
            parts.push(loss);
        }
        if !tps.is_empty() {
            parts.push(tps);
        }
        Some(parts.join(" · "))
    };
    view! {
        <header class="topbar" data-tauri-drag-region="">
            <div class="crumbs" aria-label="Breadcrumb" data-tauri-drag-region="">
                <span class="crumb-root">{move || ctx.page.get().group().label()}</span>
                <span class="crumb-sep">"/"</span>
                <span class="crumb-current">{move || ctx.page.get().title()}</span>
            </div>
            <div class="topbar-actions">
                {move || {
                    live_summary().map(|summary| {
                        view! {
                            <button
                                class="topbar-live-pill mono"
                                title="Jump to active training run"
                                on:click=move |_| ctx.navigate(Page::Training)
                            >
                                <span class="dot running"></span>
                                <span>{summary}</span>
                            </button>
                        }
                    })
                }}
                <button
                    class="search-trigger"
                    title="Search pages and actions (⌘K)"
                    on:click=move |_| ctx.command_open.set(true)
                >
                    <Icon name="search" size=13 />
                    <span>"Search…"</span>
                    <kbd>"⌘K"</kbd>
                </button>
            </div>
            <div
                class="topbar-progress"
                class:active={move || live_pct() > 0.0}
                style=move || format!("width:{:.2}%", live_pct())
            ></div>
        </header>
    }
}

#[component]
fn CommandPalette() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let query = create_rw_signal(String::new());
    let input_ref = create_node_ref::<html::Input>();

    create_effect(move |_| {
        if ctx.command_open.get() {
            query.set(String::new());
            if let Some(el) = input_ref.get() {
                let _ = el.focus();
            }
        }
    });

    let pages = move || {
        let q = query.get().to_lowercase();
        Page::ALL
            .into_iter()
            .filter(|p| {
                q.is_empty()
                    || p.title().to_lowercase().contains(&q)
                    || p.description().to_lowercase().contains(&q)
                    || p.group().label().to_lowercase().contains(&q)
            })
            .collect::<Vec<_>>()
    };
    let actions = move || {
        let q = query.get().to_lowercase();
        let all = [
            ("demo", "Create demo workspace", "zap"),
            ("refresh", "Refresh workspace data", "refresh"),
            ("toggle", "Toggle the sidebar", "panel-left"),
        ];
        all.into_iter()
            .filter(|(_, label, _)| q.is_empty() || label.to_lowercase().contains(&q))
            .collect::<Vec<_>>()
    };
    let choose = move |page: Page| {
        ctx.navigate(page);
        ctx.command_open.set(false);
    };
    let run_action = move |action: &'static str| {
        ctx.command_open.set(false);
        match action {
            "demo" => {
                spawn_local(async move {
                    match api::create_demo_workspace().await {
                        Ok(model) => {
                            ctx.toast(
                                crate::state::ToastKind::Success,
                                format!("Demo workspace ready: {}", model.name),
                            );
                            ctx.reload();
                        }
                        Err(e) => ctx.error(e),
                    }
                });
            }
            "refresh" => ctx.reload(),
            "toggle" => {
                ctx.sidebar_collapsed.update(|v| *v = !*v);
                save_ui(ctx);
            }
            _ => {}
        }
    };

    view! {
        <Show when=move || ctx.command_open.get()>
            <div class="modal-backdrop" on:click=move |_| ctx.command_open.set(false)>
                <div class="palette" on:click=|ev| ev.stop_propagation()>
                    <div class="palette-input">
                        <Icon name="search" size=16 />
                        <input
                            node_ref=input_ref
                            class="input bare"
                            placeholder="Search pages and actions…"
                            prop:value=move || query.get()
                            on:input=move |ev| query.set(event_target_value(&ev))
                            on:keydown=move |ev: web_sys::KeyboardEvent| {
                                match ev.key().as_str() {
                                    "Escape" => ctx.command_open.set(false),
                                    "Enter" => {
                                        if let Some(page) = pages().first().copied() {
                                            choose(page);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        />
                        <kbd>"ESC"</kbd>
                    </div>
                    <div class="palette-list">
                        <div class="palette-section">"Pages"</div>
                        <For each=pages key=|p| p.slug() let:page>
                            <button class="palette-item" on:click=move |_| choose(page)>
                                <Icon name=page.icon() size=16 />
                                <span class="palette-item-main">
                                    <span class="palette-item-title">{page.title()}</span>
                                    <span class="palette-item-desc">{page.description()}</span>
                                </span>
                                <span class="palette-item-group">{page.group().label()}</span>
                                {page.shortcut().map(|k| view! { <kbd>{format!("⌘{k}")}</kbd> })}
                            </button>
                        </For>
                        <Show when=move || !actions().is_empty()>
                            <div class="palette-section">"Actions"</div>
                            <For each=actions key=|a| a.0 let:action>
                                <button class="palette-item" on:click=move |_| run_action(action.0)>
                                    <Icon name=action.2 size=16 />
                                    <span class="palette-item-main">
                                        <span class="palette-item-title">{action.1}</span>
                                    </span>
                                </button>
                            </For>
                        </Show>
                    </div>
                </div>
            </div>
        </Show>
    }
}
