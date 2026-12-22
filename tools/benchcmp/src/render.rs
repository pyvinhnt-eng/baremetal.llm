//! CSV, Markdown, parity report and SVG chart generation.

use crate::metrics::{
    analyze, compare, cross_platform_parity, divergent_token_hashes, evidence_label, parity,
    platform_metrics, Analysis, ComparisonMode, CrossParityGroup, PlatformMetrics,
};
use crate::record::Record;
use crate::svg::{bar_chart_svg, line_chart_svg, BarGroup, LineSeries};
use std::fmt::Write;
use std::fs;
use std::path::Path;

/// Wording for any metric that was not measured. Never a fabricated value.
pub const NOT_MEASURED: &str = "n/a (not measured)";

fn extended_headers(prefix: &str) -> Vec<String> {
    [
        "prefill_tok_s_iqr",
        "prefill_tok_s_stdev",
        "prefill_tok_s_cv",
        "decode_tok_s_iqr",
        "decode_tok_s_stdev",
        "decode_tok_s_cv",
        "sustained_decode_tok_s",
        "sustained_end_to_end_tok_s",
        "ttft_ms_p90",
        "ttft_ms_p99",
        "ttft_ms_iqr",
        "ttft_ms_stdev",
        "ttft_ms_cv",
        "decode_ms_p90",
        "decode_ms_p99",
        "decode_ms_iqr",
        "decode_ms_stdev",
        "decode_ms_cv",
    ]
    .into_iter()
    .map(|name| format!("{prefix}_{name}"))
    .collect()
}

fn extended_values(m: &PlatformMetrics) -> Vec<String> {
    vec![
        fmt_opt(m.prefill_tok_s_iqr),
        fmt_opt(m.prefill_tok_s_stdev),
        fmt_opt(m.prefill_tok_s_cv),
        fmt_opt(m.decode_tok_s_iqr),
        fmt_opt(m.decode_tok_s_stdev),
        fmt_opt(m.decode_tok_s_cv),
        fmt_opt(m.sustained_decode_tok_s),
        fmt_opt(m.sustained_end_to_end_tok_s),
        fmt_opt(m.ttft_ms_p90),
        fmt_opt(m.ttft_ms_p99),
        fmt_opt(m.ttft_ms_iqr),
        fmt_opt(m.ttft_ms_stdev),
        fmt_opt(m.ttft_ms_cv),
        fmt_opt(m.decode_ms_p90),
        fmt_opt(m.decode_ms_p99),
        fmt_opt(m.decode_ms_iqr),
        fmt_opt(m.decode_ms_stdev),
        fmt_opt(m.decode_ms_cv),
    ]
}

pub fn fmt_opt(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => {
            let mut s = format!("{x:.6}");
            while s.contains('.') && s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
            if s == "-0" {
                "0".to_string()
            } else {
                s
            }
        }
        _ => NOT_MEASURED.to_string(),
    }
}

pub fn fmt_int(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.0}"),
        _ => NOT_MEASURED.to_string(),
    }
}

pub fn fmt_pct(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{:.2}%", x * 100.0),
        _ => NOT_MEASURED.to_string(),
    }
}

pub fn fmt_ratio(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.4}x"),
        _ => NOT_MEASURED.to_string(),
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn join_csv(items: &[String]) -> String {
    items
        .iter()
        .map(|s| csv_escape(s))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn render_csv(records: &[Record], analysis: &Analysis) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    rows.push(
        vec![
            "model_sha256",
            "quantization",
            "prompt_sha256",
            "prompt_tokens_len",
            "output_tokens",
            "workers",
            "context_len",
            "comparison_status",
            "speedup_decode",
            "speedup_prefill",
            "latency_reduction_ttft",
            "latency_reduction_decode",
            "parity_status",
            "parity_first_divergence",
            "parity_android_tokens",
            "parity_baremetal_tokens",
            "parity_android_token_sha256",
            "parity_baremetal_token_sha256",
            "android_files",
            "android_evidence",
            "android_backend",
            "android_prefill_tok_s_median",
            "android_decode_tok_s_median",
            "android_ttft_ms_median",
            "android_ttft_ms_p95",
            "android_decode_ms_median",
            "android_decode_ms_p95",
            "android_weight_bytes",
            "android_kv_cache_bytes",
            "android_scratch_bytes",
            "android_engine_memory_bytes",
            "android_peak_engine_alloc_bytes",
            "baremetal_files",
            "baremetal_evidence",
            "baremetal_backend",
            "baremetal_prefill_tok_s_median",
            "baremetal_decode_tok_s_median",
            "baremetal_ttft_ms_median",
            "baremetal_ttft_ms_p95",
            "baremetal_decode_ms_median",
            "baremetal_decode_ms_p95",
            "baremetal_weight_bytes",
            "baremetal_kv_cache_bytes",
            "baremetal_scratch_bytes",
            "baremetal_engine_memory_bytes",
            "baremetal_peak_engine_alloc_bytes",
            "other_files",
            "other_boot_envs",
            "other_evidence",
            "other_prefill_tok_s_median",
            "other_decode_tok_s_median",
            "other_ttft_ms_median",
            "other_ttft_ms_p95",
            "other_decode_ms_median",
            "other_decode_ms_p95",
            "other_engine_memory_bytes",
            "other_peak_engine_alloc_bytes",
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
    );

    rows[0].extend(extended_headers("android"));
    rows[0].extend(extended_headers("baremetal"));
    rows[0].extend(extended_headers("other"));
    rows[0].push("comparison_mode".to_string());

    for g in &analysis.groups {
        let am = platform_metrics(records, &g.android);
        let bm = platform_metrics(records, &g.baremetal);
        let om = platform_metrics(records, &g.other);
        let cmp = compare(g, records, &am, &bm);
        let other_boot: Vec<String> = g
            .other
            .iter()
            .flat_map(|&i| [records[i].boot_env.clone()])
            .collect();
        let other_ev: Vec<String> = g
            .other
            .iter()
            .map(|&i| evidence_label(&records[i]))
            .collect();
        let mut row = vec![
            g.key.model_sha256.clone(),
            g.key.quantization.clone(),
            g.key.prompt_sha256.clone(),
            g.prompt_len.to_string(),
            g.key.output_tokens.to_string(),
            g.key.workers.to_string(),
            g.key.context_len.to_string(),
            cmp.status.clone(),
            fmt_opt(cmp.speedup_decode),
            fmt_opt(cmp.speedup_prefill),
            fmt_opt(cmp.latency_reduction_ttft),
            fmt_opt(cmp.latency_reduction_decode),
            cmp.parity.status.clone(),
            cmp.parity
                .first_divergence
                .map(|x| x.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
            fmt_int(cmp.parity.android_tokens.map(|x| x as f64)),
            fmt_int(cmp.parity.baremetal_tokens.map(|x| x as f64)),
            cmp.parity
                .android_token_sha256
                .clone()
                .unwrap_or_else(|| "N/A".to_string()),
            cmp.parity
                .baremetal_token_sha256
                .clone()
                .unwrap_or_else(|| "N/A".to_string()),
            join_csv(&am.files),
            join_csv(&am.evidence),
            join_csv(&am.backends),
            fmt_opt(am.prefill_tok_s),
            fmt_opt(am.decode_tok_s),
            fmt_opt(am.ttft_ms),
            fmt_opt(am.ttft_ms_p95),
            fmt_opt(am.decode_ms),
            fmt_opt(am.decode_ms_p95),
            fmt_int(am.weight_bytes),
            fmt_int(am.kv_cache_bytes),
            fmt_int(am.scratch_bytes),
            fmt_int(am.engine_memory_bytes),
            fmt_int(am.peak_engine_alloc_bytes),
            join_csv(&bm.files),
            join_csv(&bm.evidence),
            join_csv(&bm.backends),
            fmt_opt(bm.prefill_tok_s),
            fmt_opt(bm.decode_tok_s),
            fmt_opt(bm.ttft_ms),
            fmt_opt(bm.ttft_ms_p95),
            fmt_opt(bm.decode_ms),
            fmt_opt(bm.decode_ms_p95),
            fmt_int(bm.weight_bytes),
            fmt_int(bm.kv_cache_bytes),
            fmt_int(bm.scratch_bytes),
            fmt_int(bm.engine_memory_bytes),
            fmt_int(bm.peak_engine_alloc_bytes),
            join_csv(
                &g.other
                    .iter()
                    .map(|&i| records[i].source.clone())
                    .collect::<Vec<_>>(),
            ),
            join_csv(&other_boot),
            join_csv(&other_ev),
            fmt_opt(om.prefill_tok_s),
            fmt_opt(om.decode_tok_s),
            fmt_opt(om.ttft_ms),
            fmt_opt(om.ttft_ms_p95),
            fmt_opt(om.decode_ms),
            fmt_opt(om.decode_ms_p95),
            fmt_int(om.engine_memory_bytes),
            fmt_int(om.peak_engine_alloc_bytes),
        ];
        row.extend(extended_values(&am));
        row.extend(extended_values(&bm));
        row.extend(extended_values(&om));
        row.push(if g.mode.is_historical() {
            "HISTORICAL (cross-revision optimization comparison)".to_string()
        } else {
            "strict".to_string()
        });
        rows.push(row);
    }
    let mut out = String::new();
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

pub fn render_primary_comparison_csv(records: &[Record], analysis: &Analysis) -> String {
    let header = [
        "status",
        "model_sha256",
        "quantization",
        "prompt_sha256",
        "prompt_tokens_len",
        "output_tokens",
        "workers",
        "context_len",
        "android_evidence",
        "android_prefill_tok_s_median",
        "android_decode_tok_s_median",
        "android_ttft_ms_median",
        "android_decode_ms_median",
        "baremetal_evidence",
        "baremetal_prefill_tok_s_median",
        "baremetal_decode_tok_s_median",
        "baremetal_ttft_ms_median",
        "baremetal_decode_ms_median",
        "speedup_decode",
        "speedup_prefill",
        "latency_reduction_ttft",
        "latency_reduction_decode",
        "parity_status",
        "parity_first_divergence",
        "parity_android_token_sha256",
        "parity_baremetal_token_sha256",
    ];
    let mut header: Vec<String> = header.into_iter().map(str::to_string).collect();
    header.extend(extended_headers("android"));
    header.extend(extended_headers("baremetal"));
    header.push("comparison_mode".to_string());
    let mut out = String::new();
    out.push_str(
        &header
            .iter()
            .map(|c| csv_escape(c))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    let mut wrote = false;
    for g in &analysis.groups {
        if g.android.is_empty() || g.baremetal.is_empty() {
            continue;
        }
        let am = platform_metrics(records, &g.android);
        let bm = platform_metrics(records, &g.baremetal);
        let cmp = compare(g, records, &am, &bm);
        let mut row = vec![
            cmp.status.clone(),
            g.key.model_sha256.clone(),
            g.key.quantization.clone(),
            g.key.prompt_sha256.clone(),
            g.prompt_len.to_string(),
            g.key.output_tokens.to_string(),
            g.key.workers.to_string(),
            g.key.context_len.to_string(),
            join_csv(&am.evidence),
            fmt_opt(am.prefill_tok_s),
            fmt_opt(am.decode_tok_s),
            fmt_opt(am.ttft_ms),
            fmt_opt(am.decode_ms),
            join_csv(&bm.evidence),
            fmt_opt(bm.prefill_tok_s),
            fmt_opt(bm.decode_tok_s),
            fmt_opt(bm.ttft_ms),
            fmt_opt(bm.decode_ms),
            fmt_opt(cmp.speedup_decode),
            fmt_opt(cmp.speedup_prefill),
            fmt_opt(cmp.latency_reduction_ttft),
            fmt_opt(cmp.latency_reduction_decode),
            cmp.parity.status.clone(),
            cmp.parity
                .first_divergence
                .map(|x| x.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
            cmp.parity
                .android_token_sha256
                .unwrap_or_else(|| NOT_MEASURED.into()),
            cmp.parity
                .baremetal_token_sha256
                .unwrap_or_else(|| NOT_MEASURED.into()),
        ];
        row.extend(extended_values(&am));
        row.extend(extended_values(&bm));
        row.push(if g.mode.is_historical() {
            "HISTORICAL (cross-revision optimization comparison)".into()
        } else {
            "strict".into()
        });
        out.push_str(
            &row.iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
        wrote = true;
    }
    if !wrote {
        let mut cells = vec!["not yet measured — physical device required".to_string()];
        cells.extend_from_slice(&alloc_n_a(header.len() - 1));
        out.push_str(
            &cells
                .iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

fn alloc_n_a(n: usize) -> Vec<String> {
    std::iter::repeat_n(NOT_MEASURED.to_string(), n).collect()
}

fn source_name(source: &str) -> &str {
    source.rsplit('/').next().unwrap_or(source)
}

fn cross_parity_row(g: &CrossParityGroup) -> (String, String, String, String, String, String) {
    let records = g
        .records
        .iter()
        .map(|r| {
            format!(
                "{} [{} / {}, backend={}]",
                source_name(&r.source),
                evidence_label_from_parts(&r.boot_env, &r.evidence),
                r.boot_env,
                r.backend
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let sequences = g
        .records
        .iter()
        .map(|r| match r.token_count {
            Some(n) => format!("{}:{} [{}]", source_name(&r.source), n, r.status),
            None => format!("{}:N/A [{}]", source_name(&r.source), r.status),
        })
        .collect::<Vec<_>>()
        .join("; ");
    let div = match (&g.status[..], g.first_divergence) {
        ("match", _) => "none".to_string(),
        (_, Some(i)) => i.to_string(),
        _ => "N/A".to_string(),
    };
    let tokens = match (g.first_divergence, g.baseline_token, g.other_token) {
        (Some(_), Some(bt), Some(ot)) => format!(
            "baseline {} vs {} ({})",
            bt,
            ot,
            g.other_source.as_deref().unwrap_or("N/A")
        ),
        (Some(_), None, _) => "length mismatch (one sequence ended)".to_string(),
        (Some(_), _, None) => "length mismatch (one sequence ended)".to_string(),
        _ => "N/A".to_string(),
    };
    (
        g.status.clone(),
        div,
        records,
        sequences,
        g.baseline
            .as_deref()
            .map(source_name)
            .unwrap_or("N/A")
            .to_string(),
        tokens,
    )
}

fn evidence_label_from_parts(boot_env: &str, evidence: &str) -> String {
    match boot_env {
        "qemu-virt" | "uefi-application" => format!("emulated/{boot_env}, NOT hardware"),
        "macos-hosted" | "linux-hosted" => format!("host-development/{boot_env}, NOT hardware"),
        "android-hosted" | "physical-bare-metal" | "uefi-exited-boot-services" => {
            if evidence == "physical-device" {
                format!("physical-device/{boot_env}")
            } else {
                format!("{evidence}/{boot_env}, NOT hardware")
            }
        }
        other => format!("{evidence}/{other}, NOT hardware"),
    }
}

pub fn render_parity_md(records: &[Record], analysis: &Analysis, title: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Parity report — {title}");
    if analysis.mode == ComparisonMode::Historical {
        out.push_str(
            "\n> **HISTORICAL MODE — cross-revision optimization comparisons; not equivalent-build results.**\n",
        );
    }
    out.push_str(&divergence_banner(records, analysis));
    out.push_str(
        "\n## Primary hardware parity (android-hosted physical vs physical-bare-metal)\n\n",
    );
    let any_primary = analysis
        .groups
        .iter()
        .any(|g| g.refusal.is_none() && !g.android.is_empty() && !g.baremetal.is_empty());
    if !any_primary {
        out.push_str("**not yet measured — physical device required** (all fields `N/A`).\n\n");
    }
    out.push_str(
        "First divergence index is 0-based; `none` means identical sequences; `N/A` means the sequence could not be compared (missing platform, missing run, or refused comparison).\n\n",
    );
    out.push_str("| group | android file | bare metal file | android tokens | bare metal tokens | first divergence index | status | android token | bare metal token |\n");
    out.push_str("|---|---|---|---|---|---|---|---|---|\n");
    for (gi, g) in analysis.groups.iter().enumerate() {
        let p = if g.refusal.is_some() || g.android.is_empty() || g.baremetal.is_empty() {
            crate::metrics::Parity::naive()
        } else {
            parity(records, &g.android, &g.baremetal)
        };
        let div = match (&p.status[..], p.first_divergence) {
            ("match", _) => "none".to_string(),
            (_, Some(i)) => i.to_string(),
            _ => "N/A".to_string(),
        };
        let label = format!(
            "#{gi} {}/g{}w{}c{}",
            g.key.quantization, g.key.output_tokens, g.key.workers, g.key.context_len
        );
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            label,
            p.android_file.as_deref().unwrap_or("N/A"),
            p.baremetal_file.as_deref().unwrap_or("N/A"),
            p.android_tokens
                .map(|n| n.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
            p.baremetal_tokens
                .map(|n| n.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
            div,
            p.status,
            p.android_token
                .map(|t| t.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
            p.baremetal_token
                .map(|t| t.to_string())
                .unwrap_or_else(|| "N/A".to_string()),
        );
    }
    if let Some(reason) = analysis.refusals.first() {
        let _ = writeln!(
            out,
            "\nRefused performance comparisons are listed in `report.md` (first: {}).",
            reason.reason
        );
    }

    out.push_str(
        "\n## Cross-platform functional parity (host / QEMU / Android emulator)\n\nGreedy `generated` token ids from the first measured run are compared across all non-failed records sharing `(model_sha256, quantization, prompt_sha256, output_tokens, sampler, stop_at_eos)`, regardless of evidence level, device, workers, context length or backend. This is a functional determinism/parity check only; it is **not** a hardware performance comparison and no timing value is derived from it.\n\n",
    );
    out.push_str("| group | model | quant | prompt tokens | gen | records (evidence/platform/backend) | sequences | baseline | first divergence index | status | tokens at divergence |\n");
    out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
    let cross: Vec<CrossParityGroup> = cross_platform_parity(records)
        .into_iter()
        .filter(|g| g.records.len() >= 2)
        .collect();
    if cross.is_empty() {
        out.push_str("| N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A |\n");
    }
    for (gi, g) in cross.iter().enumerate() {
        let (status, div, recs, seqs, baseline, tokens) = cross_parity_row(g);
        let _ = writeln!(
            out,
            "| #{} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            gi,
            &g.model_sha256[..g.model_sha256.len().min(12)],
            g.quantization,
            g.prompt_len,
            g.output_tokens,
            recs,
            seqs,
            baseline,
            div,
            status,
            tokens
        );
    }
    out
}

fn metrics_table_row(
    out: &mut String,
    platform: &str,
    m: &PlatformMetrics,
    evidence: &str,
    device: &str,
) {
    let files = if m.files.is_empty() {
        "N/A".to_string()
    } else {
        m.files.join(", ")
    };
    let _ = writeln!(
        out,
        "| {} | {} | {} | {} | {} | {} | {} | {} / {} | {} / {} / {} / {} | {} / {} / {} / {} | {} | {} | {} | {} | {} | {} |",
        platform,
        files,
        evidence,
        device,
        m.backends.join(", "),
        fmt_opt(m.prefill_tok_s),
        fmt_opt(m.decode_tok_s),
        fmt_opt(m.prefill_tok_s_iqr),
        fmt_opt(m.prefill_tok_s_cv),
        fmt_opt(m.ttft_ms),
        fmt_opt(m.ttft_ms_p90),
        fmt_opt(m.ttft_ms_p95),
        fmt_opt(m.ttft_ms_p99),
        fmt_opt(m.decode_ms),
        fmt_opt(m.decode_ms_p90),
        fmt_opt(m.decode_ms_p95),
        fmt_opt(m.decode_ms_p99),
        fmt_opt(m.sustained_decode_tok_s),
        fmt_opt(m.sustained_end_to_end_tok_s),
        fmt_opt(m.ttft_ms_cv),
        fmt_opt(m.decode_ms_cv),
        fmt_int(m.engine_memory_bytes),
        fmt_int(m.peak_engine_alloc_bytes),
    );
}

fn divergence_banner(records: &[Record], analysis: &Analysis) -> String {
    let mut out = String::new();
    for (gi, g) in analysis.groups.iter().enumerate() {
        let Some((ah, bh)) = divergent_token_hashes(records, &g.android, &g.baremetal) else {
            continue;
        };
        if out.is_empty() {
            out.push_str("\n> ## ⚠ GENERATED-TOKEN DIVERGENCE — NOT EQUIVALENT INFERENCE\n>\n> A performance ratio requires the same generated token sequence across all measured runs.\n");
        }
        let _ = writeln!(
            out,
            ">\n> - Group #{gi} ({}/p{}g{}w{}c{}): android token SHA-256 `{}` vs bare metal token SHA-256 `{}`",
            g.key.quantization,
            g.prompt_len,
            g.key.output_tokens,
            g.key.workers,
            g.key.context_len,
            ah.join(", "),
            bh.join(", ")
        );
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub fn render_markdown(records: &[Record], analysis: &Analysis, title: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# baremetal.llm benchmark report — {title}");
    out.push_str(&divergence_banner(records, analysis));
    if analysis.mode == ComparisonMode::Historical {
        out.push_str(
            "\n> **HISTORICAL MODE — cross-revision optimization comparisons, NOT equivalent-build speedups.** Strict compatibility checks for revision, binary/source-tree identity and dirty state are relaxed. Every performance delta below is labelled HISTORICAL and must not be presented as an equivalent-inference speedup.\n",
        );
    }
    out.push_str(
        "\n> **Evidence levels are mandatory context.** `host-development` and `emulated` (QEMU/Android emulator) results are **NOT hardware measurements** and are never used to claim hardware speedups. Speedups and latency reductions are only computed for pairs of `physical-device` records: android-hosted vs physical bare-metal. Missing metric values are printed as `n/a (not measured)`; nothing is inferred.\n",
    );

    let primary_groups: Vec<(usize, &crate::metrics::Group)> = analysis
        .groups
        .iter()
        .enumerate()
        .filter(|(_, g)| g.refusal.is_none() && !g.android.is_empty() && !g.baremetal.is_empty())
        .collect();
    out.push_str("\n## Primary comparison: Android physical device vs physical bare metal\n\n");
    if primary_groups.is_empty() {
        out.push_str(
            "**not yet measured — physical device required**\n\nNo `physical-device` android-hosted record paired with a `physical-device` physical-bare-metal record is present in these inputs. Every primary-comparison field is `N/A`; no value is estimated from host, QEMU or emulator data.\n\n",
        );
        out.push_str("| metric | android-hosted (physical-device) | physical bare metal | speedup / reduction |\n");
        out.push_str("|---|---|---|---|\n");
        out.push_str("| prefill tok/s (median) | n/a (not measured) | n/a (not measured) | n/a (not measured) |\n");
        out.push_str("| decode tok/s (median) | n/a (not measured) | n/a (not measured) | n/a (not measured) |\n");
        out.push_str(
            "| TTFT ms (median) | n/a (not measured) | n/a (not measured) | n/a (not measured) |\n",
        );
        out.push_str("| decode ms/token (median) | n/a (not measured) | n/a (not measured) | n/a (not measured) |\n");
        out.push_str("| generated-token parity | N/A | N/A | N/A |\n");
    } else {
        out.push_str("| group | android files | bare-metal files | prefill tok/s (A / B) | decode tok/s (A / B) | TTFT ms (A / B) | decode ms/tok (A / B) | speedup decode | speedup prefill | latency reduction TTFT / decode | parity |\n");
        out.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
        for (gi, g) in &primary_groups {
            let am = platform_metrics(records, &g.android);
            let bm = platform_metrics(records, &g.baremetal);
            let cmp = compare(g, records, &am, &bm);
            let _ = writeln!(
                out,
                "| #{} {}/p{}g{}w{}c{} | {} | {} | {} / {} | {} / {} | {} / {} | {} / {} | {} | {} | {} / {} | {} |",
                gi,
                g.key.quantization,
                g.prompt_len,
                g.key.output_tokens,
                g.key.workers,
                g.key.context_len,
                join_csv(&am.files),
                join_csv(&bm.files),
                fmt_opt(am.prefill_tok_s),
                fmt_opt(bm.prefill_tok_s),
                fmt_opt(am.decode_tok_s),
                fmt_opt(bm.decode_tok_s),
                fmt_opt(am.ttft_ms),
                fmt_opt(bm.ttft_ms),
                fmt_opt(am.decode_ms),
                fmt_opt(bm.decode_ms),
                fmt_ratio(cmp.speedup_decode),
                fmt_ratio(cmp.speedup_prefill),
                fmt_pct(cmp.latency_reduction_ttft),
                fmt_pct(cmp.latency_reduction_decode),
                cmp.parity.status,
            );
        }
    }

    out.push_str("\n## Cross-platform token parity (functional only; not a hardware comparison)\n\nGreedy token ids from the first measured run are compared across records sharing model/prompt/gen/sampler. Matching tokens across host, QEMU and Android emulator are functional determinism evidence only and never hardware performance claims. Details: `parity.md`.\n\n");
    out.push_str("| group | model | quant | prompt tokens | gen | records (evidence/platform) | first divergence index | status |\n");
    out.push_str("|---|---|---|---|---|---|---|---|\n");
    let cross: Vec<CrossParityGroup> = cross_platform_parity(records)
        .into_iter()
        .filter(|g| g.records.len() >= 2)
        .collect();
    if cross.is_empty() {
        out.push_str("| N/A | N/A | N/A | N/A | N/A | N/A | N/A | N/A |\n");
    }
    for (gi, g) in cross.iter().enumerate() {
        let mut labels: Vec<String> = Vec::new();
        for r in &g.records {
            let label = format!(
                "{} ({})",
                evidence_label_from_parts(&r.boot_env, &r.evidence),
                r.device
            );
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        let div = match (&g.status[..], g.first_divergence) {
            ("match", _) => "none".to_string(),
            (_, Some(i)) => i.to_string(),
            _ => "N/A".to_string(),
        };
        let _ = writeln!(
            out,
            "| #{} | {} | {} | {} | {} | {} | {} | {} |",
            gi,
            &g.model_sha256[..g.model_sha256.len().min(12)],
            g.quantization,
            g.prompt_len,
            g.output_tokens,
            labels.join("; "),
            div,
            g.status
        );
    }

    out.push_str("\n## Inputs\n\n");
    for r in records {
        let _ = writeln!(
            out,
            "- `{}` — device `{}`, boot_env `{}`, evidence: **{}**, backend `{}`, model `{}`, quant `{}`, failure `{}`",
            r.source,
            r.device,
            r.boot_env,
            evidence_label(r),
            r.backend,
            &r.model_sha256[..r.model_sha256.len().min(12)],
            r.quantization,
            r.failure.as_deref().unwrap_or("none"),
        );
    }
    if !analysis.notes.is_empty() {
        out.push_str("\n### Notes\n\n");
        for n in &analysis.notes {
            let _ = writeln!(out, "- {n}");
        }
    }
    out.push_str("\n## Refused comparisons\n\n");
    if analysis.refusals.is_empty() {
        out.push_str("None.\n");
    } else {
        for r in &analysis.refusals {
            let _ = writeln!(
                out,
                "- Refusing to compare `{}`: {}",
                r.files.join("` vs `"),
                r.reason
            );
        }
    }

    for (gi, g) in analysis.groups.iter().enumerate() {
        let am = platform_metrics(records, &g.android);
        let bm = platform_metrics(records, &g.baremetal);
        let cmp = compare(g, records, &am, &bm);
        let _ = writeln!(
            out,
            "\n## Group {gi}: quant `{}`, prompt `{}` ({} tokens), gen {}, workers {}, ctx {}",
            g.key.quantization,
            &g.key.prompt_sha256[..g.key.prompt_sha256.len().min(12)],
            g.prompt_len,
            g.key.output_tokens,
            g.key.workers,
            g.key.context_len
        );
        let _ = writeln!(
            out,
            "\nModel SHA-256 `{}`, prompt SHA-256 `{}`.",
            g.key.model_sha256, g.key.prompt_sha256
        );
        if let Some(reason) = &g.refusal {
            let _ = writeln!(out, "\n**Comparison refused:** {reason}");
        }
        out.push_str("\n| platform | files | evidence | device | backend | prefill tok/s med | decode tok/s med | prefill IQR / CV | TTFT ms (median / p90 / p95 / p99) | decode ms/tok (median / p90 / p95 / p99) | sustained decode tok/s | sustained end-to-end tok/s | TTFT CV | decode CV | engine memory B (weights+KV+scratch) | peak engine alloc B |\n");
        out.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        if !g.android.is_empty() {
            let ev: Vec<String> = g
                .android
                .iter()
                .map(|&i| evidence_label(&records[i]))
                .collect();
            let dev: Vec<String> = g
                .android
                .iter()
                .map(|&i| records[i].device.clone())
                .collect();
            metrics_table_row(&mut out, "android", &am, &ev.join("; "), &dev.join("; "));
        }
        if !g.baremetal.is_empty() {
            let ev: Vec<String> = g
                .baremetal
                .iter()
                .map(|&i| evidence_label(&records[i]))
                .collect();
            let dev: Vec<String> = g
                .baremetal
                .iter()
                .map(|&i| records[i].device.clone())
                .collect();
            metrics_table_row(&mut out, "bare metal", &bm, &ev.join("; "), &dev.join("; "));
        }
        for &i in &g.other {
            let om = platform_metrics(records, &[i]);
            metrics_table_row(
                &mut out,
                "other",
                &om,
                &evidence_label(&records[i]),
                &records[i].device,
            );
        }
        let _ = writeln!(out, "\n**Comparison status:** `{}`", cmp.status);
        let historical = g.mode.is_historical();
        let suffix = if historical {
            " [HISTORICAL cross-revision optimization comparison, not equivalent-build]"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "- decode speedup (bare metal / android){}: {}",
            suffix,
            fmt_ratio(cmp.speedup_decode)
        );
        let _ = writeln!(
            out,
            "- prefill speedup (bare metal / android){}: {}",
            suffix,
            fmt_ratio(cmp.speedup_prefill)
        );
        let _ = writeln!(
            out,
            "- TTFT latency reduction `(android - bare metal) / android`{}: {}",
            suffix,
            fmt_pct(cmp.latency_reduction_ttft)
        );
        let _ = writeln!(
            out,
            "- decode latency reduction `(android - bare metal) / android`{}: {}",
            suffix,
            fmt_pct(cmp.latency_reduction_decode)
        );
        let div = match cmp.parity.first_divergence {
            Some(i) => format!("first divergence at index {i}"),
            None if cmp.parity.status == "match" => "identical token sequences".to_string(),
            None => "N/A".to_string(),
        };
        let _ = writeln!(out, "- parity: `{}` ({})", cmp.parity.status, div);
    }
    out.push_str("\nSee `parity.md` for the parity detail and `prefill.svg`, `decode.svg`, `ttft.svg`, `memory.svg`, `sustained.svg` for charts.\n");
    out
}

fn first_run_latencies_ms(records: &[Record], indices: &[usize]) -> Vec<f64> {
    for &i in indices {
        if let Some(run) = records[i].runs.first() {
            if !run.token_latencies_ns.is_empty() {
                return run
                    .token_latencies_ns
                    .iter()
                    .map(|&ns| ns as f64 / 1e6)
                    .collect();
            }
        }
    }
    Vec::new()
}

/// Writes CSV, Markdown report, parity report and five SVG charts into
/// `out_dir`. Returns the written file paths.
pub fn write_outputs(
    records: &[Record],
    analysis: &Analysis,
    out_dir: &Path,
    title: &str,
) -> Result<Vec<String>, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("cannot create {}: {e}", out_dir.display()))?;

    let mut prefill_groups = Vec::new();
    let mut decode_groups = Vec::new();
    let mut ttft_groups = Vec::new();
    let mut memory_groups = Vec::new();
    let mut series = Vec::new();
    for (gi, g) in analysis.groups.iter().enumerate() {
        let am = platform_metrics(records, &g.android);
        let bm = platform_metrics(records, &g.baremetal);
        // Only physical-device platform records with a non-refused group are
        // plotted; host/QEMU values never enter hardware comparison charts.
        if !compare(g, records, &am, &bm).status.starts_with("ok") {
            continue;
        }
        let label = format!(
            "#{gi} {}/p{}g{}w{}c{}",
            g.key.quantization, g.prompt_len, g.key.output_tokens, g.key.workers, g.key.context_len
        );
        prefill_groups.push(BarGroup {
            label: label.clone(),
            android: am.prefill_tok_s,
            baremetal: bm.prefill_tok_s,
        });
        decode_groups.push(BarGroup {
            label: label.clone(),
            android: am.decode_tok_s,
            baremetal: bm.decode_tok_s,
        });
        ttft_groups.push(BarGroup {
            label: label.clone(),
            android: am.ttft_ms,
            baremetal: bm.ttft_ms,
        });
        memory_groups.push(BarGroup {
            label: label.clone(),
            android: am.engine_memory_bytes,
            baremetal: bm.engine_memory_bytes,
        });
        let a_lat = first_run_latencies_ms(records, &g.android);
        if !a_lat.is_empty() {
            series.push(LineSeries {
                label: format!("#{gi} android-hosted"),
                values_ms: a_lat,
            });
        }
        let b_lat = first_run_latencies_ms(records, &g.baremetal);
        if !b_lat.is_empty() {
            series.push(LineSeries {
                label: format!("#{gi} physical-bare-metal"),
                values_ms: b_lat,
            });
        }
    }

    let subtitle = if analysis.mode.is_historical() {
        "HISTORICAL MODE (cross-revision optimization comparison, not equivalent-build); host/QEMU are NOT hardware."
    } else {
        "Synthetic or measured inputs as labelled on each record; host/QEMU are NOT hardware."
    };
    let charts: Vec<(String, String)> = vec![
        (
            "prefill.svg".to_string(),
            bar_chart_svg(
                &format!("{title}: prefill throughput"),
                &format!("{subtitle} (higher is better)"),
                "tok/s",
                &prefill_groups,
                1.0,
                2,
            ),
        ),
        (
            "decode.svg".to_string(),
            bar_chart_svg(
                &format!("{title}: decode throughput"),
                &format!("{subtitle} (higher is better)"),
                "tok/s",
                &decode_groups,
                1.0,
                2,
            ),
        ),
        (
            "ttft.svg".to_string(),
            bar_chart_svg(
                &format!("{title}: time to first token"),
                &format!("{subtitle} (lower is better)"),
                "ms",
                &ttft_groups,
                1.0,
                3,
            ),
        ),
        (
            "memory.svg".to_string(),
            bar_chart_svg(
                &format!("{title}: engine memory (weights + KV cache + scratch)"),
                &format!("{subtitle} (all components 64-bit checked sum)"),
                "MiB",
                &memory_groups,
                1.0 / (1024.0 * 1024.0),
                3,
            ),
        ),
        (
            "sustained.svg".to_string(),
            line_chart_svg(
                &format!("{title}: sustained decode latency over time"),
                &format!("{subtitle} (first measured run per record)"),
                &series,
            ),
        ),
    ];

    let mut files = Vec::new();
    let mut write = |name: &str, content: String| -> Result<(), String> {
        let path = out_dir.join(name);
        fs::write(&path, content).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        files.push(path.display().to_string());
        Ok(())
    };
    write("results.csv", render_csv(records, analysis))?;
    write(
        "primary-comparison.csv",
        render_primary_comparison_csv(records, analysis),
    )?;
    write("report.md", render_markdown(records, analysis, title))?;
    write("parity.md", render_parity_md(records, analysis, title))?;
    for (name, svg) in charts {
        write(&name, svg)?;
    }
    Ok(files)
}

/// Convenience for callers with parsed records: analyze and write.
pub fn run(records: &[Record], out_dir: &Path, title: &str) -> Result<Vec<String>, String> {
    let analysis = analyze(records);
    write_outputs(records, &analysis, out_dir, title)
}
