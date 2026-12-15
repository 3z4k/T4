//! Run history and comparison. Only fetch full records for the runs in view.
use leptos::*;
use t4_studio_api::{Experiment, ExperimentSummary};
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::components::{
    ChartSeries, ConfirmDialog, CopyButton, EmptyState, ErrorBanner, Icon, LineChart, Loading,
    Panel, Segmented, StatePill, Toggle,
};
use crate::pages::PageHeader;
use crate::state::{
    format_bytes, format_duration, format_float, format_ms, mode_label, state_class, state_label,
    AppCtx, Page, ToastKind,
};

fn run_stamp(ms: u64) -> String {
    format!("{}:{:02}", format_ms(Some(ms)), (ms / 1000) % 60)
}

fn matches_run(e: &ExperimentSummary, q: &str, status: &str, mode: &str) -> bool {
    (status == "all" || state_class(&e.status) == status)
        && (mode == "all" || e.mode == mode)
        && (q.is_empty()
            || [&e.name, &e.id, &e.dataset_name, &e.model_name]
                .iter()
                .any(|s| s.to_lowercase().contains(q)))
}

#[component]
pub fn ExperimentsPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let list = create_local_resource(move || ctx.data_revision.get(), |_| api::list_experiments());
    let runs = create_memo(move |_| list.get().and_then(Result::ok).unwrap_or_default());
    let preferred = create_rw_signal(ctx.pending_experiment.get_untracked());
    ctx.pending_experiment.set(None);
    let search = create_rw_signal(String::new());
    let status_filter = create_rw_signal("all".to_string());
    let mode_filter = create_rw_signal("all".to_string());
    let clear = move |_| {
        search.set(String::new());
        status_filter.set("all".into());
        mode_filter.set("all".into());
    };
    let filtered = create_memo(move |_| {
        let q = search.get().trim().to_lowercase();
        let status = status_filter.get();
        let mode = mode_filter.get();
        runs.get()
            .into_iter()
            .filter(|e| matches_run(e, &q, &status, &mode))
            .collect::<Vec<_>>()
    });
    let active = create_memo(move |_| {
        let id = preferred.get();
        filtered.with(|rows| {
            rows.iter()
                .find(|r| Some(&r.id) == id.as_ref())
                .or_else(|| rows.first())
                .map(|r| r.id.clone())
        })
    });
    let selected = create_local_resource(
        move || (active.get(), ctx.data_revision.get()),
        |(id, _)| async move {
            match id {
                Some(id) => Some(api::get_experiment(id).await),
                None => None,
            }
        },
    );
    let confirm = create_rw_signal(None::<String>);
    let busy = create_rw_signal(false);
    let do_delete = move |_| {
        let Some(id) = confirm.get_untracked() else {
            return;
        };
        busy.set(true);
        spawn_local(async move {
            match api::delete_experiment(id.clone()).await {
                Ok(()) => {
                    ctx.toast(ToastKind::Warn, format!("Deleted experiment {id}"));
                    preferred.set(None);
                    confirm.set(None);
                    ctx.reload();
                }
                Err(e) => ctx.error(e),
            }
            busy.set(false);
        });
    };
    view! {
        <div class="page experiments-page">
            <PageHeader page=Page::Experiments actions=view! {
                <button class="btn btn-sm btn-primary" on:click=move |_| ctx.navigate(Page::Training)>
                    <Icon name="t-run" size=13 />"New run"
                </button>
            }.into_view() />
            <ErrorBanner message=Signal::derive(move || list.get().and_then(Result::err)) on_retry=Callback::new(move |_| ctx.reload()) />
            <Show when=move || list.loading().get() && runs.with(Vec::is_empty)><Loading rows=3 /></Show>
            <Show when=move || !list.loading().get() && matches!(list.get(), Some(Ok(v)) if v.is_empty())>
                <EmptyState title="No runs yet" body="Start a training run to track loss, review settings and compare results here." icon_name="flask" />
            </Show>
            <Show when=move || !runs.with(Vec::is_empty)>
                <div class="run-browser">
                    <aside class="run-history" aria-label="Run history">
                        <div class="history-title">
                            <h2 class="panel-title">"Run history"</h2>
                            <span>{move || {
                                let n = filtered.with(Vec::len);
                                let total = runs.with(Vec::len);
                                if n == total { n.to_string() } else { format!("{n} of {total}") }
                            }}</span>
                        </div>
                        <div class="search-box">
                            <Icon name="search" size=14 />
                            <input class="input bare" type="search" aria-label="Search runs, models or datasets" placeholder="Search runs, models or data" prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev)) />
                        </div>
                        <div class="history-filters">
                            <select class="select" aria-label="Status" prop:value=move || status_filter.get() on:change=move |ev| status_filter.set(event_target_value(&ev))>
                                <option value="all" selected=move || status_filter.get() == "all">"All states"</option>
                                <option value="running" selected=move || status_filter.get() == "running">"Running"</option>
                                <option value="paused" selected=move || status_filter.get() == "paused">"Paused"</option>
                                <option value="finished" selected=move || status_filter.get() == "finished">"Finished"</option>
                                <option value="stopped" selected=move || status_filter.get() == "stopped">"Stopped"</option>
                                <option value="failed" selected=move || status_filter.get() == "failed">"Failed"</option>
                            </select>
                            <select class="select" aria-label="Training method" prop:value=move || mode_filter.get() on:change=move |ev| mode_filter.set(event_target_value(&ev))>
                                <option value="all" selected=move || mode_filter.get() == "all">"All modes"</option>
                                <option value="lora" selected=move || mode_filter.get() == "lora">"LoRA"</option>
                                <option value="qlora" selected=move || mode_filter.get() == "qlora">"QLoRA"</option>
                                <option value="full" selected=move || mode_filter.get() == "full">"Full fine-tune"</option>
                            </select>
                        </div>
                        <div class="history-list">
                            {move || filtered.get().into_iter().map(|run| {
                                let id = run.id.clone();
                                let title = format!("{} · {} · {}", run.id, run.model_name, run.dataset_name);
                                view! {
                                    <button type="button" class="history-entry" title=title
                                        aria-current=move || active.with(|v| v.as_ref() == Some(&id)).to_string()
                                        on:click=move |_| preferred.set(Some(run.id.clone()))>
                                        <span class="history-line">
                                            <strong>{run.name}</strong>
                                            <span class="mono" title="Final loss">{format!("Loss {}", format_float(run.final_loss, 4))}</span>
                                        </span>
                                        <span class="history-line">
                                            <span>{run_stamp(run.started_at_ms)}</span>
                                            <span>{mode_label(&run.mode)}</span>
                                        </span>
                                        <span class="history-line">
                                            <span class=format!("history-state {}",state_class(&run.status))>{state_label(&run.status)}</span>
                                            <span>{format!("{} steps",run.steps)}</span>
                                        </span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    </aside>
                    <div class="run-inspector">
                        {move || {
                            if active.get().is_none() {
                                return view! {
                                    <EmptyState title="No matching runs" body="Try a different name, model or dataset." icon_name="search"
                                        action=view! {<button class="btn btn-secondary" on:click=clear>"Clear filters"</button>}.into_view() />
                                }.into_view();
                            }
                            if selected.loading().get() { return view! { <Loading rows=4 /> }.into_view(); }
                            match selected.get().flatten() {
                                Some(Ok(exp)) if Some(&exp.id) == active.get().as_ref() => {
                                    view! { <RunInspector exp=exp runs=runs confirm=confirm /> }.into_view()
                                }
                                Some(Err(e)) => view! { <ErrorBanner message=Signal::derive(move || Some(e.clone())) on_retry=Callback::new(move |_| selected.refetch()) /> }.into_view(),
                                _ => view! { <Loading rows=4 /> }.into_view()
                            }
                        }}
                    </div>
                </div>
            </Show>
            <ConfirmDialog
                title="Delete experiment?"
                body=Signal::derive(move || {
                    confirm.get().map(|id| format!("{id} and its output directory will be removed from disk. Checkpoints inside that directory are removed too.")).unwrap_or_default()
                })
                open=Signal::derive(move || confirm.get().is_some())
                busy=Signal::derive(move || busy.get())
                on_confirm=Callback::new(do_delete)
                on_cancel=Callback::new(move |_| confirm.set(None))
            />
        </div>
    }
}

#[component]
fn RunInspector(
    exp: Experiment,
    runs: Memo<Vec<ExperimentSummary>>,
    confirm: RwSignal<Option<String>>,
) -> impl IntoView {
    let tab = create_rw_signal("metrics".to_string());
    let id = exp.id.clone();
    let copy = id.clone();
    let status = exp.status.clone();
    let locked = matches!(status.as_str(), "running" | "paused" | "starting");
    let run = store_value(exp);
    view! {
        <Panel class="run-record">
            <div class="detail-title">
                <div>
                    <h3>{run.with_value(|e| e.name.clone())}</h3>
                    <span class="mono small" title=id.clone()>{id.clone()}</span>
                </div>
                <div class="row">
                    <StatePill state=Signal::derive(move || status.clone()) />
                    <CopyButton text=Signal::derive(move || copy.clone()) label="ID" />
                    <button class="btn btn-sm btn-ghost" title="Delete experiment" aria-label="Delete experiment" disabled=locked on:click=move |_| confirm.set(Some(id.clone()))><Icon name="trash" size=14 /></button>
                </div>
            </div>
            {run.with_value(|e| e.error.clone()).map(|message| view! { <div class="banner error">{message}</div> })}
            <Segmented options=vec![("metrics","Results"),("config","Settings"),("files","Files"),("compare","Compare")]
                value=Signal::derive(move || tab.get()) on_change=Callback::new(move |v| tab.set(v)) />
            {move || run.with_value(|e| match tab.get().as_str() {
                "config" => view! {
                    <div class="config-table">
                        {settings(e).into_iter().map(|(key, value)| view! {
                            <span>{key}</span><span>{value}</span>
                        }).collect_view()}
                    </div>
                }.into_view(),
                "files" => view! { <RunFiles run=run /> }.into_view(),
                "compare" => view! { <CompareRuns run=run runs=runs /> }.into_view(),
                _ => results(e),
            })}
        </Panel>
    }
}

fn training_points(micros: usize, samples: &[f64]) -> Vec<(f64, f64)> {
    // Studio retains the last 4,000 micro-batches of a long run.
    let offset = micros.saturating_sub(samples.len());
    samples
        .iter()
        .enumerate()
        .map(|(i, v)| ((offset + i + 1) as f64, *v))
        .collect()
}

fn chart(points: Vec<(f64, f64)>, label: &'static str, axis: &'static str) -> View {
    if points.is_empty() {
        return ().into_view();
    }
    let series = vec![ChartSeries {
        label: label.into(),
        points,
        color: "var(--chart-1)",
    }];
    view! { <LineChart series=Signal::derive(move || series.clone()) height=220.0 x_label=axis /> }
        .into_view()
}

fn path_label(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(path)
        .to_owned()
}

fn results(e: &Experiment) -> View {
    let validation = e
        .eval_losses
        .iter()
        .map(|(step, v)| (*step as f64, *v))
        .collect();
    view! {
        <div class="metric-row">
            {[
                ("Final loss",format_float(e.final_loss,4)), ("Best loss",format_float(e.best_loss,4)),
                ("Steps",e.steps.to_string()), ("Duration",format_duration(e.elapsed_secs)),
            ].into_iter().map(|(label,value)| view! {
                <div class="metric"><span class="metric-label">{label}</span><strong class="metric-value">{value}</strong></div>
            }).collect_view()}
        </div>
        {chart(training_points(e.micros, &e.loss_series),"Training loss","micro-batch")}
        {chart(validation,"Validation loss","step")}
        {(e.loss_series.is_empty() && e.eval_losses.is_empty()).then(|| view! { <p class="hint">"No loss samples recorded."</p> })}
        <div class="config-table">
            <span>"Started"</span><span>{run_stamp(e.started_at_ms)}</span>
            <span>"Finished"</span><span>{e.finished_at_ms.map(run_stamp).unwrap_or_else(|| "—".into())}</span>
            <span>"Micro-batches"</span><span>{e.micros}</span>
            <span>"Model"</span><span title=e.config.model_dir.clone()>{path_label(&e.config.model_dir)}</span>
            <span>"Dataset"</span><span title=e.config.dataset_path.clone()>{path_label(&e.config.dataset_path)}</span>
        </div>
    }.into_view()
}

fn settings(e: &Experiment) -> Vec<(&'static str, String)> {
    let c = &e.config;
    let toggle = |v| if v { "On".to_owned() } else { "Off".to_owned() };
    vec![
        ("Method", mode_label(&c.mode)),
        ("Model", c.model_dir.clone()),
        ("Dataset", c.dataset_path.clone()),
        ("Epochs", c.epochs.to_string()),
        ("Batch size", c.batch_size.to_string()),
        ("Gradient accumulation", c.grad_accum.to_string()),
        ("Learning rate", c.learning_rate.to_string()),
        ("Optimizer", c.optimizer.clone()),
        ("Scheduler", c.scheduler.clone()),
        ("Warmup steps", c.warmup_steps.to_string()),
        ("Sequence length", c.seq_len.to_string()),
        ("Max gradient norm", c.max_grad_norm.to_string()),
        ("Seed", c.seed.to_string()),
        ("LoRA rank", c.lora_rank.to_string()),
        ("LoRA alpha", c.lora_alpha.to_string()),
        ("QLoRA group size", c.qlora_group.to_string()),
        ("QLoRA scheme", c.qlora_scheme.clone()),
        ("Double quantization", toggle(c.qlora_double_quant)),
        ("Compact QLoRA", toggle(c.compact_qlora)),
        (
            "Validation split",
            format!("{:.0}%", c.validation_split * 100.0),
        ),
        ("Evaluate every", format!("{} steps", c.eval_every_steps)),
        (
            "Early stopping",
            if c.early_stopping_patience == 0 {
                "Off".into()
            } else {
                format!("{} validations", c.early_stopping_patience)
            },
        ),
        ("Checkpoint interval", c.checkpoint_every.to_string()),
        ("Auto-resume", toggle(c.resume)),
        ("Gradient checkpointing", toggle(c.gradient_checkpointing)),
        ("Packing", toggle(c.packing)),
        ("Assistant-only loss", toggle(c.assistant_only_loss)),
        ("Precision", c.precision.clone()),
        ("Device", c.device.to_uppercase()),
        (
            "Export",
            if c.export_after.is_empty() {
                "None".into()
            } else {
                c.export_after.clone()
            },
        ),
        ("Export name", c.export_name.clone()),
        ("Output", e.output_dir.clone()),
    ]
}

#[component]
fn RunFiles(run: StoredValue<Experiment>) -> impl IntoView {
    let id = run.with_value(|e| e.id.clone());
    let output = run.with_value(|e| e.output_dir.clone());
    let checkpoints = create_local_resource(|| (), |_| api::list_checkpoints());
    view! {
        <div class="history-title">
            <h3 class="panel-title">"Output folder"</h3>
            <CopyButton text=Signal::derive(move || output.clone()) label="Copy path" />
        </div>
        <div class="mono small run-path">{run.with_value(|e| e.output_dir.clone())}</div>
        {run.with_value(|e| e.artifacts.iter().map(|a| view! {
            <div class="row run-path"><Icon name="file" size=14 /><span>{a.clone()}</span></div>
        }).collect_view())}
        <h3 class="panel-title">"Checkpoints"</h3>
        {move || match checkpoints.get() {
            None => view! { <Loading rows=2 /> }.into_view(),
            Some(Err(msg)) => view! { <ErrorBanner message=Signal::derive(move || Some(msg.clone())) on_retry=Callback::new(move |_| checkpoints.refetch()) /> }.into_view(),
            Some(Ok(items)) => {
                let rows = items.into_iter().filter(|c| c.experiment_id.as_deref() == Some(id.as_str())).collect::<Vec<_>>();
                if rows.is_empty() { return view! { <p class="hint">"No checkpoints recorded for this run."</p> }.into_view(); }
                view! {
                    <div class="table-wrap"><table class="data compact">
                        <thead><tr><th>"Name"</th><th>"Step"</th><th>"Method"</th><th>"Size"</th></tr></thead>
                        <tbody>{rows.into_iter().map(|c| view! {
                            <tr><td title=c.path>{c.name}</td><td>{c.step}</td><td>{mode_label(&c.mode)}</td><td>{format_bytes(c.bytes)}</td></tr>
                        }).collect_view()}</tbody>
                    </table></div>
                }.into_view()
            }
        }}
    }
}

fn comparison(e: &Experiment) -> Vec<(&'static str, String)> {
    let mut rows = vec![
        ("Final loss", format_float(e.final_loss, 6)),
        ("Best loss", format_float(e.best_loss, 6)),
        ("Steps", e.steps.to_string()),
        ("Duration", format!("{:.2}s", e.elapsed_secs)),
    ];
    rows.extend(settings(e));
    rows
}

#[component]
fn CompareRuns(run: StoredValue<Experiment>, runs: Memo<Vec<ExperimentSummary>>) -> impl IntoView {
    let options = runs
        .get_untracked()
        .into_iter()
        .filter(|r| run.with_value(|e| e.id != r.id))
        .collect::<Vec<_>>();
    let Some(first) = options.first() else {
        return view! { <p class="hint">"Record another run to compare results and settings."</p> }
            .into_view();
    };
    let choice = create_rw_signal(first.id.clone());
    let other = create_local_resource(move || choice.get(), api::get_experiment);
    let only_changes = create_rw_signal(false);
    view! {
        <select class="select" aria-label="Compare with" prop:value=move || choice.get() on:change=move |ev| choice.set(event_target_value(&ev))>
            {options.into_iter().map(|e| view! {
                <option value=e.id.clone()>{format!("{} · {} · {}", e.name, run_stamp(e.started_at_ms),e.id)}</option>
            }).collect_view()}
        </select>
        <Toggle label="Differences only" checked=Signal::derive(move || only_changes.get()) on_change=Callback::new(move |v| only_changes.set(v)) />
        {move || {
            if other.loading().get() { return view! { <Loading rows=3 /> }.into_view(); }
            let right = match other.get() {
                Some(Ok(e)) if e.id == choice.get() => e,
                Some(Err(msg)) => return view! { <ErrorBanner message=Signal::derive(move || Some(msg.clone())) on_retry=Callback::new(move |_| other.refetch()) /> }.into_view(),
                _ => return ().into_view(),
            };
            let rows = run.with_value(comparison).into_iter().zip(comparison(&right))
                .filter(|((_,a),(_,b))| !only_changes.get() || a != b).collect::<Vec<_>>();
            if rows.is_empty() { return view! { <p class="hint">"All displayed values match."</p> }.into_view(); }
            view! {
                <div class="table-wrap compare-table">
                    <table class="data compact">
                        <thead><tr><th>"Field"</th><th>"Selected run"</th><th>{run_stamp(right.started_at_ms)}</th></tr></thead>
                        <tbody>{rows.into_iter().map(|((label,a),(_,b))| {
                            let differs = a != b;
                            let compact = !differs && matches!(label, "Model" | "Dataset" | "Output");
                            let display = |v: &str| if compact { path_label(v) } else { v.to_owned() };
                            view! {
                                <tr class:diff=differs>
                                    <td>{label}</td>
                                    <td class="mono" title=a.clone()>{display(&a)}</td>
                                    <td class="mono" title=b.clone()>{display(&b)}</td>
                                </tr>
                            }
                        }).collect_view()}</tbody>
                    </table>
                </div>
            }.into_view()
        }}
    }.into_view()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_losses_keep_their_original_micro_batch_numbers() {
        assert_eq!(training_points(2, &[2.0, 1.0]), [(1.0, 2.0), (2.0, 1.0)]);
        assert_eq!(
            training_points(4100, &[1.5, 1.0]),
            [(4099.0, 1.5), (4100.0, 1.0)]
        );
        assert!(training_points(0, &[]).is_empty());
    }

    #[test]
    fn run_paths_display_only_the_file_or_directory_name() {
        assert_eq!(path_label("/models/qwen/"), "qwen");
        assert_eq!(path_label(r"C:\training\data.jsonl"), "data.jsonl");
    }
}
