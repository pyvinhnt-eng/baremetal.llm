use exec_graph::{
    Alignment, DType, Graph, Layout, MemCategory, MemoryLimits, Node, NodeFlags, Residency, Shape,
    TensorId, TensorRole, TensorSpec,
};

/// Builds a chain graph of `node_count` null nodes (574 matches the Llama
/// decode-graph size used in the design overhead budget).
pub fn build_llama_sized_chain(node_count: usize) -> Graph {
    assert!(node_count >= 1);
    let tensor_count = node_count + 1;
    let mut tensors = Vec::with_capacity(tensor_count);
    for idx in 0..tensor_count {
        let role = if idx == 0 {
            TensorRole::State
        } else if idx == node_count {
            TensorRole::Output
        } else {
            TensorRole::Scratch
        };
        tensors.push(TensorSpec {
            id: TensorId(idx as u32),
            dtype: DType::F32,
            layout: Layout::RowMajor,
            shape: Shape::vector(16),
            role,
            residency: Residency::HostOwned,
            bytes: 64,
            align: Alignment::F32,
            mem_category: if idx == 0 {
                None
            } else {
                Some(MemCategory::Scratch)
            },
            liveness: None,
        });
    }
    let mut nodes = Vec::with_capacity(node_count);
    for i in 0..node_count {
        let layer = ((i / 19) as u16).min(29);
        nodes.push(
            Node::null_with_flags(
                &[TensorId(i as u32)],
                &[TensorId(i as u32 + 1)],
                layer,
                NodeFlags::NONE,
            )
            .unwrap(),
        );
    }
    Graph::build(&tensors, &nodes, MemoryLimits::UNBOUNDED).unwrap()
}
