//! Device Monitor: pure-black minimalist hardware telemetry — live RAM
//! trajectory, active compute backend, and hairline host specifications.

use leptos::*;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen_futures::spawn_local;

use crate::api;
use crate::components::{
    Badge, ChartSeries, CopyButton, ErrorBanner, LineChart, Loading, ProgressBar,
};
use crate::state::{format_bytes, format_opt_bytes, format_opt_percent, AppCtx};

fn compute_ram_pct(info: &t4_studio_api::SystemInfo) -> Option<f64> {
    match (info.total_ram, info.available_ram) {
        (Some(total), Some(avail)) if total > 0 => {
            Some(((total.saturating_sub(avail)) as f64 / total as f64) * 100.0)
        }
        _ => None,
    }
}

#[component]
pub fn DevicesPage() -> impl IntoView {
    let ctx = expect_context::<AppCtx>();
    let system = create_rw_signal(ctx.system.get_untracked());
    let error = create_rw_signal(None::<String>);
    let loading = create_rw_signal(ctx.system.get_untracked().is_none());
    let ram_history = create_rw_signal(Vec::<(f64, f64)>::new());
    let sample_idx = Rc::new(Cell::new(0usize));

    let push_sample = {
        let sample_idx = sample_idx.clone();
        move |info: &t4_studio_api::SystemInfo| {
            if let Some(pct) = compute_ram_pct(info) {
                let idx = sample_idx.get();
                sample_idx.set(idx + 1);
                ram_history.update(|h| {
                    h.push((idx as f64, pct));
                    if h.len() > 60 {
                        h.remove(0);
                    }
                });
            }
        }
    };

    if let Some(initial) = ctx.system.get_untracked() {
        push_sample(&initial);
    }

    {
        let push_sample = push_sample.clone();
        create_effect(move |_| {
            let _ = ctx.data_revision.get();
            loading.set(true);
            let push_sample = push_sample.clone();
            spawn_local(async move {
                match api::get_devices().await {
                    Ok(info) => {
                        push_sample(&info);
                        system.set(Some(info.clone()));
                        ctx.system.set(Some(info));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                loading.set(false);
            });
        });
    }

    let alive = Rc::new(Cell::new(true));
    let alive_cleanup = alive.clone();
    on_cleanup(move || alive_cleanup.set(false));
    spawn_local(async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(2500).await;
            if !alive.get() {
                break;
            }
            if let Ok(info) = api::get_devices().await {
                push_sample(&info);
                system.set(Some(info.clone()));
                ctx.system.set(Some(info));
            }
        }
    });

    let ram_series = Signal::derive(move || {
        let pts = ram_history.get();
        if pts.is_empty() {
            Vec::new()
        } else {
            vec![ChartSeries {
                label: "System RAM %".into(),
                color: "#fafafa",
                points: pts,
            }]
        }
    });

    view! {
        <div class="page min-overview">
            <div class="page-head">
                <div class="page-head-text">
                    <h1 class="page-title">"Device Monitor"</h1>
                    <p class="page-desc">
                        {move || {
                            system
                                .get()
                                .map(|s| {
                                    format!(
                                        "{} · {} {} · live telemetry (2.5s)",
                                        s.cpu_model.unwrap_or_else(|| "Local host".into()),
                                        s.os,
                                        s.arch
                                    )
                                })
                                .unwrap_or_else(|| "Live hardware telemetry".into())
                        }}
                    </p>
                </div>
            </div>

            <ErrorBanner message=Signal::derive(move || error.get()) on_retry=Callback::new(move |_| ctx.reload()) />
            <Show when=move || loading.get() && system.get().is_none()><Loading rows=3 /></Show>

            <Show when=move || system.get().is_some()>
                {move || {
                    let Some(info) = system.get() else { return ().into_view() };
                    let cuda = info.cuda_available;
                    let gpu_count = info.devices.len();
                    let devices = info.devices.clone();
                    let pct_val = compute_ram_pct(&info).unwrap_or(0.0);
                    let ram_pct = Signal::derive(move || pct_val);
                    let used_str = match (info.total_ram, info.available_ram) {
                        (Some(t), Some(a)) => format!("{} / {}", format_bytes(t.saturating_sub(a)), format_bytes(t)),
                        (Some(t), None) => format_bytes(t),
                        _ => "—".into(),
                    };
                    let avail_str = info.available_ram.map(format_bytes).unwrap_or_else(|| "—".into());
                    let total_str = info.total_ram.map(format_bytes).unwrap_or_else(|| "—".into());
                    let cpu_name = info.cpu_model.clone().unwrap_or_else(|| "Unknown".into());
                    let data_dir = info.data_dir.clone();

                    view! {
                        <section class="min-kpi-strip four" aria-label="Hardware metrics">
                            <div class="min-kpi">
                                <span class="min-kpi-label">"Memory"</span>
                                <span class="min-kpi-val">{format!("{pct_val:.0}%")}</span>
                                <span class="min-kpi-sub">{used_str.clone()}</span>
                            </div>
                            <div class="min-kpi">
                                <span class="min-kpi-label">"Process RSS"</span>
                                <span class="min-kpi-val">{format_opt_bytes(info.process_rss)}</span>
                                <span class="min-kpi-sub">"T4 Studio footprint"</span>
                            </div>
                            <div class="min-kpi">
                                <span class="min-kpi-label">"Processor"</span>
                                <span class="min-kpi-val">{format!("{} threads", info.cpu_threads)}</span>
                                <span class="min-kpi-sub">{cpu_name.clone()}</span>
                            </div>
                            <div class="min-kpi">
                                <span class="min-kpi-label">"Compute"</span>
                                <span class="min-kpi-val">{if cuda { format!("CUDA ({gpu_count})") } else { "CPU".into() }}</span>
                                <span class="min-kpi-sub">{format!("{} · {}", info.os, info.arch)}</span>
                            </div>
                        </section>

                        <div class="min-split">
                            <div class="min-col">
                                <section class="min-section">
                                    <div class="min-section-head">
                                        <h2 class="min-section-title">"Memory utilization"</h2>
                                        <span class="min-section-meta">{used_str.clone()}</span>
                                    </div>
                                    <ProgressBar value=ram_pct />
                                    <div class="min-chart-frame">
                                        <LineChart series=ram_series height=200.0 x_label="sample" y_label="%" />
                                    </div>
                                </section>

                                <section class="min-section">
                                    <div class="min-section-head">
                                        <h2 class="min-section-title">"Accelerators"</h2>
                                        <span class="min-section-meta">
                                            {if cuda { format!("{gpu_count} active") } else { "CPU reference path".into() }}
                                        </span>
                                    </div>
                                    {if devices.is_empty() {
                                        view! {
                                            <div class="min-meta-list">
                                                <div class="min-meta-row">
                                                    <span>"Active backend"</span>
                                                    <span>"T4 Rust CPU engine"</span>
                                                </div>
                                                <div class="min-meta-row">
                                                    <span>"CUDA runtime"</span>
                                                    <span class="muted">"Not present on host"</span>
                                                </div>
                                            </div>
                                        }.into_view()
                                    } else {
                                        view! {
                                            <div class="stack">
                                                {devices.into_iter().map(|gpu| {
                                                    let used = gpu.used_memory;
                                                    let total = gpu.total_memory;
                                                    let gpu_pct = Signal::derive(move || match used {
                                                        Some(u) if total > 0 => (u as f64 / total as f64) * 100.0,
                                                        _ => 0.0,
                                                    });
                                                    view! {
                                                        <div class="min-section">
                                                            <div class="min-section-head">
                                                                <span class="min-section-title">{format!("GPU {} · {}", gpu.index, gpu.name)}</span>
                                                                <div class="row">
                                                                    <Badge text=gpu.capability.clone() tone="muted" />
                                                                    <span class="min-section-meta">{format_opt_percent(gpu.utilization_percent)}</span>
                                                                </div>
                                                            </div>
                                                            <ProgressBar value=gpu_pct />
                                                            <div class="min-meta-list">
                                                                <div class="min-meta-row">
                                                                    <span>"VRAM"</span>
                                                                    <span>{format!("{} / {}", format_opt_bytes(used), format_bytes(total))}</span>
                                                                </div>
                                                                <div class="min-meta-row">
                                                                    <span>"Temperature"</span>
                                                                    <span>{gpu.temperature_c.map(|t| format!("{t:.0} °C")).unwrap_or_else(|| "—".into())}</span>
                                                                </div>
                                                            </div>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_view()
                                    }}
                                </section>
                            </div>

                            <aside class="min-side">
                                <section class="min-section">
                                    <div class="min-section-head">
                                        <h2 class="min-section-title">"Host"</h2>
                                        <CopyButton text=Signal::derive({
                                            let dir = data_dir.clone();
                                            move || dir.clone()
                                        }) label="Copy dir" />
                                    </div>
                                    <div class="min-meta-list">
                                        <div class="min-meta-row">
                                            <span>"CPU"</span>
                                            <span>{cpu_name}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"Platform"</span>
                                            <span>{format!("{} · {}", info.os, info.arch)}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"Threads"</span>
                                            <span>{info.cpu_threads}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"Total RAM"</span>
                                            <span>{total_str}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"Available"</span>
                                            <span>{avail_str}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"Process RSS"</span>
                                            <span>{format_opt_bytes(info.process_rss)}</span>
                                        </div>
                                        <div class="min-meta-row">
                                            <span>"T4 engine"</span>
                                            <span>{format!("v{}", info.t4_version)}</span>
                                        </div>
                                    </div>
                                </section>
                            </aside>
                        </div>
                    }.into_view()
                }}
            </Show>
        </div>
    }
}
