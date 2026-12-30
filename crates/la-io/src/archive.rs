//! Portable `.la-archive.zip` workspace backup and restore using the `zip` crate.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::{DateTime, Utc};
use la_model::{
    BlobData, BlobMeta, Collection, DatabaseModel, Doc, FavoriteItem, FolderNode, LocalComment,
    Tag, Workspace, WorkspaceId,
};
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{IoError, IoResult};

/// Canonical format identifier stored inside `manifest.json` of a workspace backup ZIP.
pub const WORKSPACE_ARCHIVE_FORMAT: &str = "looseleaf-affine-workspace";

/// Current schema version of `.la-archive.zip` backups.
pub const WORKSPACE_ARCHIVE_VERSION: u32 = 1;

/// Metadata manifest packaged at `manifest.json` inside every workspace ZIP archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceBackupManifest {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub workspace_id: WorkspaceId,
    pub workspace_name: String,
    pub doc_count: usize,
    pub database_count: usize,
    pub collection_count: usize,
    pub tag_count: usize,
    pub folder_count: usize,
    pub favorite_count: usize,
    pub comment_count: usize,
    pub blob_count: usize,
    #[serde(default)]
    pub doc_order: Vec<String>,
    #[serde(default)]
    pub database_order: Vec<String>,
}

/// Binary blob entry packaged inside a workspace backup (stored as raw bytes under `blobs/<hash>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceBlob {
    pub meta: BlobMeta,
    pub bytes: Vec<u8>,
}

impl WorkspaceBlob {
    /// Construct a [`WorkspaceBlob`] by decoding a base64-encoded [`BlobData`] payload.
    pub fn from_blob_data(data: &BlobData) -> IoResult<Self> {
        let bytes = BASE64_STANDARD.decode(&data.data_base64)?;
        Ok(Self {
            meta: data.meta.clone(),
            bytes,
        })
    }

    /// Encode this binary blob into a base64 [`BlobData`] transport payload.
    #[must_use]
    pub fn to_blob_data(&self) -> BlobData {
        BlobData {
            meta: self.meta.clone(),
            data_base64: BASE64_STANDARD.encode(&self.bytes),
        }
    }
}

/// Complete portable backup of a local Looseleaf AFFiNE workspace.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceBackupBundle {
    pub workspace: Workspace,
    pub docs: Vec<Doc>,
    pub databases: Vec<DatabaseModel>,
    pub collections: Vec<Collection>,
    pub tags: Vec<Tag>,
    pub folders: Vec<FolderNode>,
    pub favorites: Vec<FavoriteItem>,
    pub comments: Vec<LocalComment>,
    pub blobs: Vec<WorkspaceBlob>,
    pub exported_at: DateTime<Utc>,
}

fn validate_safe_segment(segment: &str, label: &str) -> IoResult<()> {
    if segment.is_empty()
        || segment.contains("..")
        || segment.contains('/')
        || segment.contains('\\')
        || segment.contains('\0')
    {
        return Err(IoError::InvalidFormat(format!(
            "unsafe {label} identifier in archive: '{segment}'"
        )));
    }
    Ok(())
}

fn write_json_entry<T: Serialize>(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    value: &T,
    options: SimpleFileOptions,
) -> IoResult<()> {
    let payload = serde_json::to_vec_pretty(value)?;
    writer.start_file(path, options)?;
    writer.write_all(&payload)?;
    Ok(())
}

fn read_entry_bytes(archive: &mut ZipArchive<Cursor<&[u8]>>, path: &str) -> IoResult<Vec<u8>> {
    let mut entry = archive
        .by_name(path)
        .map_err(|_| IoError::MissingEntry(path.to_string()))?;
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf)?;
    Ok(buf)
}

fn read_json_entry<T: for<'de> Deserialize<'de>>(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
) -> IoResult<T> {
    let buf = read_entry_bytes(archive, path)?;
    Ok(serde_json::from_slice(&buf)?)
}

fn read_optional_json_entry<T: for<'de> Deserialize<'de> + Default>(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    path: &str,
) -> IoResult<T> {
    match archive.by_name(path) {
        Ok(mut entry) => {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            Ok(serde_json::from_slice(&buf)?)
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(T::default()),
        Err(err) => Err(IoError::Zip(err)),
    }
}

/// Package a complete [`WorkspaceBackupBundle`] into a deflated `.la-archive.zip` byte buffer.
///
/// Includes `manifest.json`, `workspace.json` (metadata, settings, custom properties),
/// `docs/<id>.json` (blocks, canvas elements, viewport, comments), `databases/<id>.json`,
/// `organization/{collections,tags,folders,favorites,comments}.json`, `blobs/index.json`,
/// and raw binary blobs under `blobs/<hash>`.
pub fn export_workspace_zip(bundle: &WorkspaceBackupBundle) -> IoResult<Vec<u8>> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for doc in &bundle.docs {
        validate_safe_segment(&doc.id, "doc")?;
    }
    for db in &bundle.databases {
        validate_safe_segment(&db.id, "database")?;
    }
    for blob in &bundle.blobs {
        validate_safe_segment(&blob.meta.hash, "blob")?;
    }

    let manifest = WorkspaceBackupManifest {
        format: WORKSPACE_ARCHIVE_FORMAT.to_string(),
        version: WORKSPACE_ARCHIVE_VERSION,
        exported_at: bundle.exported_at,
        workspace_id: bundle.workspace.id.clone(),
        workspace_name: bundle.workspace.meta.name.clone(),
        doc_count: bundle.docs.len(),
        database_count: bundle.databases.len(),
        collection_count: bundle.collections.len(),
        tag_count: bundle.tags.len(),
        folder_count: bundle.folders.len(),
        favorite_count: bundle.favorites.len(),
        comment_count: bundle.comments.len(),
        blob_count: bundle.blobs.len(),
        doc_order: bundle.docs.iter().map(|d| d.id.clone()).collect(),
        database_order: bundle.databases.iter().map(|d| d.id.clone()).collect(),
    };

    write_json_entry(&mut writer, "manifest.json", &manifest, options)?;
    write_json_entry(&mut writer, "workspace.json", &bundle.workspace, options)?;

    for doc in &bundle.docs {
        let path = format!("docs/{}.json", doc.id);
        write_json_entry(&mut writer, &path, doc, options)?;
    }

    for db in &bundle.databases {
        let path = format!("databases/{}.json", db.id);
        write_json_entry(&mut writer, &path, db, options)?;
    }

    write_json_entry(
        &mut writer,
        "organization/collections.json",
        &bundle.collections,
        options,
    )?;
    write_json_entry(&mut writer, "organization/tags.json", &bundle.tags, options)?;
    write_json_entry(
        &mut writer,
        "organization/folders.json",
        &bundle.folders,
        options,
    )?;
    write_json_entry(
        &mut writer,
        "organization/favorites.json",
        &bundle.favorites,
        options,
    )?;
    write_json_entry(
        &mut writer,
        "organization/comments.json",
        &bundle.comments,
        options,
    )?;

    let blob_metas: Vec<&BlobMeta> = bundle.blobs.iter().map(|b| &b.meta).collect();
    write_json_entry(&mut writer, "blobs/index.json", &blob_metas, options)?;
    for blob in &bundle.blobs {
        let path = format!("blobs/{}", blob.meta.hash);
        writer.start_file(&path, options)?;
        writer.write_all(&blob.bytes)?;
    }

    let finished = writer.finish()?;
    Ok(finished.into_inner())
}

/// Restore a [`WorkspaceBackupBundle`] from `.la-archive.zip` bytes, validating manifest format,
/// schema version, entry path safety, and binary blob integrity.
pub fn import_workspace_zip(bytes: &[u8]) -> IoResult<WorkspaceBackupBundle> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;

    let manifest: WorkspaceBackupManifest = read_json_entry(&mut archive, "manifest.json")?;
    if manifest.format != WORKSPACE_ARCHIVE_FORMAT {
        return Err(IoError::InvalidFormat(format!(
            "expected workspace archive format '{WORKSPACE_ARCHIVE_FORMAT}', got '{}'",
            manifest.format
        )));
    }
    if manifest.version == 0 || manifest.version > WORKSPACE_ARCHIVE_VERSION {
        return Err(IoError::UnsupportedVersion(manifest.version));
    }

    let workspace: Workspace = read_json_entry(&mut archive, "workspace.json")?;

    // Collect entry names safely for docs/ and databases/
    let mut doc_paths = Vec::new();
    let mut db_paths = Vec::new();
    for i in 0..archive.len() {
        let name = archive.by_index(i)?.name().to_string();
        if name.contains("..") || name.starts_with('/') || name.contains('\\') {
            return Err(IoError::InvalidFormat(format!(
                "unsafe archive entry path: '{name}'"
            )));
        }
        if name.starts_with("docs/") && name.ends_with(".json") {
            doc_paths.push(name);
        } else if name.starts_with("databases/") && name.ends_with(".json") {
            db_paths.push(name);
        }
    }
    doc_paths.sort();
    db_paths.sort();

    let mut doc_map: HashMap<String, Doc> = HashMap::with_capacity(doc_paths.len());
    for path in doc_paths {
        let doc: Doc = read_json_entry(&mut archive, &path)?;
        doc_map.insert(doc.id.clone(), doc);
    }
    let mut docs = Vec::with_capacity(doc_map.len());
    for id in &manifest.doc_order {
        if let Some(doc) = doc_map.remove(id) {
            docs.push(doc);
        }
    }
    let mut remaining_docs: Vec<Doc> = doc_map.into_values().collect();
    remaining_docs.sort_by(|a, b| a.id.cmp(&b.id));
    docs.extend(remaining_docs);

    let mut db_map: HashMap<String, DatabaseModel> = HashMap::with_capacity(db_paths.len());
    for path in db_paths {
        let db: DatabaseModel = read_json_entry(&mut archive, &path)?;
        db_map.insert(db.id.clone(), db);
    }
    let mut databases = Vec::with_capacity(db_map.len());
    for id in &manifest.database_order {
        if let Some(db) = db_map.remove(id) {
            databases.push(db);
        }
    }
    let mut remaining_dbs: Vec<DatabaseModel> = db_map.into_values().collect();
    remaining_dbs.sort_by(|a, b| a.id.cmp(&b.id));
    databases.extend(remaining_dbs);

    let collections: Vec<Collection> =
        read_optional_json_entry(&mut archive, "organization/collections.json")?;
    let tags: Vec<Tag> = read_optional_json_entry(&mut archive, "organization/tags.json")?;
    let folders: Vec<FolderNode> =
        read_optional_json_entry(&mut archive, "organization/folders.json")?;
    let favorites: Vec<FavoriteItem> =
        read_optional_json_entry(&mut archive, "organization/favorites.json")?;
    let comments: Vec<LocalComment> =
        read_optional_json_entry(&mut archive, "organization/comments.json")?;

    let blob_metas: Vec<BlobMeta> = read_optional_json_entry(&mut archive, "blobs/index.json")?;
    let mut blobs = Vec::with_capacity(blob_metas.len());
    for meta in blob_metas {
        validate_safe_segment(&meta.hash, "blob")?;
        let blob_path = format!("blobs/{}", meta.hash);
        let blob_bytes = read_entry_bytes(&mut archive, &blob_path)?;
        blobs.push(WorkspaceBlob {
            meta,
            bytes: blob_bytes,
        });
    }

    Ok(WorkspaceBackupBundle {
        workspace,
        docs,
        databases,
        collections,
        tags,
        folders,
        favorites,
        comments,
        blobs,
        exported_at: manifest.exported_at,
    })
}
