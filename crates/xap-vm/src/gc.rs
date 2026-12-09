//! Mark-and-sweep garbage-collected heap for general-purpose variable-size blocks.

use std::collections::{HashMap, HashSet};

/// High-bit tag identifying a heap block handle (`"XAP\0"` in top 32 bits).
pub const HEAP_TAG: u64 = 0x5841_5000_0000_0000;
const TAG_MASK: u64 = 0xFFFF_FFFF_0000_0000;
const ID_MASK: u64 = 0x0000_0000_FFFF_FFFF;

/// Encode a 32-bit block identifier into a tagged `i64` VM handle.
pub fn encode_handle(id: u32) -> i64 {
    (HEAP_TAG | u64::from(id)) as i64
}

/// Decode a tagged `i64` VM handle into its 32-bit block identifier, if valid.
pub fn decode_handle(val: i64) -> Option<u32> {
    let raw = val as u64;
    if (raw & TAG_MASK) == HEAP_TAG {
        Some((raw & ID_MASK) as u32)
    } else {
        None
    }
}

/// Configuration for automatic garbage collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GcConfig {
    /// Trigger automatic collection when allocations since the last collection
    /// reach this count (`0` disables automatic collection).
    pub auto_collect_threshold: usize,
}

impl Default for GcConfig {
    fn default() -> Self {
        Self {
            auto_collect_threshold: 256,
        }
    }
}

/// Runtime statistics reported by [`Heap::stats`] and [`crate::Vm::gc_stats`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GcStats {
    pub live_blocks: usize,
    pub live_bytes: usize,
    pub collections: usize,
    pub total_allocated: usize,
    pub total_freed: usize,
}

/// A garbage-collected heap of variable-sized byte blocks.
#[derive(Debug)]
pub struct Heap {
    blocks: HashMap<u32, Vec<u8>>,
    next_id: u32,
    config: GcConfig,
    allocs_since_gc: usize,
    collections: usize,
    total_allocated: usize,
    total_freed: usize,
}

impl Heap {
    /// Create a new [`Heap`] with the given [`GcConfig`].
    pub fn new(config: GcConfig) -> Self {
        Self {
            blocks: HashMap::new(),
            next_id: 1,
            config,
            allocs_since_gc: 0,
            collections: 0,
            total_allocated: 0,
            total_freed: 0,
        }
    }

    /// Allocate a zero-initialized block of `size` bytes and return its tagged handle.
    pub fn alloc(&mut self, size: usize) -> i64 {
        self.alloc_from_bytes(vec![0u8; size])
    }

    /// Allocate a GC block initialized with `bytes` without extra copying.
    pub fn alloc_from_bytes(&mut self, bytes: Vec<u8>) -> i64 {
        let mut id = self.next_id;
        while id == 0 || self.blocks.contains_key(&id) {
            id = id.wrapping_add(1);
        }
        self.next_id = id.wrapping_add(1);
        self.blocks.insert(id, bytes);
        self.allocs_since_gc += 1;
        self.total_allocated += 1;
        encode_handle(id)
    }

    /// Explicitly free a block by handle. Returns `false` if the handle is invalid or already freed.
    pub fn free(&mut self, handle: i64) -> bool {
        let Some(id) = decode_handle(handle) else {
            return false;
        };
        if self.blocks.remove(&id).is_some() {
            self.total_freed += 1;
            true
        } else {
            false
        }
    }

    /// Borrow a block's bytes immutably.
    pub fn get(&self, handle: i64) -> Option<&[u8]> {
        let id = decode_handle(handle)?;
        self.blocks.get(&id).map(Vec::as_slice)
    }

    /// Borrow a block's bytes mutably.
    pub fn get_mut(&mut self, handle: i64) -> Option<&mut [u8]> {
        let id = decode_handle(handle)?;
        self.blocks.get_mut(&id).map(Vec::as_mut_slice)
    }

    /// Return the byte length of a live block.
    pub fn len(&self, handle: i64) -> Option<usize> {
        let id = decode_handle(handle)?;
        self.blocks.get(&id).map(Vec::len)
    }

    /// Returns `true` when the allocation counter has reached `auto_collect_threshold`.
    pub fn should_collect(&self) -> bool {
        self.config.auto_collect_threshold > 0
            && self.allocs_since_gc >= self.config.auto_collect_threshold
    }

    /// Run a mark-and-sweep cycle reachable from `roots`, returning the number of freed blocks.
    ///
    /// Any 8-byte aligned `i64` word inside a marked block that decodes to a live
    /// heap handle is traced transitively.
    pub fn collect(&mut self, roots: &[i64]) -> usize {
        let mut marked: HashSet<u32> = HashSet::new();
        let mut worklist: Vec<u32> = Vec::new();

        for &r in roots {
            if let Some(id) = decode_handle(r) {
                if self.blocks.contains_key(&id) && marked.insert(id) {
                    worklist.push(id);
                }
            }
        }

        while let Some(id) = worklist.pop() {
            if let Some(bytes) = self.blocks.get(&id) {
                for chunk in bytes.chunks_exact(8) {
                    let word = i64::from_le_bytes(chunk.try_into().unwrap());
                    if let Some(child_id) = decode_handle(word) {
                        if self.blocks.contains_key(&child_id) && marked.insert(child_id) {
                            worklist.push(child_id);
                        }
                    }
                }
            }
        }

        let before = self.blocks.len();
        self.blocks.retain(|id, _| marked.contains(id));
        let freed = before - self.blocks.len();

        self.allocs_since_gc = 0;
        self.collections += 1;
        self.total_freed += freed;
        freed
    }

    /// Snapshot current heap statistics.
    pub fn stats(&self) -> GcStats {
        let live_bytes = self.blocks.values().map(Vec::len).sum();
        GcStats {
            live_blocks: self.blocks.len(),
            live_bytes,
            collections: self.collections,
            total_allocated: self.total_allocated,
            total_freed: self.total_freed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_read_write_free_and_trace_nested_blocks() {
        let mut heap = Heap::new(GcConfig::default());
        let parent = heap.alloc(16);
        let child = heap.alloc(8);
        let garbage = heap.alloc(32);

        // Store child handle inside parent at byte offset 8 (aligned)
        heap.get_mut(parent).unwrap()[8..16].copy_from_slice(&child.to_le_bytes());

        assert_eq!(heap.len(parent), Some(16));
        assert_eq!(heap.stats().live_blocks, 3);

        // Only parent is in roots -> child survives transitively, garbage is swept
        let freed = heap.collect(&[parent]);
        assert_eq!(freed, 1);
        assert!(heap.get(parent).is_some());
        assert!(heap.get(child).is_some());
        assert!(heap.get(garbage).is_none());

        assert!(heap.free(parent));
        assert!(!heap.free(parent));
        let freed2 = heap.collect(&[]);
        assert_eq!(freed2, 1);
        assert_eq!(heap.stats().live_blocks, 0);
    }
}
