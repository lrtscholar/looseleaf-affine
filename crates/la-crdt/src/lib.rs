//! Clean-room local CRDT operation log, deterministic Lamport clock, fractional positioning,
//! state materialization, compaction, and transactional per-document undo/redo stacks.

pub mod clock;
pub mod error;
pub mod log;
pub mod op;
pub mod undo;

pub use la_model;

pub use clock::{
    LamportClock, OpId, initial_key, is_valid_position_key, key_after, key_before, key_between,
    keys_between,
};
pub use error::CrdtError;
pub use log::{CompactionStats, DocOpLog, MaterializedState};
pub use op::{CrdtOp, DbViewMetaPatch, OpPayload};
pub use undo::{
    DEFAULT_COALESCE_WINDOW_MS, DEFAULT_MAX_HISTORY, UndoEntry, UndoManager, UndoRegistry, UndoStep,
};

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-crdt";
