//! Exact `Session::plan` accounting check against a counting allocator for
//! synthetic Llama, Qwen3.5 (MTP-free and MTP-loaded) and Granite MoE models.
mod support;

use benchmark::alloc_counter::CountingAlloc;
use inference_core::memory::{
    fill_session_memory, CONV_HISTORY, KV_CACHE, LEDGER_LEN, RECURRENT_STATE, SCRATCH,
};
use inference_core::{Model, Session, SessionOptions};
use model_format::{Gguf, Limits};
use std::alloc::System;

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

fn check_exact(label: &str, bytes: &[u8], context_len: usize) {
    let gguf = Gguf::parse(bytes, &Limits::default()).unwrap();
    let model = Model::load(&gguf).unwrap();
    let opts = SessionOptions {
        kv_type: inference_core::KvType::F32,
        context_len,
        max_bytes: u64::MAX,
    };
    for batch in [16usize, 64] {
        let label = &format!("{label} batch={batch}");
        let before_plan = ALLOC.live_bytes();
        let calls_before_plan = ALLOC.alloc_calls();
        let bytes_before_plan = ALLOC.allocated_bytes();
        let plan = Session::plan_with_prefill_batch(&model, &opts, batch).unwrap();
        // Contract 8: Session::plan performs no allocation at all (the graph
        // templates are counted, not built) and leaves live bytes unchanged.
        assert_eq!(
            ALLOC.alloc_calls(),
            calls_before_plan,
            "{label}: Session::plan performed {} allocation calls ({} bytes)",
            ALLOC.alloc_calls() - calls_before_plan,
            ALLOC.allocated_bytes() - bytes_before_plan
        );
        assert_eq!(
            ALLOC.allocated_bytes(),
            bytes_before_plan,
            "{label}: Session::plan requested bytes"
        );
        assert_eq!(ALLOC.live_bytes(), before_plan, "{label}: plan leaked heap");
        let baseline = ALLOC.live_bytes();
        let session = Session::new_with_prefill_batch(&model, opts, batch).unwrap();
        let live = ALLOC.live_bytes() - baseline;
        assert_eq!(
            plan.total_bytes(),
            live,
            "{label}: SessionPlan total {} != counting-allocator live delta {live}",
            plan.total_bytes()
        );
        let mem = session.memory();
        assert_eq!(plan.state_bytes(), mem.kv_cache_bytes, "{label}: state");
        assert_eq!(plan.scratch_bytes(), mem.scratch_bytes, "{label}: scratch");
        let mut ledger = [0u64; LEDGER_LEN];
        fill_session_memory(&session, &mut ledger);
        assert_eq!(ledger[KV_CACHE], plan.kv_cache_bytes(), "{label}: kv");
        assert_eq!(
            ledger[RECURRENT_STATE],
            plan.recurrent_state_bytes(),
            "{label}: recurrent"
        );
        assert_eq!(
            ledger[CONV_HISTORY],
            plan.conv_history_bytes(),
            "{label}: conv"
        );
        assert_eq!(
            ledger[SCRATCH],
            plan.scratch_bytes(),
            "{label}: ledger scratch"
        );
        drop(session);
    }
}

#[test]
fn session_plan_total_matches_counting_allocator_live_bytes() {
    let llama = support::synthetic_model();
    check_exact("synthetic Llama", &llama, 32);

    let qwen = support::synthetic_qwen35(false);
    check_exact("synthetic Qwen3.5 (MTP-free)", &qwen, 32);

    let qwen_mtp = support::synthetic_qwen35(true);
    check_exact("synthetic Qwen3.5 (MTP-loaded)", &qwen_mtp, 32);

    let granite = support::synthetic_granite();
    check_exact("synthetic Granite MoE", &granite, 32);
}
