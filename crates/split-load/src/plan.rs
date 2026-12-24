//! Where every buffer goes, decided before the weights are read: the largest
//! first, each into the smallest free extent that holds it.

use core::fmt;

/// A free range of memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extent {
    pub base: u64,
    pub size: u64,
}

/// What a buffer holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// The GGUF header, which the model's names and tables borrow.
    #[default]
    Header,
    /// The rows of a tensor the CPU computes, in file form.
    Cpu,
    /// The GPU's scale and data buffers of a matrix.
    Gpu,
    /// KV cache, state, scratch and whatever else the caller plans.
    Other,
}

/// One buffer to place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Piece<'a> {
    /// The tensor's name, or the caller's own.
    pub name: &'a str,
    pub kind: Kind,
    pub bytes: u64,
    /// A power of two.
    pub align: u64,
    /// Where [`place`] put it.
    pub at: u64,
}

/// A piece that no free extent holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub bytes: u64,
    /// The largest free extent left, and the free bytes in all.
    pub largest: u64,
    pub free: u64,
    /// Bytes of this piece and all smaller ones, not yet placed.
    pub unplaced: u64,
}

impl fmt::Display for Refusal<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} buffer of {} does not fit: {} bytes, the largest free extent is {} and {} are \
             free in all; {} bytes are still unplaced",
            self.kind, self.name, self.bytes, self.largest, self.free, self.unplaced
        )
    }
}

/// Place every piece in `free`, which is consumed: what is left in it
/// afterwards is free. The pieces are left sorted, largest first.
pub fn place<'a>(pieces: &mut [Piece<'a>], free: &mut [Extent]) -> Result<(), Refusal<'a>> {
    // Ties by name, so that the same input gives the same plan.
    pieces.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(b.name)));
    for i in 0..pieces.len() {
        let p = pieces[i];
        let start = |e: &Extent| e.base.checked_next_multiple_of(p.align.max(1));
        let fits = |e: &Extent| {
            start(e)
                .and_then(|at| (at - e.base).checked_add(p.bytes))
                .is_some_and(|need| need <= e.size)
        };
        let best = (0..free.len())
            .filter(|&k| fits(&free[k]))
            .min_by_key(|&k| free[k].size);
        let Some(k) = best else {
            return Err(Refusal {
                name: p.name,
                kind: p.kind,
                bytes: p.bytes,
                largest: free.iter().map(|e| e.size).max().unwrap_or(0),
                free: free.iter().map(|e| e.size).sum(),
                unplaced: pieces[i..].iter().map(|p| p.bytes).sum(),
            });
        };
        // `fits` showed both exist.
        let at = start(&free[k]).unwrap_or(free[k].base);
        let used = at - free[k].base + p.bytes;
        pieces[i].at = at;
        free[k] = Extent {
            base: at + p.bytes,
            size: free[k].size - used,
        };
    }
    Ok(())
}
