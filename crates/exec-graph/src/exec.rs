//! Fixed-size execution state and the kernel-free null node executor.

use core::fmt;

use backend_api::FallbackReason;

use crate::graph::{Graph, MAX_NODES};
use crate::node::{Node, NodeIndex};

pub(crate) const NODE_PENDING: u8 = 0;
pub(crate) const NODE_READY: u8 = 1;
pub(crate) const NODE_RUNNING: u8 = 2;
pub(crate) const NODE_DONE: u8 = 3;

/// Fixed-size execution errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecError {
    /// The graph exceeds the fixed execution-state capacity.
    TooManyNodes { count: usize, max: usize },
    /// The ready stack would exceed [`MAX_NODES`] (internal invariant).
    ReadyOverflow,
    /// The executor reported a failed node.
    NodeFailed { node: NodeIndex },
    /// The node's operation is not implemented by this executor.
    UnsupportedNode,
    /// A CPU node binding is missing or does not match the node's shape.
    InvalidBinding,
    /// The schedule was cancelled before the next node (cooperative hook).
    Cancelled,
    /// A node could not run on its placed backend and fallback was disabled.
    FallbackDisabled {
        node: NodeIndex,
        reason: FallbackReason,
    },
    /// A node could not run on its placed backend and no fallback succeeded.
    BackendFailed {
        node: NodeIndex,
        reason: FallbackReason,
    },
    /// Not every node executed (should not happen for a validated DAG).
    Incomplete { executed: u32, expected: u32 },
}

/// Per-run schedule report (fixed size, no allocation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecutionReport {
    /// Number of nodes executed in this run.
    pub nodes_executed: u32,
}

/// Fixed-capacity execution state owned by the caller and reused across runs.
/// No heap allocation occurs in [`ExecutionState::new`], [`ExecutionState::reset`]
/// or [`execute`].
pub struct ExecutionState {
    pub(crate) remaining: [u16; MAX_NODES],
    pub(crate) state: [u8; MAX_NODES],
    pub(crate) ready: [NodeIndex; MAX_NODES],
    pub(crate) ready_len: usize,
    pub(crate) used_nodes: usize,
}

impl fmt::Debug for ExecutionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExecutionState")
            .field("used_nodes", &self.used_nodes)
            .field("ready_len", &self.ready_len)
            .finish()
    }
}

impl Default for ExecutionState {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionState {
    /// Exact heap bytes of `Box<ExecutionState>` (fixed-size arrays).
    pub const HEAP_BYTES: u64 = core::mem::size_of::<Self>() as u64;

    /// Zero-initialised fixed-size state.
    pub const fn new() -> Self {
        Self {
            remaining: [0; MAX_NODES],
            state: [NODE_PENDING; MAX_NODES],
            ready: [0; MAX_NODES],
            ready_len: 0,
            used_nodes: 0,
        }
    }

    /// Resets readiness counters for `graph`, pushing all zero-dependency
    /// nodes so they are popped in ascending node-index order.
    pub fn reset(&mut self, graph: &Graph) -> Result<(), ExecError> {
        let n = graph.node_count();
        if n > MAX_NODES {
            return Err(ExecError::TooManyNodes {
                count: n,
                max: MAX_NODES,
            });
        }
        self.used_nodes = n;
        self.ready_len = 0;
        for i in 0..n {
            let deps = graph.dependencies(i as NodeIndex).len();
            debug_assert!(deps <= u16::MAX as usize);
            self.remaining[i] = deps as u16;
            self.state[i] = if deps == 0 { NODE_READY } else { NODE_PENDING };
        }
        for i in (0..n).rev() {
            if self.state[i] == NODE_READY {
                self.push_ready(i as NodeIndex)?;
            }
        }
        Ok(())
    }

    /// Number of nodes in the last reset graph.
    pub fn node_count(&self) -> usize {
        self.used_nodes
    }

    pub(crate) fn push_ready(&mut self, node: NodeIndex) -> Result<(), ExecError> {
        if self.ready_len >= MAX_NODES {
            return Err(ExecError::ReadyOverflow);
        }
        self.ready[self.ready_len] = node;
        self.ready_len += 1;
        Ok(())
    }

    pub(crate) fn pop_ready(&mut self) -> Option<NodeIndex> {
        if self.ready_len == 0 {
            return None;
        }
        self.ready_len -= 1;
        Some(self.ready[self.ready_len])
    }
}

/// Execution hook for graph nodes. The step 2a implementation is
/// [`NullExecutor`], which performs no kernel work.
pub trait NodeExecutor {
    /// Execute one ready node. Returning an error stops scheduling.
    fn execute(
        &mut self,
        graph: &Graph,
        node_index: NodeIndex,
        node: &Node,
    ) -> Result<(), ExecError>;
}

/// Kernel-free node executor used by the IR skeleton and overhead benchmarks.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullExecutor {
    executed: u64,
}

impl NullExecutor {
    /// Creates a null executor with a zero execution counter.
    pub const fn new() -> Self {
        Self { executed: 0 }
    }

    /// Number of nodes this executor has been asked to execute.
    pub const fn executed(&self) -> u64 {
        self.executed
    }
}

impl NodeExecutor for NullExecutor {
    #[inline]
    fn execute(
        &mut self,
        _graph: &Graph,
        _node_index: NodeIndex,
        _node: &Node,
    ) -> Result<(), ExecError> {
        self.executed = self.executed.saturating_add(1);
        Ok(())
    }
}

/// Runs `graph` once using the fixed-size `state`, invoking `executor` for
/// every node after all its dependencies have completed. The state is reset
/// at the start of each call, so repeated executions reuse it without
/// allocation; no heap allocation occurs anywhere in this function.
pub fn execute<E: NodeExecutor>(
    graph: &Graph,
    state: &mut ExecutionState,
    executor: &mut E,
) -> Result<ExecutionReport, ExecError> {
    state.reset(graph)?;
    let expected = graph.node_count();
    let mut executed = 0u32;
    while let Some(node_index) = state.pop_ready() {
        let slot = node_index as usize;
        if state.state[slot] != NODE_READY {
            continue;
        }
        state.state[slot] = NODE_RUNNING;
        let node = &graph.nodes()[slot];
        executor.execute(graph, node_index, node)?;
        state.state[slot] = NODE_DONE;
        executed = executed.saturating_add(1);

        for &dependent in graph.dependents(node_index) {
            let dep_slot = dependent as usize;
            if state.remaining[dep_slot] == 0 {
                return Err(ExecError::Incomplete {
                    executed,
                    expected: expected as u32,
                });
            }
            state.remaining[dep_slot] -= 1;
            if state.remaining[dep_slot] == 0 {
                state.state[dep_slot] = NODE_READY;
                state.push_ready(dependent)?;
            }
        }
    }
    if executed as usize != expected {
        return Err(ExecError::Incomplete {
            executed,
            expected: expected as u32,
        });
    }
    Ok(ExecutionReport {
        nodes_executed: executed,
    })
}
