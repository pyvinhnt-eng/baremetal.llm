use alloc::vec;
use alloc::vec::Vec;

use backend_api::{
    BackendKind, Capabilities, CpuExecutor, FallbackPolicy, FallbackReason, MatMulActivation,
    OpCounters, OpKind,
};
use backend_scalar::Scalar;
use compute::{Backend, GgmlType, WeightMatrix};
use platform_api::InlinePool;

use crate::*;

fn spec(id: u32, role: TensorRole, bytes: u64, category: Option<MemCategory>) -> TensorSpec {
    TensorSpec {
        id: TensorId(id),
        dtype: DType::F32,
        layout: Layout::RowMajor,
        shape: Shape::vector(16),
        role,
        residency: if role == TensorRole::Weight {
            Residency::HostBorrowed
        } else {
            Residency::HostOwned
        },
        bytes,
        align: Alignment::F32,
        mem_category: category,
        liveness: None,
    }
}

fn state(id: u32) -> TensorSpec {
    spec(id, TensorRole::State, 64, None)
}

fn scratch(id: u32) -> TensorSpec {
    spec(id, TensorRole::Scratch, 64, Some(MemCategory::Scratch))
}

fn node(inputs: &[TensorId], outputs: &[TensorId], layer: u16) -> Node {
    Node::null(inputs, outputs, layer).unwrap()
}

#[test]
fn builds_chain_edges_liveness_layers_and_memory_plan() {
    let tensors = [
        state(0),
        scratch(1),
        scratch(2),
        spec(3, TensorRole::Output, 32, Some(MemCategory::Scratch)),
        spec(4, TensorRole::Activation, 16, None),
    ];
    let t0 = TensorId(0);
    let t1 = TensorId(1);
    let t2 = TensorId(2);
    let t3 = TensorId(3);
    let nodes = [
        node(&[t0], &[t1], 0),
        node(&[t1], &[t2], 0),
        node(&[t0, t2], &[t3], 1),
    ];
    let graph = Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap();

    assert_eq!(graph.node_count(), 3);
    assert!(graph.dependencies(0).is_empty());
    assert_eq!(
        graph.dependencies(1),
        &[Edge {
            from: 0,
            to: 1,
            tensor: t1
        }]
    );
    // t0 is a pre-existing State input (not written by node 0), so node 2
    // depends only on node 1.
    assert_eq!(
        graph.dependencies(2),
        &[Edge {
            from: 1,
            to: 2,
            tensor: t2
        }]
    );
    assert_eq!(graph.dependents(0), &[1]);
    assert_eq!(graph.dependents(1), &[2]);
    assert!(graph.dependents(2).is_empty());
    assert_eq!(graph.edges().len(), 2);

    assert_eq!(
        graph.tensors()[0].liveness,
        Some(Liveness { first: 0, last: 2 })
    );
    assert_eq!(
        graph.tensors()[1].liveness,
        Some(Liveness { first: 0, last: 1 })
    );
    assert_eq!(
        graph.tensors()[2].liveness,
        Some(Liveness { first: 1, last: 2 })
    );
    assert_eq!(
        graph.tensors()[3].liveness,
        Some(Liveness { first: 2, last: 2 })
    );
    assert_eq!(graph.tensors()[4].liveness, None);
    assert_eq!(graph.tensor(t1).unwrap().bytes, 64);

    assert_eq!(
        graph.layer_starts(),
        &[
            LayerStart { layer: 0, node: 0 },
            LayerStart { layer: 1, node: 2 }
        ]
    );
    let plan = graph.memory_plan();
    assert_eq!(plan.allocations, 3);
    assert_eq!(plan.admitted_bytes, 160);
    assert_eq!(plan.ledger.live(), 160);
    assert_eq!(plan.ledger.peak_live, 160);
    assert_eq!(plan.ledger.category(MemCategory::Scratch), 160);
    assert_eq!(plan.ledger.admission_refusals, 0);
}

#[test]
fn in_place_and_scratch_reuse_are_declared() {
    let tensors = [state(0), scratch(1), spec(2, TensorRole::Weight, 32, None)];
    let t0 = TensorId(0);
    let t1 = TensorId(1);
    let t2 = TensorId(2);

    let in_place = Node::null_with_flags(&[t0], &[t0], 0, NodeFlags::WRITES_IN_PLACE).unwrap();
    let graph = Graph::build(&[tensors[0]], &[in_place], MemoryLimits::UNBOUNDED).unwrap();
    assert!(graph.dependencies(0).is_empty());
    assert_eq!(
        graph.tensors()[0].liveness,
        Some(Liveness { first: 0, last: 0 })
    );

    // Scratch may be rewritten by several nodes; the second write has a WAW
    // dependency on the first. Weight is read-only.
    let n0 = node(&[t2], &[t1], 0);
    let n1 = node(&[t0, t2], &[t1], 0);
    let n2 = node(&[t1], &[], 1);
    let graph = Graph::build(&tensors, &[n0, n1, n2], MemoryLimits::UNBOUNDED).unwrap();
    assert_eq!(
        graph.dependencies(1),
        &[Edge {
            from: 0,
            to: 1,
            tensor: t1
        }]
    );
    assert_eq!(
        graph.dependencies(2),
        &[Edge {
            from: 1,
            to: 2,
            tensor: t1
        }]
    );
    assert_eq!(
        graph.tensors()[1].liveness,
        Some(Liveness { first: 0, last: 2 })
    );
}

#[test]
fn rejects_undeclared_alias_and_writes_to_weight() {
    let tensors = [state(0), spec(1, TensorRole::Weight, 32, None)];
    let t0 = TensorId(0);
    let t1 = TensorId(1);

    let bad = node(&[t0], &[t0], 0);
    assert_eq!(
        Graph::build(&tensors, &[bad], MemoryLimits::UNBOUNDED),
        Err(BuildError::UndeclaredInPlace {
            node: 0,
            tensor: t0
        })
    );

    let write_weight = node(&[], &[t1], 0);
    assert_eq!(
        Graph::build(&tensors, &[write_weight], MemoryLimits::UNBOUNDED),
        Err(BuildError::WriteToWeight {
            node: 0,
            tensor: t1
        })
    );
}

#[test]
fn rejects_unknown_tensor_duplicate_output_bad_id_and_shape() {
    let tensors = [state(0), scratch(1)];
    let t0 = TensorId(0);
    let t1 = TensorId(1);
    let t9 = TensorId(9);

    let unknown = node(&[t9], &[], 0);
    assert_eq!(
        Graph::build(&tensors, &[unknown], MemoryLimits::UNBOUNDED),
        Err(BuildError::UnknownTensor {
            node: 0,
            tensor: t9
        })
    );

    let dup = node(&[t0], &[t1, t1], 0);
    assert_eq!(
        Graph::build(&tensors, &[dup], MemoryLimits::UNBOUNDED),
        Err(BuildError::DuplicateOutput {
            node: 0,
            tensor: t1
        })
    );

    let mut wrong_id = tensors;
    wrong_id[0].id = TensorId(5);
    assert_eq!(
        Graph::build(&wrong_id, &[], MemoryLimits::UNBOUNDED),
        Err(BuildError::TensorIdMismatch {
            index: 0,
            id: TensorId(5)
        })
    );

    let mut bad_shape = [state(0)];
    bad_shape[0].shape = Shape::new([0, 0, 0, 0], 1);
    assert_eq!(
        Graph::build(&bad_shape, &[], MemoryLimits::UNBOUNDED),
        Err(BuildError::InvalidShape { tensor: t0 })
    );
}

#[test]
fn rejects_consumer_before_producer_and_unproduced_tensor() {
    let tensors = [scratch(0), scratch(1)];
    let t0 = TensorId(0);
    let t1 = TensorId(1);

    // Node 0 reads t0 before node 1 produces it.
    let n0 = node(&[t0], &[t1], 0);
    let n1 = node(&[], &[t0], 0);
    assert_eq!(
        Graph::build(&tensors, &[n0, n1], MemoryLimits::UNBOUNDED),
        Err(BuildError::DependencyOrder {
            node: 0,
            tensor: t0,
            producer: Some(1)
        })
    );

    // Scratch input with no producer at all.
    let n0 = node(&[t0], &[], 0);
    assert_eq!(
        Graph::build(&tensors, &[n0], MemoryLimits::UNBOUNDED),
        Err(BuildError::DependencyOrder {
            node: 0,
            tensor: t0,
            producer: None
        })
    );
}

#[test]
fn rejects_multiple_producers_for_activation_but_allows_state() {
    let tensors = [spec(0, TensorRole::Activation, 16, None), state(1)];
    let t0 = TensorId(0);
    let t1 = TensorId(1);

    let n0 = node(&[], &[t0], 0);
    let n1 = node(&[], &[t0], 0);
    assert_eq!(
        Graph::build(&tensors, &[n0, n1], MemoryLimits::UNBOUNDED),
        Err(BuildError::MultipleProducers {
            node: 1,
            tensor: t0,
            previous: 0
        })
    );

    let s0 = Node::null_with_flags(&[t1], &[t1], 0, NodeFlags::WRITES_IN_PLACE).unwrap();
    let s1 = Node::null_with_flags(&[t1], &[t1], 1, NodeFlags::WRITES_IN_PLACE).unwrap();
    let graph = Graph::build(&tensors, &[s0, s1], MemoryLimits::UNBOUNDED).unwrap();
    assert_eq!(graph.node_count(), 2);
    assert_eq!(
        graph.dependencies(1),
        &[Edge {
            from: 0,
            to: 1,
            tensor: t1
        }]
    );
}

#[test]
fn rejects_too_many_operands() {
    let inputs = [
        TensorId(0),
        TensorId(1),
        TensorId(2),
        TensorId(3),
        TensorId(4),
    ];
    assert_eq!(
        Node::null(&inputs, &[], 0),
        Err(BuildError::TooManyOperands {
            inputs: 5,
            outputs: 0,
            max: MAX_NODE_OPERANDS
        })
    );
}

#[test]
fn admission_refuses_over_budget_and_fragmentation() {
    let tensors = [scratch(0)];
    let t0 = TensorId(0);

    let over_budget = MemoryLimits {
        budget: Some(63),
        ..MemoryLimits::UNBOUNDED
    };
    assert_eq!(
        Graph::build(&tensors, &[], over_budget),
        Err(BuildError::AdmissionRefused {
            tensor: t0,
            bytes: 64,
            category: MemCategory::Scratch
        })
    );

    let fragmented = MemoryLimits {
        budget: Some(1000),
        largest_free_block: Some(63),
        ..MemoryLimits::UNBOUNDED
    };
    assert_eq!(
        Graph::build(&tensors, &[], fragmented),
        Err(BuildError::AdmissionRefused {
            tensor: t0,
            bytes: 64,
            category: MemCategory::Scratch
        })
    );

    let exact = MemoryLimits {
        budget: Some(64),
        largest_free_block: Some(64),
        ..MemoryLimits::UNBOUNDED
    };
    let graph = Graph::build(&tensors, &[], exact).unwrap();
    assert_eq!(graph.memory_plan().ledger.largest_free_block, Some(0));
    assert_eq!(graph.memory_plan().ledger.live(), 64);
}

#[test]
fn admission_consumes_budget_and_largest_block_across_tensors() {
    let tensors = [
        spec(0, TensorRole::Scratch, 60, Some(MemCategory::Scratch)),
        spec(1, TensorRole::Scratch, 60, Some(MemCategory::Temporary)),
    ];
    let t1 = TensorId(1);

    let fragmented = MemoryLimits {
        budget: Some(1000),
        largest_free_block: Some(100),
        ..MemoryLimits::UNBOUNDED
    };
    assert_eq!(
        Graph::build(&tensors, &[], fragmented),
        Err(BuildError::AdmissionRefused {
            tensor: t1,
            bytes: 60,
            category: MemCategory::Temporary
        })
    );

    let over_budget = MemoryLimits {
        budget: Some(100),
        ..MemoryLimits::UNBOUNDED
    };
    assert_eq!(
        Graph::build(&tensors, &[], over_budget),
        Err(BuildError::AdmissionRefused {
            tensor: t1,
            bytes: 60,
            category: MemCategory::Temporary
        })
    );

    let ok = MemoryLimits {
        budget: Some(1000),
        largest_free_block: Some(120),
        ..MemoryLimits::UNBOUNDED
    };
    let graph = Graph::build(&tensors, &[], ok).unwrap();
    let plan = graph.memory_plan();
    assert_eq!(plan.allocations, 2);
    assert_eq!(plan.admitted_bytes, 120);
    assert_eq!(plan.ledger.live(), 120);
    assert_eq!(plan.ledger.category(MemCategory::Scratch), 60);
    assert_eq!(plan.ledger.category(MemCategory::Temporary), 60);
    assert_eq!(plan.ledger.largest_free_block, Some(0));
}

struct RecordingExecutor {
    order: Vec<u32>,
    fail_at: Option<u32>,
}

impl NodeExecutor for RecordingExecutor {
    fn execute(
        &mut self,
        _graph: &Graph,
        node_index: NodeIndex,
        _node: &Node,
    ) -> Result<(), ExecError> {
        self.order.push(node_index);
        if self.fail_at == Some(node_index) {
            return Err(ExecError::NodeFailed { node: node_index });
        }
        Ok(())
    }
}

fn diamond() -> Graph {
    let tensors = [
        state(0),
        scratch(1),
        scratch(2),
        scratch(3),
        spec(4, TensorRole::Output, 64, None),
    ];
    let t0 = TensorId(0);
    let t1 = TensorId(1);
    let t2 = TensorId(2);
    let t3 = TensorId(3);
    let t4 = TensorId(4);
    let nodes = [
        node(&[t0], &[t1], 0),
        node(&[t1], &[t2], 0),
        node(&[t1], &[t3], 0),
        node(&[t2, t3], &[t4], 1),
    ];
    Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap()
}

#[test]
fn null_executor_runs_dependencies_before_consumers_and_repeats() {
    let graph = diamond();
    let mut state = ExecutionState::new();
    let mut exec = NullExecutor::new();
    let first = execute(&graph, &mut state, &mut exec).unwrap();
    assert_eq!(first.nodes_executed, 4);
    assert_eq!(exec.executed(), 4);
    let second = execute(&graph, &mut state, &mut exec).unwrap();
    assert_eq!(second.nodes_executed, 4);
    assert_eq!(exec.executed(), 8);

    let mut recording = RecordingExecutor {
        order: Vec::new(),
        fail_at: None,
    };
    let report = execute(&graph, &mut state, &mut recording).unwrap();
    assert_eq!(report.nodes_executed, 4);
    let order = &recording.order;
    assert_eq!(order.len(), 4);
    let pos = |n: u32| order.iter().position(|&x| x == n).unwrap();
    assert!(pos(0) < pos(1));
    assert!(pos(0) < pos(2));
    assert!(pos(1) < pos(3));
    assert!(pos(2) < pos(3));
    let first_run = recording.order.clone();
    recording.order.clear();
    execute(&graph, &mut state, &mut recording).unwrap();
    assert_eq!(recording.order, first_run);
}

#[test]
fn node_failure_propagates_and_next_run_resets() {
    let graph = diamond();
    let mut state = ExecutionState::new();
    let mut exec = RecordingExecutor {
        order: Vec::new(),
        fail_at: Some(1),
    };
    assert_eq!(
        execute(&graph, &mut state, &mut exec),
        Err(ExecError::NodeFailed { node: 1 })
    );
    assert!(exec.order.contains(&1));
    exec.fail_at = None;
    exec.order.clear();
    let report = execute(&graph, &mut state, &mut exec).unwrap();
    assert_eq!(report.nodes_executed, 4);
    assert_eq!(exec.order.len(), 4);
}

#[test]
fn empty_graph_executes_without_work() {
    let graph = Graph::build(&[], &[], MemoryLimits::UNBOUNDED).unwrap();
    let mut state = ExecutionState::new();
    let mut exec = NullExecutor::new();
    let report = execute(&graph, &mut state, &mut exec).unwrap();
    assert_eq!(report.nodes_executed, 0);
    assert_eq!(exec.executed(), 0);
    assert_eq!(graph.memory_plan().allocations, 0);
}

fn matmul_plan_graph(mode: MatMulMode, weights: &[u16], rows: &[u32], cols: u32) -> Graph {
    let op = MatMulOp::group(weights, rows, cols, mode).unwrap();
    let borrowed = |id, dtype, role| TensorSpec {
        id,
        dtype,
        layout: Layout::RowMajor,
        shape: Shape::vector(1),
        role,
        residency: Residency::HostBorrowed,
        bytes: 0,
        align: Alignment::F32,
        mem_category: None,
        liveness: None,
    };
    let specs = [
        borrowed(TensorId(0), DType::F32, TensorRole::Input),
        borrowed(TensorId(1), DType::Q8_0, TensorRole::Input),
        borrowed(TensorId(2), DType::F32, TensorRole::Output),
    ];
    let node = Node::matmul(op, TensorId(0), TensorId(1), TensorId(2), 0);
    Graph::build(&specs, &[node], MemoryLimits::UNBOUNDED).unwrap()
}

#[test]
fn matmul_node_validation_and_group_helper() {
    let tensors = [
        spec(0, TensorRole::Input, 0, None),
        spec(1, TensorRole::Input, 0, None),
        spec(2, TensorRole::Output, 0, None),
    ];
    let op = MatMulOp::group(
        &[0, 1, 2, 3, 4],
        &[1, 1, 1, 1, 1],
        4,
        MatMulMode::MatVecFused,
    );
    assert!(op.is_none());
    let op = MatMulOp::group(&[0, 1], &[1], 4, MatMulMode::MatVecFused);
    assert!(op.is_none());
    let op = MatMulOp::group(&[], &[], 4, MatMulMode::MatVecFused);
    assert!(op.is_none());
    let valid = MatMulOp::single(0, 4, 8, MatMulMode::MatVecFused);
    let node = Node::matmul(valid, TensorId(0), TensorId(1), TensorId(2), 0);
    assert!(Graph::build(&tensors, &[node], MemoryLimits::UNBOUNDED).is_ok());

    let mut missing_q8 = node;
    missing_q8.inputs[1] = None;
    assert_eq!(
        Graph::build(&tensors, &[missing_q8], MemoryLimits::UNBOUNDED),
        Err(BuildError::InvalidMatMul { node: 0 })
    );

    let pooled_group = MatMulOp::group(&[0, 1], &[4, 4], 8, MatMulMode::MatMulPooled).unwrap();
    let node = Node::matmul(pooled_group, TensorId(0), TensorId(1), TensorId(2), 0);
    assert_eq!(
        Graph::build(&tensors, &[node], MemoryLimits::UNBOUNDED),
        Err(BuildError::InvalidMatMul { node: 0 })
    );
}

fn f32_weight(rows: usize, cols: usize, seed: f32) -> (Vec<u8>, Vec<f32>) {
    let mut vals = Vec::with_capacity(rows * cols);
    let mut bytes = Vec::with_capacity(rows * cols * 4);
    for i in 0..rows * cols {
        let v = (i as f32 + 1.0) * seed;
        vals.push(v);
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    (bytes, vals)
}

#[test]
fn cpu_executor_matches_direct_kernels_for_fused_and_pooled() {
    let (b0, _) = f32_weight(4, 8, 0.125);
    let (b1, _) = f32_weight(2, 8, -0.25);
    let w0 = WeightMatrix::new(GgmlType::F32, 4, 8, &b0).unwrap();
    let w1 = WeightMatrix::new(GgmlType::F32, 2, 8, &b1).unwrap();
    let x: [f32; 8] = [0.5, -1.0, 2.0, 0.25, 1.5, -0.75, 0.0, 3.0];
    let backend = Scalar;
    let counters = OpCounters::new();
    let exec = CpuExecutor::new(&backend, &counters);
    let pool = InlinePool;

    // Fused single-token group: one logical MatMul per matrix.
    let graph = matmul_plan_graph(MatMulMode::MatVecFused, &[0, 1], &[4, 2], 8);
    let mut state = ExecutionState::new();
    let mut out = [0.0f32; 6];
    let call = CpuMatMulCall {
        weights: &[w0, w1],
        x: &x,
        xq: None,
        xq_k: None,
        out: &mut out,
        staging: &[],
        tokens: 1,
    };
    let mut cpu = CpuMatMulExecutor::new(&exec, &pool, call);
    execute(&graph, &mut state, &mut cpu).unwrap();
    let mut want = [0.0f32; 6];
    let act = compute::Activation {
        f32: &x,
        q8: None,
        q8_k: None,
    };
    backend.matvec(&w0, &act, 0..4, &mut want[..4]);
    backend.matvec(&w1, &act, 0..2, &mut want[4..]);
    assert_eq!(
        out.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        want.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
    );
    assert_eq!(counters.snapshot().matmul, 2);

    // Pooled batched matmul (3 tokens) records one logical MatMul.
    let graph = matmul_plan_graph(MatMulMode::MatMulPooled, &[0], &[4], 8);
    let x3: [f32; 24] = core::array::from_fn(|i| (i as f32 - 5.0) * 0.25);
    let mut out3 = [0.0f32; 12];
    let call = CpuMatMulCall {
        weights: &[w0],
        x: &x3,
        xq: None,
        xq_k: None,
        out: &mut out3,
        staging: &[],
        tokens: 3,
    };
    let mut cpu = CpuMatMulExecutor::new(&exec, &pool, call);
    execute(&graph, &mut state, &mut cpu).unwrap();
    let mut want3 = [0.0f32; 12];
    backend.matmul(&w0, &x3, None, None, 3, 0..4, &mut want3);
    assert_eq!(
        out3.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        want3.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
    );
    assert_eq!(counters.snapshot().matmul, 3);

    // Shape mismatch in the binding table is a typed error.
    let mut out_bad = [0.0f32; 5];
    let call = CpuMatMulCall {
        weights: &[w0, w1],
        x: &x,
        xq: None,
        xq_k: None,
        out: &mut out_bad,
        staging: &[],
        tokens: 1,
    };
    let graph_bad = matmul_plan_graph(MatMulMode::MatVecFused, &[0], &[4], 8);
    let mut cpu = CpuMatMulExecutor::new(&exec, &pool, call);
    assert_eq!(
        execute(&graph_bad, &mut state, &mut cpu),
        Err(ExecError::InvalidBinding)
    );
}

#[test]
fn graph_validates_scale_and_moe_ffn_nodes() {
    let tensors = [state(0)];
    let t0 = TensorId(0);
    let nodes = [
        Node::new(
            NodeOp::Scale(ScaleOp {
                cols: 16,
                alpha_bits: 2.0f32.to_bits(),
            }),
            &[t0],
            &[t0],
            0,
            NodeFlags::WRITES_IN_PLACE,
        )
        .unwrap(),
        Node::new(
            NodeOp::MoeFfn(MoeFfnOp {
                cols: 16,
                n_ff: 32,
                n_expert: 4,
                n_expert_used: 2,
            }),
            &[t0],
            &[t0],
            0,
            NodeFlags::WRITES_IN_PLACE,
        )
        .unwrap(),
    ];
    let graph = Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap();
    assert_eq!(graph.node_count(), 2);

    let bad_moe = Node::new(
        NodeOp::MoeFfn(MoeFfnOp {
            cols: 16,
            n_ff: 32,
            n_expert: 4,
            n_expert_used: 5,
        }),
        &[t0],
        &[t0],
        0,
        NodeFlags::WRITES_IN_PLACE,
    )
    .unwrap();
    assert_eq!(
        Graph::build(&tensors, &[bad_moe], MemoryLimits::UNBOUNDED).unwrap_err(),
        BuildError::InvalidNodeOp { node: 0 }
    );
    let bad_scale = Node::new(
        NodeOp::Scale(ScaleOp {
            cols: 0,
            alpha_bits: 1.0f32.to_bits(),
        }),
        &[t0],
        &[t0],
        0,
        NodeFlags::WRITES_IN_PLACE,
    )
    .unwrap();
    assert_eq!(
        Graph::build(&tensors, &[bad_scale], MemoryLimits::UNBOUNDED).unwrap_err(),
        BuildError::InvalidNodeOp { node: 0 }
    );
}

#[test]
fn template_shape_matches_built_graph_heap_without_allocating() {
    // Multi-producer scratch/state, in-place updates, a WAR dependency and
    // layer-run boundaries: every count `Graph::shape` reports must equal the
    // boxed-slice heap `Graph::build` materialises from the same templates.
    let tensors = [
        state(0),
        scratch(1),
        scratch(2),
        spec(3, TensorRole::Output, 32, Some(MemCategory::Scratch)),
        spec(4, TensorRole::Activation, 16, None),
    ];
    let t0 = TensorId(0);
    let t1 = TensorId(1);
    let t2 = TensorId(2);
    let t3 = TensorId(3);
    let t4 = TensorId(4);
    let nodes = [
        node(&[t0], &[t1], 0),
        node(&[t1], &[t2], 0),
        node(&[t0, t2], &[t3], 1),
        node(&[t3], &[t4], 1),
        node(&[t4], &[t2], 2),
        node(&[t2], &[t1], 2),
    ];
    let graph = Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap();
    let shape = Graph::shape(&tensors, &nodes).unwrap();
    assert_eq!(shape.tensors, graph.tensors().len());
    assert_eq!(shape.nodes, graph.node_count());
    assert_eq!(shape.edges, graph.edges().len());
    assert_eq!(shape.out_targets, graph.out_targets_len());
    assert_eq!(shape.layer_starts, graph.layer_starts().len());
    assert_eq!(shape.heap(), graph.heap());
    assert_eq!(shape.heap_bytes(), graph.heap_bytes());

    // Empty and single-node templates too.
    let empty = Graph::build(&[], &[], MemoryLimits::UNBOUNDED).unwrap();
    let empty_shape = Graph::shape(&[], &[]).unwrap();
    assert_eq!(empty_shape.heap(), empty.heap());
    let single_nodes = [node(&[], &[t0], 0)];
    let single = Graph::build(&tensors[..1], &single_nodes, MemoryLimits::UNBOUNDED).unwrap();
    let single_shape = Graph::shape(&tensors[..1], &single_nodes).unwrap();
    assert_eq!(single_shape.heap(), single.heap());

    // Shape runs the same validation as build for invalid templates.
    let bad = [Node::null(&[TensorId(9)], &[], 0).unwrap()];
    assert_eq!(
        Graph::shape(&tensors, &bad),
        Err(BuildError::UnknownTensor {
            node: 0,
            tensor: TensorId(9)
        })
    );
}

// ---------------------------------------------------------------------------
// Phase 21 X4: additive contract-aware eligibility hook
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct HookWeightContract {
    weight_ty: DType,
    activation: MatMulActivation,
    tokens: u32,
}

fn hook_graph() -> Graph {
    let tensor = |id: u32, dtype: DType| TensorSpec {
        id: TensorId(id),
        dtype,
        layout: Layout::RowMajor,
        shape: Shape::vector(8),
        role: TensorRole::State,
        residency: Residency::HostOwned,
        bytes: 64,
        align: Alignment::F32,
        mem_category: None,
        liveness: None,
    };
    let mut tensors = Vec::new();
    for id in 0..11u32 {
        let dtype = if matches!(id, 3 | 6 | 9) {
            DType::Q8_0
        } else {
            DType::F32
        };
        tensors.push(tensor(id, dtype));
    }
    let tensors = tensors.into_boxed_slice();
    let nodes = [
        Node::new(
            NodeOp::RmsNorm(RmsNormOp {
                cols: 8,
                eps_bits: 1e-5f32.to_bits(),
                weight: 0,
            }),
            &[TensorId(0)],
            &[TensorId(1)],
            0,
            NodeFlags::NONE,
        )
        .unwrap(),
        Node::matmul(
            MatMulOp::single(0, 4, 8, MatMulMode::MatVecFused),
            TensorId(2),
            TensorId(3),
            TensorId(4),
            0,
        ),
        Node::matmul(
            MatMulOp::single(1, 4, 8, MatMulMode::MatMulPooled),
            TensorId(5),
            TensorId(6),
            TensorId(7),
            0,
        ),
        Node::matmul(
            MatMulOp::single(2, 4, 8, MatMulMode::MatVecFused),
            TensorId(8),
            TensorId(9),
            TensorId(10),
            0,
        ),
    ];
    // `tensors` is a boxed slice; Graph::build takes `&[TensorSpec]`.
    Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap()
}

fn hook_accel_caps() -> Capabilities {
    let mut caps = Capabilities::cpu_reference("mock-accel", 1 << 30, 1024);
    caps.kind = BackendKind::Accelerator;
    caps.ops = OpKind::MatMul.bit();
    caps.weight_dtypes = DType::F32.bit() | DType::Q8_0.bit();
    // Deliberately omit Q8_0 activation support: the generic
    // `profile_eligible` misfit would reject a MatMul node's unused Q8_0
    // operand even for an f32 activation contract. The hook owns this check.
    caps.activation_dtypes = DType::F32.bit();
    caps.q8_0_f32_activation = true;
    caps.max_batch_tokens = 2;
    caps.supports_device_buffers = true;
    caps.accepts_whole_graph = false;
    caps.host_alignment = Alignment::PAGE4K;
    caps.max_graph_ops = 0;
    caps
}

fn hook_profiles(accel: Capabilities) -> [BackendProfile; 2] {
    let cpu_caps = Capabilities::cpu_reference("cpu", u64::MAX / 4, u32::MAX);
    let mut cpu_costs = BackendCosts::default();
    for op in [OpKind::MatMul, OpKind::RmsNorm, OpKind::Axpy] {
        cpu_costs.timing[op.index()] = Some(OpTimingSample::new(100, 1));
    }
    [
        BackendProfile {
            capabilities: cpu_caps,
            costs: cpu_costs,
            state: BackendState::default(),
            residency: BackendResidency::Host,
        },
        BackendProfile {
            capabilities: accel,
            costs: BackendCosts::default(),
            state: BackendState::default(),
            residency: BackendResidency::Device,
        },
    ]
}

fn hook_accepts(
    caps: &Capabilities,
    contracts: &[Option<HookWeightContract>; 4],
    node_index: NodeIndex,
    node: &Node,
) -> Result<(), FallbackReason> {
    let NodeOp::MatMul(_) = node.op else {
        return Err(FallbackReason::UnsupportedOp);
    };
    let Some(contract) = contracts[node_index as usize] else {
        return Err(FallbackReason::UnsupportedOp);
    };
    if !caps.supports_op(OpKind::MatMul) {
        return Err(FallbackReason::UnsupportedOp);
    }
    if !caps.supports_device_buffers {
        return Err(FallbackReason::DeviceBufferUnavailable);
    }
    if !caps.supports_weight(contract.weight_ty)
        || !caps.supports_matmul_contract(contract.weight_ty, contract.activation)
    {
        return Err(FallbackReason::UnsupportedDType);
    }
    if contract.tokens > caps.max_batch_tokens {
        return Err(FallbackReason::ExceedsLimit);
    }
    Ok(())
}

#[test]
fn eligibility_hook_places_per_node_and_hook_cpu_is_not_a_fallback() {
    let graph = hook_graph();
    let caps = hook_accel_caps();
    let profiles = hook_profiles(caps);
    let scheduler = Scheduler::new(
        &profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::DISABLED,
    )
    .unwrap()
    .with_primary(1)
    .unwrap();
    let contracts = [
        None,
        Some(HookWeightContract {
            weight_ty: DType::F32,
            activation: MatMulActivation::F32,
            tokens: 1,
        }),
        Some(HookWeightContract {
            weight_ty: DType::Q8_0,
            activation: MatMulActivation::F32,
            tokens: 4,
        }),
        Some(HookWeightContract {
            weight_ty: DType::Q4_0,
            activation: MatMulActivation::F32,
            tokens: 1,
        }),
    ];
    let mut accel_calls = [0u32; 4];
    let plan = {
        let mut hook = |node_index: NodeIndex,
                        node: &Node,
                        backend: BackendId|
         -> Result<(), FallbackReason> {
            if backend == 0 {
                return Ok(());
            }
            accel_calls[node_index as usize] += 1;
            hook_accepts(&caps, &contracts, node_index, node)
        };
        scheduler.plan_with_eligibility(&graph, &mut hook).unwrap()
    };
    assert_eq!(accel_calls, [1, 1, 1, 1]);
    assert_eq!(
        plan.get(0).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: None
        }
    );
    // Accepted f32 contract despite the unused Q8_0 graph operand and the
    // non-host alignment (generic profile_eligible would have rejected both).
    assert_eq!(
        plan.get(1).unwrap(),
        NodePlacement {
            backend: 1,
            fallback_reason: None
        }
    );
    // ExceedsLimit (tokens 4 > max_batch_tokens 2): placed normally on CPU.
    assert_eq!(
        plan.get(2).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: None
        }
    );
    // UnsupportedDType (Q4_0 + F32): placed normally on CPU.
    assert_eq!(
        plan.get(3).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: None
        }
    );
    assert!(plan
        .placements()
        .iter()
        .all(|placement| placement.fallback_reason.is_none()));
    assert_eq!(plan.summary().ops_per_backend, [3, 1, 0, 0]);
    assert_eq!(
        plan.heap_bytes(),
        PlacementPlan::heap_bytes_for_nodes(graph.node_count())
    );

    struct Recorder {
        runs: Vec<(BackendId, NodeIndex)>,
        fail_accel_once: bool,
        failed: bool,
    }
    impl ScheduledBackends for Recorder {
        fn run_node(
            &mut self,
            _graph: &Graph,
            node_index: NodeIndex,
            _node: &Node,
            backend: BackendId,
            _max_wait_ticks: u64,
        ) -> Result<(), BackendRunError> {
            self.runs.push((backend, node_index));
            if self.fail_accel_once && backend == 1 && !self.failed {
                self.failed = true;
                return Err(BackendRunError::SubmissionRejected);
            }
            Ok(())
        }
    }

    // Hook-CPU nodes ran where they were placed and are not fallbacks.
    let counters = OpCounters::new();
    let stats = ScheduleStats::new();
    let mut state = ExecutionState::new();
    let mut recorder = Recorder {
        runs: Vec::new(),
        fail_accel_once: false,
        failed: false,
    };
    execute_planned(
        &graph,
        &mut state,
        &plan,
        ScheduleLimits::SYNC,
        None,
        &mut recorder,
        FallbackPolicy::DISABLED,
        Some(&counters),
        Some(&stats),
    )
    .unwrap();
    recorder.runs.sort_unstable_by_key(|&(_, node)| node);
    assert_eq!(recorder.runs, vec![(0, 0), (1, 1), (0, 2), (0, 3)]);
    assert_eq!(counters.fallback_snapshot().total(), 0);
    let snap = stats.snapshot();
    assert_eq!(snap.executed_nodes, 4);
    assert_eq!(snap.placed_nodes, 4);
    assert_eq!(snap.fallback_nodes, 0);

    // Runtime failure of the accelerator-placed node is the only fallback:
    // the hook-CPU nodes remain normal placements.
    let counters = OpCounters::new();
    let stats = ScheduleStats::new();
    let mut state = ExecutionState::new();
    let mut recorder = Recorder {
        runs: Vec::new(),
        fail_accel_once: true,
        failed: false,
    };
    execute_planned(
        &graph,
        &mut state,
        &plan,
        ScheduleLimits::SYNC,
        None,
        &mut recorder,
        FallbackPolicy::PER_OP_EXACT,
        Some(&counters),
        Some(&stats),
    )
    .unwrap();
    let fallback = counters.fallback_snapshot();
    assert_eq!(
        fallback.get(OpKind::MatMul, FallbackReason::SubmissionRejected),
        1
    );
    assert_eq!(fallback.total(), 1);
    let snap = stats.snapshot();
    assert_eq!(snap.executed_nodes, 4);
    assert_eq!(snap.placed_nodes, 3);
    assert_eq!(snap.fallback_nodes, 1);
    // Node 1 ran once on accelerator and once on the CPU fallback; other
    // nodes ran only on their planned CPU backend.
    let node1_runs: Vec<BackendId> = recorder
        .runs
        .iter()
        .filter(|&&(_, node)| node == 1)
        .map(|&(backend, _)| backend)
        .collect();
    assert_eq!(node1_runs, vec![1, 0]);
    for node in [0u32, 2, 3] {
        let runs: Vec<BackendId> = recorder
            .runs
            .iter()
            .filter(|&&(_, n)| n == node)
            .map(|&(backend, _)| backend)
            .collect();
        assert_eq!(runs, vec![0]);
    }
}

#[test]
fn with_primary_semantics_unchanged_without_hook_and_hook_reject_reason_surfaces() {
    let graph = hook_graph();
    let profiles = hook_profiles(hook_accel_caps());
    let scheduler_disabled = Scheduler::new(
        &profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::DISABLED,
    )
    .unwrap()
    .with_primary(1)
    .unwrap();
    // No hook: existing with_primary capability-gap semantics are intact.
    assert_eq!(
        scheduler_disabled.plan(&graph),
        Err(ScheduleError::CapabilityGap {
            node: 0,
            backend: 1,
            reason: FallbackReason::UnsupportedOp
        })
    );
    let scheduler_exact = Scheduler::new(
        &profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::PER_OP_EXACT,
    )
    .unwrap()
    .with_primary(1)
    .unwrap();
    let plan = scheduler_exact.plan(&graph).unwrap();
    assert_eq!(
        plan.get(0).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: Some(FallbackReason::UnsupportedOp)
        }
    );
    // The generic profile_eligible still applies host-alignment (and unused
    // Q8_0 operand) checks when no hook is supplied; hook mode bypasses those
    // misfits as tested above.
    assert_eq!(
        plan.get(1).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: Some(FallbackReason::HostAlignment)
        }
    );

    // If the hook rejects every backend, its reason becomes the typed error.
    let mut reject = |_node_index: NodeIndex,
                      _node: &Node,
                      _backend: BackendId|
     -> Result<(), FallbackReason> { Err(FallbackReason::NumericalRefusal) };
    assert_eq!(
        scheduler_disabled.plan_with_eligibility(&graph, &mut reject),
        Err(ScheduleError::NoEligibleBackend {
            node: 0,
            reason: FallbackReason::NumericalRefusal
        })
    );

    // A poisoned accelerator is skipped in hook mode and its node placed on
    // the CPU normally (still no hook fallback_reason).
    let mut poisoned_profiles = profiles;
    poisoned_profiles[1].state.poisoned = true;
    let scheduler_poisoned = Scheduler::new(
        &poisoned_profiles,
        ThermalSnapshot::UNKNOWN,
        FallbackPolicy::DISABLED,
    )
    .unwrap()
    .with_primary(1)
    .unwrap();
    let mut accept = |_node_index: NodeIndex,
                      _node: &Node,
                      _backend: BackendId|
     -> Result<(), FallbackReason> { Ok(()) };
    let poisoned_plan = scheduler_poisoned
        .plan_with_eligibility(&graph, &mut accept)
        .unwrap();
    assert_eq!(
        poisoned_plan.get(1).unwrap(),
        NodePlacement {
            backend: 0,
            fallback_reason: None
        }
    );
    assert_eq!(poisoned_plan.summary().ops_per_backend, [4, 0, 0, 0]);
}
