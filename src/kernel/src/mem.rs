//! Microkernel Memory Management & Zero-Alloc Allocators
//!
//! Enforces zero dynamic heap allocation across the microkernel while
//! providing bounded cell-slabs and transient scratch arenas.

pub mod arena;
pub mod guard;
pub mod swap;

pub use arena::ScratchArena;
pub use guard::{is_guard_zone_intact, stack_headroom_bytes, stack_paint, stack_watermark};
pub use swap::{
    ParkedFrame, SWAP_PAGE_BYTES, SWAP_PAGE_PAYLOAD, SWAP_RING_PAGES, SwapRing, SwapSlotMeta,
};
