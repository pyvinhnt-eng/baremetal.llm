//! Zero-allocation proof for repeated null executions of a prebuilt graph.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use backend_api::{FallbackPolicy, OpCounters};
use exec_graph::{
    execute, execute_planned, BackendId, BackendProfile, BackendRunError, ExecutionState, Graph,
    Node, NodeExecutor, NodeIndex, NullExecutor, ScheduleLimits, ScheduleStats, ScheduledBackends,
    Scheduler, ThermalSnapshot,
};

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);

struct CountingAlloc;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

// SAFETY: every method forwards to `System` with unchanged arguments and only
// updates bookkeeping atomics.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: layout is forwarded unchanged to the system allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: ptr/layout come from a matching allocation in this wrapper.
        unsafe { System.dealloc(ptr, layout) };
        LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: ptr/layout/new_size are forwarded unchanged to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null() {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            LIVE_BYTES.fetch_sub(layout.size() as u64, Ordering::Relaxed);
            LIVE_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_ptr
    }
}

#[test]
fn repeated_null_execution_allocates_nothing() {
    const NODES: usize = 574;
    let graph = common::build_llama_sized_chain(NODES);
    let mut state = ExecutionState::new();
    let mut exec = NullExecutor::new();

    // Warm up once before taking the baseline.
    let report = execute(&graph, &mut state, &mut exec).unwrap();
    assert_eq!(report.nodes_executed, NODES as u32);

    // Scheduler-wired path: plan built once before the measurement window;
    // repeated scheduled executions must also allocate nothing.
    let profile = BackendProfile::cpu_reference("cpu");
    let profiles = [profile];
    let scheduler = Scheduler::new(
        &profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::DISABLED,
    )
    .unwrap();
    let plan = scheduler.plan(&graph).unwrap();

    // X4: the eligibility hook path performs no allocations beyond the single
    // boxed placement slice owned by the returned PlacementPlan, and invokes
    // the hook once per node.
    let hook_calls_before = ALLOC_CALLS.load(Ordering::Relaxed);
    let hook_live_before = LIVE_BYTES.load(Ordering::Relaxed);
    let mut hook_invocations = 0u64;
    let hook_plan = scheduler
        .plan_with_eligibility(&graph, &mut |_node_index, _node, _backend| {
            hook_invocations += 1;
            Ok(())
        })
        .unwrap();
    let hook_calls_after = ALLOC_CALLS.load(Ordering::Relaxed);
    let hook_live_after = LIVE_BYTES.load(Ordering::Relaxed);
    assert_eq!(hook_plan.len(), NODES);
    assert_eq!(hook_invocations, NODES as u64);
    assert_eq!(
        hook_calls_after - hook_calls_before,
        1,
        "plan_with_eligibility performed {} allocations beyond the expected boxed placement slice",
        hook_calls_after - hook_calls_before
    );
    assert_eq!(
        hook_live_after - hook_live_before,
        hook_plan.heap_bytes(),
        "plan_with_eligibility live bytes must equal PlacementPlan::heap_bytes"
    );

    let counters = OpCounters::new();
    let stats = ScheduleStats::new();
    let mut planned_state = ExecutionState::new();
    let mut planned_exec = NullExecutor::new();
    struct PlannedAdapter<'a> {
        inner: &'a mut NullExecutor,
    }
    impl ScheduledBackends for PlannedAdapter<'_> {
        fn run_node(
            &mut self,
            graph: &Graph,
            node_index: NodeIndex,
            node: &Node,
            _backend: BackendId,
            _max_wait_ticks: u64,
        ) -> Result<(), BackendRunError> {
            self.inner
                .execute(graph, node_index, node)
                .map_err(|_| BackendRunError::SubmissionRejected)
        }
    }

    let calls_before = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_before = LIVE_BYTES.load(Ordering::Relaxed);
    for _ in 0..64 {
        let report = execute(&graph, &mut state, &mut exec).unwrap();
        assert_eq!(report.nodes_executed, NODES as u32);
        let mut adapter = PlannedAdapter {
            inner: &mut planned_exec,
        };
        let report = execute_planned(
            &graph,
            &mut planned_state,
            &plan,
            ScheduleLimits::SYNC,
            None,
            &mut adapter,
            FallbackPolicy::DISABLED,
            Some(&counters),
            Some(&stats),
        )
        .unwrap();
        assert_eq!(report.nodes_executed, NODES as u32);
    }
    let calls_after = ALLOC_CALLS.load(Ordering::Relaxed);
    let live_after = LIVE_BYTES.load(Ordering::Relaxed);

    assert_eq!(
        calls_after,
        calls_before,
        "execution performed {} allocations",
        calls_after - calls_before
    );
    assert_eq!(
        live_after, live_before,
        "live bytes changed from {live_before} to {live_after}"
    );
    assert_eq!(exec.executed(), (NODES * 65) as u64);
    assert_eq!(planned_exec.executed(), (NODES * 64) as u64);
    assert_eq!(stats.snapshot().placed_nodes, (NODES * 64) as u64);
}
