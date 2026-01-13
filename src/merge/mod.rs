//! CRDT-based merge engine and conflict resolution

mod crdt;
mod three_way;

pub use crdt::{CrdtMerge, MergeResult};
pub use three_way::ThreeWayMerge;
