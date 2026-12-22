//! Release microbenchmark for the null scheduler over a Llama-sized graph.
//! Run with:
//! `cargo test --release -p exec-graph --test overhead -- --ignored --nocapture`

mod common;

use std::time::Instant;

use backend_api::{FallbackPolicy, OpCounters};
use exec_graph::{
    execute, execute_planned, BackendId, BackendProfile, BackendRunError, ExecutionState, Graph,
    Node, NodeExecutor, NodeIndex, NullExecutor, ScheduleLimits, ScheduleStats, ScheduledBackends,
    Scheduler, ThermalSnapshot,
};

#[test]
#[ignore]
fn null_scheduler_ns_per_node() {
    const NODES: usize = 574;
    const ITERATIONS: usize = 20_000;
    let graph = common::build_llama_sized_chain(NODES);
    let mut state = ExecutionState::new();
    let mut exec = NullExecutor::new();

    for _ in 0..100 {
        execute(&graph, &mut state, &mut exec).unwrap();
    }
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        let report = execute(&graph, &mut state, &mut exec).unwrap();
        assert_eq!(report.nodes_executed, NODES as u32);
    }
    let elapsed = start.elapsed();
    let total_nodes = (NODES * ITERATIONS) as f64;
    let ns_per_node = elapsed.as_nanos() as f64 / total_nodes;
    let ns_per_run = elapsed.as_nanos() as f64 / ITERATIONS as f64;
    println!(
        "overhead: nodes={NODES} iterations={ITERATIONS} execute_ns_per_node={ns_per_node:.2} execute_ns_per_run={ns_per_run:.1} execute_elapsed_ms={:.3}",
        elapsed.as_secs_f64() * 1e3
    );

    // Scheduler-wired path (placement plan lookup, fallback checks, stats).
    let profile = BackendProfile::cpu_reference("cpu");
    let profiles = [profile];
    let scheduler = Scheduler::new(
        &profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::DISABLED,
    )
    .unwrap();
    let plan = scheduler.plan(&graph).unwrap();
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
    for _ in 0..100 {
        let mut adapter = PlannedAdapter {
            inner: &mut planned_exec,
        };
        execute_planned(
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
    }
    let start = Instant::now();
    for _ in 0..ITERATIONS {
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
    let elapsed = start.elapsed();
    let planned_ns_per_node = elapsed.as_nanos() as f64 / total_nodes;
    println!(
        "overhead: nodes={NODES} iterations={ITERATIONS} planned_ns_per_node={planned_ns_per_node:.2} planned_elapsed_ms={:.3}",
        elapsed.as_secs_f64() * 1e3
    );
}
