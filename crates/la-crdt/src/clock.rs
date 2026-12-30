//! Deterministic Lamport logical clock, totally ordered [`OpId`], and fractional position keys.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CrdtError;

/// Unique, totally ordered causal operation identifier.
///
/// Ordering compares `clock` first (Lamport causal order), then `actor` (deterministic
/// tie-breaker for concurrent operations), then `seq` (strictly monotonic per-actor counter).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpId {
    pub clock: u64,
    pub actor: String,
    pub seq: u64,
}

impl OpId {
    /// Construct a new causal operation identifier.
    #[must_use]
    pub fn new(clock: u64, actor: impl Into<String>, seq: u64) -> Self {
        Self {
            clock,
            actor: actor.into(),
            seq,
        }
    }
}

impl fmt::Display for OpId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.clock, self.actor, self.seq)
    }
}

/// Deterministic Lamport logical clock tracking global causal time and per-actor sequence counters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LamportClock {
    time: u64,
    #[serde(default)]
    per_actor_seq: BTreeMap<String, u64>,
}

impl LamportClock {
    /// Create a fresh Lamport clock starting at time `0`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a Lamport clock initialized to an explicit logical time.
    #[must_use]
    pub fn with_time(time: u64) -> Self {
        Self {
            time,
            per_actor_seq: BTreeMap::new(),
        }
    }

    /// Current logical Lamport time.
    #[must_use]
    pub const fn time(&self) -> u64 {
        self.time
    }

    /// Last sequence number observed or generated for `actor` (`0` if unseen).
    #[must_use]
    pub fn actor_seq(&self, actor: &str) -> u64 {
        self.per_actor_seq.get(actor).copied().unwrap_or(0)
    }

    /// Advance the clock by one logical tick for `actor` and mint the next unique [`OpId`].
    pub fn tick(&mut self, actor: impl Into<String>) -> OpId {
        self.time = self.time.saturating_add(1);
        let actor_id = actor.into();
        let seq = self.per_actor_seq.entry(actor_id.clone()).or_insert(0);
        *seq = seq.saturating_add(1);
        OpId {
            clock: self.time,
            actor: actor_id,
            seq: *seq,
        }
    }

    /// Observe a remote [`OpId`], advancing logical time and per-actor sequence watermarks.
    pub fn observe(&mut self, remote_id: &OpId) {
        self.time = self.time.max(remote_id.clock);
        let entry = self
            .per_actor_seq
            .entry(remote_id.actor.clone())
            .or_insert(0);
        if remote_id.seq > *entry {
            *entry = remote_id.seq;
        }
    }

    /// Advance only the scalar Lamport timestamp to at least `remote_clock`.
    pub fn observe_clock(&mut self, remote_clock: u64) {
        self.time = self.time.max(remote_clock);
    }

    /// Semilattice join of two Lamport clocks (commutative, associative, idempotent).
    pub fn merge(&mut self, other: &Self) {
        self.time = self.time.max(other.time);
        for (actor, &seq) in &other.per_actor_seq {
            let entry = self.per_actor_seq.entry(actor.clone()).or_insert(0);
            if seq > *entry {
                *entry = seq;
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Lexicographic Fractional Positional Keys (Base-62, ASCII-ordered)
// -----------------------------------------------------------------------------

/// ASCII-ordered base-62 alphabet: `'0'..'9' < 'A'..'Z' < 'a'..'z'`.
const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE: usize = 62;

fn digit_index(byte: u8) -> Option<usize> {
    match byte {
        b'0'..=b'9' => Some(usize::from(byte - b'0')),
        b'A'..=b'Z' => Some(usize::from(byte - b'A') + 10),
        b'a'..=b'z' => Some(usize::from(byte - b'a') + 36),
        _ => None,
    }
}

/// Returns `true` when `key` is a valid non-empty base-62 fractional key (never ending in `'0'`).
#[must_use]
pub fn is_valid_position_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    !bytes.is_empty()
        && bytes.last() != Some(&b'0')
        && bytes.iter().all(|&b| digit_index(b).is_some())
}

/// Default midpoint position key for inserting into an empty sibling list.
#[must_use]
pub fn initial_key() -> String {
    "V".to_string()
}

/// Compute a valid fractional position key strictly greater than `left` and strictly less than `right`.
///
/// Pass `None` for an unbounded side. Every generated key satisfies [`is_valid_position_key`],
/// guaranteeing dense subdivision with zero collisions along causal chains.
pub fn key_between(left: Option<&str>, right: Option<&str>) -> Result<String, CrdtError> {
    if let Some(l) = left
        && !is_valid_position_key(l)
    {
        return Err(CrdtError::InvalidPositionKey(l.to_string()));
    }
    if let Some(r) = right
        && !is_valid_position_key(r)
    {
        return Err(CrdtError::InvalidPositionKey(r.to_string()));
    }
    if let (Some(l), Some(r)) = (left, right)
        && l >= r
    {
        return Err(CrdtError::InvalidPositionOrder {
            left: l.to_string(),
            right: r.to_string(),
        });
    }

    let left_bytes = left.map_or(&[][..], str::as_bytes);
    let right_bytes = right.map_or(&[][..], str::as_bytes);
    let mut out = Vec::new();
    let mut right_unbounded = right.is_none();
    let mut i = 0;

    loop {
        let l = left_bytes
            .get(i)
            .and_then(|&b| digit_index(b))
            .unwrap_or(0);
        let r = if right_unbounded {
            BASE
        } else {
            right_bytes
                .get(i)
                .and_then(|&b| digit_index(b))
                .unwrap_or(0)
        };

        if l == r {
            out.push(DIGITS[l]);
            i += 1;
            continue;
        }

        if r - l > 1 {
            let mid = (l + r) / 2;
            out.push(DIGITS[mid]);
            break;
        }

        out.push(DIGITS[l]);
        right_unbounded = true;
        i += 1;
    }

    // All bytes pushed come from ASCII DIGITS.
    Ok(String::from_utf8(out).unwrap_or_else(|_| initial_key()))
}

/// Generate a position key strictly after `left`.
pub fn key_after(left: &str) -> Result<String, CrdtError> {
    key_between(Some(left), None)
}

/// Generate a position key strictly before `right`.
pub fn key_before(right: &str) -> Result<String, CrdtError> {
    key_between(None, Some(right))
}

/// Generate `count` balanced, strictly ascending position keys inside `(left, right)`.
pub fn keys_between(
    left: Option<&str>,
    right: Option<&str>,
    count: usize,
) -> Result<Vec<String>, CrdtError> {
    if count == 0 {
        return Ok(Vec::new());
    }
    if count == 1 {
        return Ok(vec![key_between(left, right)?]);
    }
    let mid_index = count / 2;
    let mid = key_between(left, right)?;
    let mut result = keys_between(left, Some(&mid), mid_index)?;
    result.push(mid.clone());
    let right_keys = keys_between(Some(&mid), right, count - mid_index - 1)?;
    result.extend(right_keys);
    Ok(result)
}
