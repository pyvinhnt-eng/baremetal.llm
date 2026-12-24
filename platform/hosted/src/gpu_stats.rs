//! `--gpu-stats FILE`: one JSON object for a run, by phase. Times are
//! milliseconds. `docs/phase26/GPU-OFFLOAD.md` explains the fields.

use std::fmt::Write as _;
use std::time::Duration;

use compute::timing::OpTotals;
use compute::Phase;
use gpu_offload::{CpuRecord, GpuRecord, Stats};

use crate::gpu::{phase_name, type_name, Gpu, GpuOptions};

/// What the engine did in one phase.
#[derive(Debug)]
pub struct PhaseRun {
    pub phase: Phase,
    pub wall_ns: u64,
    pub tokens: usize,
    /// Summed over threads; a matmul includes its wait for the GPU.
    pub ops: OpTotals,
    /// The process's memory at the end of the phase, where the system says.
    pub memory: Option<Resident>,
}

/// `VmRSS` of `/proc/self/status` and its two parts, in bytes. GPU buffers
/// are counted only as far as the kernel counts their mappings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resident {
    pub total: u64,
    pub anonymous: u64,
    pub file: u64,
}

impl Resident {
    pub fn parse(status: &str) -> Option<Resident> {
        let field = |name: &str| {
            let line = status.lines().find_map(|l| l.strip_prefix(name))?;
            let kb = line.trim().strip_suffix("kB")?.trim();
            kb.parse::<u64>().ok()?.checked_mul(1024)
        };
        Some(Resident {
            total: field("VmRSS:")?,
            anonymous: field("RssAnon:")?,
            file: field("RssFile:")?,
        })
    }

    pub fn now() -> Option<Resident> {
        Resident::parse(&std::fs::read_to_string("/proc/self/status").ok()?)
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// The counters of one record. Each submission has one fence and one CPU wait.
fn counters(out: &mut String, s: &Stats) {
    let t = s.times;
    let _ = write!(
        out,
        "\"submissions\":{n},\"fences\":{n},\"cpu_waits\":{n},\"dispatches\":{},\
         \"bytes_up\":{},\"bytes_down\":{},\"gpu_busy_ms\":{:.3},\"submit_wait_ms\":{:.3},\
         \"command_ms\":{:.3},\"repack_ms\":{:.3},\"write_ms\":{:.3},\"read_ms\":{:.3},\
         \"sibling_ms\":{:.3},\"heat_ms\":{:.3},\"finish_wait_ms\":{:.3},\"gpu_idle_ms\":{:.3},\
         \"shared_rows\":{}",
        s.dispatches,
        s.bytes_up,
        s.bytes_down,
        ms(t.busy),
        ms(s.gpu_time),
        ms(t.command),
        ms(t.repack),
        ms(t.write),
        ms(t.read),
        ms(t.sibling),
        ms(t.heat),
        ms(t.wait),
        ms(t.idle),
        s.shared_rows,
        n = s.submissions,
    );
}

fn gpu_record(out: &mut String, r: &GpuRecord) {
    let _ = write!(
        out,
        "{{\"type\":\"{}\",\"rows\":{},\"cols\":{},\"kernel\":\"{}\",\"calls\":{},\
         \"tokens\":{},",
        type_name(r.ty),
        r.rows,
        r.cols,
        if r.gemm { "gemm" } else { "gemv" },
        r.calls,
        r.tokens,
    );
    counters(out, &r.stats);
    out.push('}');
}

fn cpu_record(out: &mut String, r: &CpuRecord) {
    let _ = write!(
        out,
        "{{\"type\":\"{}\",\"rows\":{},\"cols\":{},\"fallback\":\"{}\",\"calls\":{},\
         \"thread_ms\":{:.3}}}",
        type_name(r.ty),
        r.rows,
        r.cols,
        r.reason,
        r.calls,
        ms(r.time),
    );
}

fn list<T>(out: &mut String, items: &[T], one: impl Fn(&mut String, &T)) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        one(out, item);
    }
    out.push(']');
}

/// The whole object. `gpu` is `None` for a run that never used it.
pub fn json(options: &GpuOptions, gpu: Option<&Gpu<'_>>, phases: &[PhaseRun]) -> String {
    let (gpu_records, cpu_records) = gpu.map_or_else(Default::default, Gpu::records);
    let stats = gpu.map(Gpu::stats).unwrap_or_default();
    let shares = gpu.map_or_else(
        || {
            (
                options.percent(Phase::Prefill),
                options.percent(Phase::Decode),
            )
        },
        Gpu::shares,
    );
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\"schema\":1,\"gpu\":{{\"used\":{},\"off\":{},\"prefill_percent\":{},\
         \"decode_percent\":{},\"matrices\":{},\"weight_bytes\":{},\"ternary\":\"{}\",\
         \"file_bytes_dropped\":{}}},\"phases\":",
        gpu.is_some(),
        gpu.is_some_and(Gpu::off),
        shares.0,
        shares.1,
        stats.matrices,
        stats.weight_bytes,
        match gpu.map(Gpu::ternary) {
            Some(gpu_offload::Ternary::T2) => "t2",
            Some(gpu_offload::Ternary::Tq1) => "tq1",
            None => "",
        },
        gpu.map_or(0, Gpu::dropped_bytes),
    );
    list(&mut out, phases, |out, p| {
        let _ = write!(
            out,
            "{{\"phase\":\"{}\",\"wall_ms\":{:.3},\"tokens\":{},\"ops\":",
            phase_name(p.phase),
            p.wall_ns as f64 / 1e6,
            p.tokens
        );
        if let Some(m) = p.memory {
            // Before "ops": `write!` cannot fail on a string.
            out.truncate(out.len() - ",\"ops\":".len());
            let _ = write!(
                out,
                ",\"rss_bytes\":{},\"rss_anon_bytes\":{},\"rss_file_bytes\":{},\"ops\":",
                m.total, m.anonymous, m.file
            );
        }
        let ops: Vec<_> = p.ops.iter().filter(|o| o.2 > 0).collect();
        list(out, &ops, |out, (name, ns, calls)| {
            let _ = write!(
                out,
                "{{\"op\":\"{name}\",\"calls\":{calls},\"thread_ms\":{:.3}}}",
                *ns as f64 / 1e6
            );
        });
        out.push_str(",\"gpu\":");
        let here: Vec<_> = gpu_records.iter().filter(|r| r.phase == p.phase).collect();
        list(out, &here, |out, r| gpu_record(out, r));
        out.push_str(",\"cpu_matmuls\":");
        let here: Vec<_> = cpu_records.iter().filter(|r| r.phase == p.phase).collect();
        list(out, &here, |out, r| cpu_record(out, r));
        out.push('}');
    });
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cpu_run_is_an_object_with_its_phases_and_ops() {
        let mut ops: OpTotals = [("x", 0, 0); 11];
        ops[1] = ("matmul", 2_500_000, 3);
        let run = PhaseRun {
            phase: Phase::Decode,
            wall_ns: 4_000_000,
            tokens: 2,
            ops,
            memory: None,
        };
        assert_eq!(
            json(&GpuOptions::default(), None, &[run]),
            "{\"schema\":1,\"gpu\":{\"used\":false,\"off\":false,\"prefill_percent\":0,\
             \"decode_percent\":0,\"matrices\":0,\"weight_bytes\":0,\"ternary\":\"\",\
             \"file_bytes_dropped\":0},\"phases\":[\
             {\"phase\":\"decode\",\"wall_ms\":4.000,\"tokens\":2,\"ops\":[\
             {\"op\":\"matmul\",\"calls\":3,\"thread_ms\":2.500}],\"gpu\":[],\
             \"cpu_matmuls\":[]}]}\n"
        );
    }

    #[test]
    fn resident_memory_is_read_from_the_status_text() {
        let status = "VmRSS:\t  2048 kB\nRssAnon:\t 1024 kB\nRssFile:\t 1000 kB\n";
        let want = Resident {
            total: 2 << 20,
            anonymous: 1 << 20,
            file: 1_024_000,
        };
        assert_eq!(Resident::parse(status), Some(want));
        assert_eq!(Resident::parse("VmRSS: 1 kB"), None);
    }
}
