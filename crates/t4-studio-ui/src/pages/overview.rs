//! Overview: pure-black functional minimalism — 4-metric hairline ribbon,
//! live loss trajectory, tabbed workspace feed, and inline editable Quick Launch.

use leptos::*;
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::components::{Badge, ChartSeries, ErrorBanner, Icon, LineChart, Loading, ProgressBar};
use crate::state::{
    decimate_points, format_bytes, format_clock, format_duration, format_float, format_ms,
    format_opt_duration, mode_label, state_label, AppCtx, Page, ToastKind,
};

#[component]
pub fn OverviewPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let data = create_rw_signal(None::<t4_studio_api::Dashboard>);
    let error = create_rw_signal(None::<String>);
    let loading = create_rw_signal(true);

    create_effect(move |_| {
        let _ = ctx.data_revision.get();
        loading.set(true);
        spawn_local(async move {
            match api::get_dashboard().await {
                Ok(d) => {
                    ctx.system.set(Some(d.system.clone()));
                    data.set(Some(d));
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
            loading.set(false);
        });
    });

    let demo = move |_| {
        spawn_local(async move {
            match api::create_demo_workspace().await {
                Ok(model) => {
                    ctx.toast(
                        ToastKind::Success,
                        format!("Demo workspace ready: {}", model.name),
                    );
                    ctx.reload();
                }
                Err(e) => ctx.error(e),
            }
        });
    };

    view! {
        <div class="page min-overview">
            <div class="page-head">
                <div class="page-head-text">
                    <h1 class="page-title">"Overview"</h1>
                    <p class="page-desc">
                        {move || {
                            let st = ctx.status.get();
                            if st.state == "idle" {
                                "Local fine-tuning workspace".to_string()
                            } else {
                                format!(
                                    "{} · step {}/{} · {}",
                                    st.experiment_id.unwrap_or_else(|| "Active run".into()),
                                    st.step,
                                    st.total_steps,
                                    state_label(&st.state)
                                )
                            }
                        }}
                    </p>
                </div>
                <div class="page-actions">
                    <button class="btn btn-secondary btn-sm" on:click=demo>
                        <Icon name="t-spark" size=13 />
                        "Demo workspace"
                    </button>
                </div>
            </div>

            <ErrorBanner message=Signal::derive(move || error.get()) on_retry=Callback::new(move |_| ctx.reload()) />
            <Show when=move || loading.get() && data.get().is_none()>
                <Loading rows=4 />
            </Show>

            <Show when=move || data.get().is_some()>
                <KpiRibbon data=data />

                <div class="min-split">
                    <div class="min-col">
                        <LossSection on_demo=Callback::new(demo) />
                        <WorkspaceFeed data=data />
                    </div>

                    <aside class="min-side">
                        <QuickLaunchSection />
                    </aside>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn KpiRibbon(data: RwSignal<Option<t4_studio_api::Dashboard>>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let stats = move || data.get().map(|d| d.stats).unwrap_or_default();
    let status = move || ctx.status.get();
    let sys = move || ctx.system.get();

    let ram_pct = move || {
        sys()
            .and_then(|s| match (s.total_ram, s.available_ram) {
                (Some(total), Some(avail)) if total > 0 => {
                    Some(((total.saturating_sub(avail)) as f64 / total as f64) * 100.0)
                }
                _ => None,
            })
            .map(|p| format!("{p:.0}%"))
            .unwrap_or_else(|| "—".into())
    };

    view! {
        <section class="min-kpi-strip four" aria-label="Key metrics">
            <div class="min-kpi">
                <span class="min-kpi-label">"Loss"</span>
                <span class="min-kpi-val">
                    {move || {
                        let st = status();
                        if let Some(l) = st.loss {
                            format!("{l:.4}")
                        } else if let Some(b) = st.best_loss {
                            format!("{b:.4}")
                        } else {
                            "—".into()
                        }
                    }}
                </span>
                <span class="min-kpi-sub">
                    {move || {
                        status()
                            .best_loss
                            .map(|b| format!("best {b:.4}"))
                            .unwrap_or_else(|| "no runs yet".into())
                    }}
                </span>
            </div>

            <button class="min-kpi" on:click=move |_| ctx.navigate(Page::Training)>
                <span class="min-kpi-label">"Throughput"</span>
                <span class="min-kpi-val">
                    {move || {
                        status()
                            .tokens_per_sec
                            .map(|v| format!("{v:.0} tok/s"))
                            .unwrap_or_else(|| "—".into())
                    }}
                </span>
                <span class="min-kpi-sub">
                    {move || {
                        let st = status();
                        if st.total_steps > 0 {
                            format!("step {}/{}", st.step, st.total_steps)
                        } else {
                            "ready".into()
                        }
                    }}
                </span>
            </button>

            <button class="min-kpi" on:click=move |_| ctx.navigate(Page::Models)>
                <span class="min-kpi-label">"Library"</span>
                <span class="min-kpi-val">
                    {move || {
                        let s = stats();
                        format!("{} / {}", s.models, s.datasets)
                    }}
                </span>
                <span class="min-kpi-sub">
                    {move || {
                        let s = stats();
                        format!("models / datasets · {} ckpts", s.checkpoints)
                    }}
                </span>
            </button>

            <button class="min-kpi" on:click=move |_| ctx.navigate(Page::Devices)>
                <span class="min-kpi-label">"Memory"</span>
                <span class="min-kpi-val">{ram_pct}</span>
                <span class="min-kpi-sub">
                    {move || {
                        sys()
                            .and_then(|s| match (s.total_ram, s.available_ram) {
                                (Some(t), Some(a)) => Some(format!("{} / {}", format_bytes(t.saturating_sub(a)), format_bytes(t))),
                                (Some(t), None) => Some(format_bytes(t)),
                                _ => None,
                            })
                            .unwrap_or_else(|| "system ram".into())
                    }}
                </span>
            </button>
        </section>
    }
}

#[component]
fn LossSection(on_demo: Callback<ev::MouseEvent>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let status = move || ctx.status.get();

    let progress = Signal::derive(move || {
        let s = status();
        if s.total_steps == 0 {
            0.0
        } else {
            s.step as f64 / s.total_steps as f64 * 100.0
        }
    });

    let series = Signal::derive(move || {
        let mut out = Vec::new();
        let train = decimate_points(&ctx.losses.get(), 700);
        if !train.is_empty() {
            out.push(ChartSeries {
                label: "Train".into(),
                color: "#fafafa",
                points: train,
            });
        }
        let eval = ctx.eval_losses.get();
        if !eval.is_empty() {
            out.push(ChartSeries {
                label: "Eval".into(),
                color: "#34d399",
                points: eval.iter().map(|(step, v)| (*step as f64, *v)).collect(),
            });
        }
        out
    });

    view! {
        <section class="min-section">
            <div class="min-section-head">
                <h2 class="min-section-title">"Loss trajectory"</h2>
                <span class="min-section-meta">
                    {move || {
                        let s = status();
                        if s.state == "idle" {
                            "Awaiting run".into()
                        } else {
                            format!(
                                "Epoch {}/{} · {} · ETA {}",
                                s.epoch,
                                s.epochs,
                                format_duration(s.elapsed_secs),
                                format_opt_duration(s.eta_secs)
                            )
                        }
                    }}
                </span>
            </div>

            <Show
                when=move || status().state != "idle" || !ctx.losses.get().is_empty()
                fallback=move || view! {
                    <div class="min-empty-inline">
                        <div class="min-empty-copy">
                            <strong>"No active run"</strong>
                            <span>"Configure on the right to launch immediately, or spin up the zero-download demo."</span>
                        </div>
                        <button class="btn btn-secondary btn-sm" on:click=move |ev| on_demo.call(ev)>
                            <Icon name="t-spark" size=12 />"Create demo"
                        </button>
                    </div>
                }
            >
                <ProgressBar value=progress />
                <div class="min-chart-frame">
                    <LineChart series=series height=215.0 x_label="micro-batch" />
                </div>
            </Show>
        </section>
    }
}

#[component]
fn WorkspaceFeed(data: RwSignal<Option<t4_studio_api::Dashboard>>) -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let active_tab = create_rw_signal("experiments");

    let exp_rows = move || data.get().map(|d| d.recent_experiments).unwrap_or_default();
    let ckpt_rows = move || data.get().map(|d| d.recent_checkpoints).unwrap_or_default();
    let log_rows = move || {
        ctx.logs
            .get()
            .into_iter()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
    };

    let view_all_target = move || match active_tab.get() {
        "checkpoints" => Page::Checkpoints,
        "activity" => Page::Logs,
        _ => Page::Experiments,
    };

    view! {
        <section class="min-section">
            <div class="min-feed-head">
                <div class="min-feed-tabs" role="tablist">
                    <button
                        class="min-feed-tab"
                        class:active=move || active_tab.get() == "experiments"
                        on:click=move |_| active_tab.set("experiments")
                    >
                        "Experiments"
                        <span class="min-feed-count">{move || exp_rows().len()}</span>
                    </button>
                    <button
                        class="min-feed-tab"
                        class:active=move || active_tab.get() == "checkpoints"
                        on:click=move |_| active_tab.set("checkpoints")
                    >
                        "Checkpoints"
                        <span class="min-feed-count">{move || ckpt_rows().len()}</span>
                    </button>
                    <button
                        class="min-feed-tab"
                        class:active=move || active_tab.get() == "activity"
                        on:click=move |_| active_tab.set("activity")
                    >
                        "Activity"
                        <span class="min-feed-count">{move || ctx.logs.get().len()}</span>
                    </button>
                </div>
                <button class="btn btn-sm btn-ghost" on:click=move |_| ctx.navigate(view_all_target())>
                    "View all" <Icon name="arrow-right" size=12 />
                </button>
            </div>

            {move || match active_tab.get() {
                "checkpoints" => view! {
                    <Show
                        when=move || !ckpt_rows().is_empty()
                        fallback=|| view! { <div class="muted small pad-v">"No checkpoints saved yet."</div> }
                    >
                        <div class="table-wrap">
                            <table class="data compact">
                                <thead>
                                    <tr>
                                        <th>"Checkpoint"</th>
                                        <th>"Type"</th>
                                        <th class="num">"Step"</th>
                                        <th class="num">"Size"</th>
                                        <th>"Saved"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <For each=ckpt_rows key=|c| c.path.clone() let:ckpt>
                                        {
                                            let path = ckpt.path.clone();
                                            view! {
                                                <tr class="selectable" on:click=move |_| {
                                                    ctx.pending_checkpoint.set(Some(path.clone()));
                                                    ctx.navigate(Page::Checkpoints);
                                                }>
                                                    <td class="mono">{ckpt.name.clone()}</td>
                                                    <td><Badge text=mode_label(&ckpt.mode) tone=crate::state::mode_tone(&ckpt.mode) /></td>
                                                    <td class="num mono">{ckpt.step}</td>
                                                    <td class="num mono">{format_bytes(ckpt.bytes)}</td>
                                                    <td class="muted nowrap">{format_ms(ckpt.modified_ms)}</td>
                                                </tr>
                                            }
                                        }
                                    </For>
                                </tbody>
                            </table>
                        </div>
                    </Show>
                }.into_view(),
                "activity" => view! {
                    <div class="min-log-list">
                        <Show
                            when=move || !log_rows().is_empty()
                            fallback=|| view! { <div class="muted small pad-v">"No events buffered yet."</div> }
                        >
                            <For each=log_rows key=|l| l.seq let:line>
                                <div class="min-log-row">
                                    <span class="min-log-msg">{line.message.clone()}</span>
                                    <span class="min-log-time">{format_clock(line.at_ms)}</span>
                                </div>
                            </For>
                        </Show>
                    </div>
                }.into_view(),
                _ => view! {
                    <Show
                        when=move || !exp_rows().is_empty()
                        fallback=|| view! { <div class="muted small pad-v">"No experiments recorded yet."</div> }
                    >
                        <div class="table-wrap">
                            <table class="data compact">
                                <thead>
                                    <tr>
                                        <th>"Run"</th>
                                        <th>"Status"</th>
                                        <th>"Mode"</th>
                                        <th>"Model"</th>
                                        <th class="num">"Loss"</th>
                                        <th>"Started"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <For each=exp_rows key=|e| e.id.clone() let:exp>
                                        {
                                            let id = exp.id.clone();
                                            view! {
                                                <tr class="selectable" on:click=move |_| {
                                                    ctx.pending_experiment.set(Some(id.clone()));
                                                    ctx.navigate(Page::Experiments);
                                                }>
                                                    <td class="mono">{exp.name.clone()}</td>
                                                    <td>
                                                        <span class=format!("pill {}", crate::state::state_class(&exp.status))>
                                                            <span class="dot"></span>{state_label(&exp.status)}
                                                        </span>
                                                    </td>
                                                    <td><Badge text=mode_label(&exp.mode) tone=crate::state::mode_tone(&exp.mode) /></td>
                                                    <td class="muted">{exp.model_name.clone()}</td>
                                                    <td class="num mono">{format_float(exp.final_loss, 4)}</td>
                                                    <td class="muted nowrap">{format_ms(Some(exp.started_at_ms))}</td>
                                                </tr>
                                            }
                                        }
                                    </For>
                                </tbody>
                            </table>
                        </div>
                    </Show>
                }.into_view(),
            }}
        </section>
    }
}

#[component]
fn QuickLaunchSection() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let settings = ctx.settings.get_untracked();
    let mut initial = settings.last_training.clone();
    if initial.output_dir.trim().is_empty() {
        initial.output_dir = settings.output_dir.clone();
    }
    if initial.mode.trim().is_empty() {
        initial.mode = "lora".into();
    }

    let cfg = create_rw_signal(initial);
    let models = create_rw_signal(Vec::<t4_studio_api::ModelInfo>::new());
    let datasets = create_rw_signal(Vec::<t4_studio_api::DatasetInfo>::new());
    let starting = create_rw_signal(false);

    create_effect(move |_| {
        let _ = ctx.data_revision.get();
        spawn_local(async move {
            if let Ok(m) = api::list_models().await {
                if cfg.get_untracked().model_dir.trim().is_empty() {
                    if let Some(first) = m.first() {
                        cfg.update(|c| c.model_dir = first.path.clone());
                    }
                }
                models.set(m);
            }
            if let Ok(d) = api::list_datasets().await {
                if cfg.get_untracked().dataset_path.trim().is_empty() {
                    if let Some(first) = d.first() {
                        cfg.update(|c| c.dataset_path = first.path.clone());
                    }
                }
                datasets.set(d);
            }
        });
    });

    let start_run = move |_| {
        let config = cfg.get_untracked();
        if config.model_dir.trim().is_empty() || config.dataset_path.trim().is_empty() {
            ctx.navigate(Page::Training);
            return;
        }
        starting.set(true);
        let mut s = ctx.settings.get_untracked();
        s.last_training = config.clone();
        ctx.settings.set(s.clone());
        spawn_local(async move {
            let _ = api::save_settings(s).await;
            match api::start_training(config).await {
                Ok(status) => {
                    ctx.losses.set(Vec::new());
                    ctx.eval_losses.set(Vec::new());
                    ctx.status.set(status);
                    ctx.toast(ToastKind::Info, "Training started");
                    ctx.reload();
                }
                Err(e) => ctx.error(e),
            }
            starting.set(false);
        });
    };

    let pause = move |_| {
        spawn_local(async move {
            match api::pause_training().await {
                Ok(s) => ctx.status.set(s),
                Err(e) => ctx.error(e),
            }
        });
    };
    let resume = move |_| {
        spawn_local(async move {
            match api::resume_training().await {
                Ok(s) => ctx.status.set(s),
                Err(e) => ctx.error(e),
            }
        });
    };
    let stop = move |_| {
        spawn_local(async move {
            match api::stop_training().await {
                Ok(s) => ctx.status.set(s),
                Err(e) => ctx.error(e),
            }
        });
    };

    let set_mode = move |m: &'static str| {
        cfg.update(|c| c.mode = m.to_string());
    };

    let status = move || ctx.status.get();

    view! {
        <section class="min-section">
            <div class="min-section-head">
                <h2 class="min-section-title">"Quick launch"</h2>
                <button class="btn btn-sm btn-ghost" on:click=move |_| ctx.navigate(Page::Training)>
                    "All options" <Icon name="arrow-right" size=12 />
                </button>
            </div>

            <div class="min-launch">
                <div class="min-tabs" role="tablist">
                    <button class="min-tab" class:active=move || cfg.get().mode == "lora" on:click=move |_| set_mode("lora")>"LoRA"</button>
                    <button class="min-tab" class:active=move || cfg.get().mode == "qlora" on:click=move |_| set_mode("qlora")>"QLoRA"</button>
                    <button class="min-tab" class:active=move || cfg.get().mode == "full" on:click=move |_| set_mode("full")>"Full"</button>
                </div>

                <div class="min-field">
                    <div class="min-field-head">
                        <span>"Model"</span>
                        <span class="min-field-count">{move || format!("{}", models.get().len())}</span>
                    </div>
                    <select
                        class="select"
                        prop:value=move || cfg.get().model_dir
                        on:change=move |ev| cfg.update(|c| c.model_dir = event_target_value(&ev))
                    >
                        <option value="">"Select model…"</option>
                        <For each=move || models.get() key=|m| m.path.clone() let:m>
                            <option value=m.path.clone()>{m.name.clone()}</option>
                        </For>
                    </select>
                </div>

                <div class="min-field">
                    <div class="min-field-head">
                        <span>"Dataset"</span>
                        <span class="min-field-count">{move || format!("{}", datasets.get().len())}</span>
                    </div>
                    <select
                        class="select"
                        prop:value=move || cfg.get().dataset_path
                        on:change=move |ev| cfg.update(|c| c.dataset_path = event_target_value(&ev))
                    >
                        <option value="">"Select dataset…"</option>
                        <For each=move || datasets.get() key=|d| d.path.clone() let:d>
                            <option value=d.path.clone()>{d.name.clone()}</option>
                        </For>
                    </select>
                </div>

                <div class="min-inline-grid">
                    <div class="min-field">
                        <span class="min-field-head">"Epochs"</span>
                        <input
                            type="number"
                            min="1"
                            max="100"
                            class="input"
                            prop:value=move || cfg.get().epochs.to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<usize>() {
                                    cfg.update(|c| c.epochs = v.max(1));
                                }
                            }
                        />
                    </div>
                    <div class="min-field">
                        <span class="min-field-head">"Learning rate"</span>
                        <input
                            type="text"
                            class="input mono"
                            prop:value=move || format!("{:.1e}", cfg.get().learning_rate)
                            on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                    if v.is_finite() && v > 0.0 {
                                        cfg.update(|c| c.learning_rate = v);
                                    }
                                }
                            }
                        />
                    </div>
                </div>

                <Show
                    when=move || ctx.active_run()
                    fallback=move || view! {
                        <button
                            class="btn btn-primary min-cta"
                            disabled=move || starting.get()
                            on:click=start_run
                        >
                            <Icon name="t-run" size=12 />
                            {move || {
                                if starting.get() {
                                    "Starting…"
                                } else if models.get().is_empty() || datasets.get().is_empty() {
                                    "Configure run"
                                } else {
                                    "Start training"
                                }
                            }}
                        </button>
                    }
                >
                    <div class="min-run-controls">
                        <Show when=move || status().can_pause>
                            <button class="btn btn-secondary min-cta" on:click=pause>
                                <Icon name="pause" size=12 />"Pause"
                            </button>
                        </Show>
                        <Show when=move || status().can_resume>
                            <button class="btn btn-primary min-cta" on:click=resume>
                                <Icon name="t-run" size=12 />"Resume"
                            </button>
                        </Show>
                        <Show when=move || status().can_stop>
                            <button class="btn btn-danger min-cta" on:click=stop>
                                <Icon name="stop" size=12 />"Stop"
                            </button>
                        </Show>
                    </div>
                </Show>
            </div>
        </section>
    }
}
