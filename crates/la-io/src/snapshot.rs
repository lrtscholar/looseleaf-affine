//! Portable `.leafdoc.json` single-document snapshot export and import.

use chrono::{DateTime, Utc};
use la_model::{DatabaseModel, Doc};
use serde::{Deserialize, Serialize};

use crate::{IoError, IoResult};

/// Canonical format identifier stored inside `.leafdoc.json` snapshots.
pub const LEAFDOC_FORMAT_NAME: &str = "looseleaf-affine-doc";

/// Current schema version of `.leafdoc.json` snapshots.
pub const LEAFDOC_FORMAT_VERSION: u32 = 1;

/// Self-contained JSON document snapshot preserving full [`Doc`] metadata, Page [`la_model::Block`]s,
/// Edgeless [`la_model::EdgelessElement`]s, comments, and embedded [`DatabaseModel`]s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeafDocSnapshot {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub doc: Doc,
    #[serde(default)]
    pub databases: Vec<DatabaseModel>,
}

/// Serialize a [`Doc`] and its embedded [`DatabaseModel`]s to pretty-printed `.leafdoc.json`.
pub fn export_doc_snapshot(doc: &Doc, databases: &[DatabaseModel]) -> IoResult<String> {
    let snapshot = LeafDocSnapshot {
        format: LEAFDOC_FORMAT_NAME.to_string(),
        version: LEAFDOC_FORMAT_VERSION,
        exported_at: Utc::now(),
        doc: doc.clone(),
        databases: databases.to_vec(),
    };
    Ok(serde_json::to_string_pretty(&snapshot)?)
}

/// Parse and validate a `.leafdoc.json` snapshot string back into a [`LeafDocSnapshot`].
pub fn import_doc_snapshot(json: &str) -> IoResult<LeafDocSnapshot> {
    let snapshot: LeafDocSnapshot = serde_json::from_str(json)?;
    if snapshot.format != LEAFDOC_FORMAT_NAME {
        return Err(IoError::InvalidFormat(format!(
            "expected format '{LEAFDOC_FORMAT_NAME}', got '{}'",
            snapshot.format
        )));
    }
    if snapshot.version == 0 || snapshot.version > LEAFDOC_FORMAT_VERSION {
        return Err(IoError::UnsupportedVersion(snapshot.version));
    }
    Ok(snapshot)
}
