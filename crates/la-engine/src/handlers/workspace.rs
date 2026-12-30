//! RPC handlers for system health, workspaces, settings, and custom property schemas.

use chrono::Utc;
use la_model::{
    CustomPropertyDef, HealthInfo, RpcData, Workspace, WorkspaceId, WorkspaceMeta,
    WorkspaceSettings, new_id,
};

use crate::error::{EngineError, EngineResult};
use crate::state::EngineInner;

pub(crate) fn health_info() -> HealthInfo {
    HealthInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        engine: crate::CRATE_NAME.to_owned(),
        local_only: true,
    }
}

pub(crate) fn ping() -> EngineResult<RpcData> {
    Ok(RpcData::Health(health_info()))
}

pub(crate) fn list_workspaces(inner: &EngineInner) -> EngineResult<RpcData> {
    let workspaces = inner.storage.list_workspaces()?;
    Ok(RpcData::Workspaces(workspaces))
}

pub(crate) fn create_workspace(
    inner: &mut EngineInner,
    name: String,
    icon: Option<String>,
    description: Option<String>,
) -> EngineResult<RpcData> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(EngineError::ValidationFailed(
            "workspace name must not be empty".to_owned(),
        ));
    }

    let now = Utc::now();
    let workspace = Workspace {
        id: new_id(),
        meta: WorkspaceMeta {
            name: trimmed.to_owned(),
            icon,
            description: description.unwrap_or_default(),
            avatar_blob_hash: None,
        },
        settings: WorkspaceSettings::default(),
        custom_properties: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    inner.storage.upsert_workspace(&workspace)?;
    Ok(RpcData::Workspace(Box::new(workspace)))
}

pub(crate) fn get_workspace(
    inner: &EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let ws = inner.require_workspace(workspace_id)?;
    Ok(RpcData::Workspace(Box::new(ws)))
}

pub(crate) fn update_workspace_meta(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    meta: WorkspaceMeta,
) -> EngineResult<RpcData> {
    if meta.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "workspace name must not be empty".to_owned(),
        ));
    }
    let mut ws = inner.require_workspace(workspace_id)?;
    ws.meta = meta;
    ws.updated_at = Utc::now();
    inner.storage.upsert_workspace(&ws)?;
    Ok(RpcData::Workspace(Box::new(ws)))
}

pub(crate) fn update_workspace_settings(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    settings: WorkspaceSettings,
) -> EngineResult<RpcData> {
    if settings.calendar_first_day_of_week > 6 {
        return Err(EngineError::ValidationFailed(format!(
            "calendarFirstDayOfWeek must be in 0..=6, got {}",
            settings.calendar_first_day_of_week
        )));
    }
    let mut ws = inner.require_workspace(workspace_id)?;
    ws.settings = settings;
    ws.updated_at = Utc::now();
    inner.storage.upsert_workspace(&ws)?;
    Ok(RpcData::Workspace(Box::new(ws)))
}

pub(crate) fn delete_workspace(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
) -> EngineResult<RpcData> {
    let _ws = inner.require_workspace(workspace_id)?;
    let docs = inner.storage.list_docs(workspace_id, true)?;
    for doc in &docs {
        inner.purge_doc_ephemeral(&doc.id)?;
    }
    let deleted = inner.storage.delete_workspace(workspace_id)?;
    if !deleted {
        return Err(EngineError::NotFound(format!(
            "workspace '{workspace_id}' not found"
        )));
    }
    Ok(RpcData::Ack)
}

pub(crate) fn upsert_custom_property_def(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    mut def: CustomPropertyDef,
) -> EngineResult<RpcData> {
    if def.name.trim().is_empty() {
        return Err(EngineError::ValidationFailed(
            "custom property name must not be empty".to_owned(),
        ));
    }
    if def.id.trim().is_empty() {
        def.id = new_id();
    }

    let mut ws = inner.require_workspace(workspace_id)?;
    if let Some(existing) = ws.custom_properties.iter_mut().find(|p| p.id == def.id) {
        *existing = def;
    } else {
        ws.custom_properties.push(def);
    }
    ws.custom_properties
        .sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    ws.updated_at = Utc::now();
    inner.storage.upsert_workspace(&ws)?;
    Ok(RpcData::Workspace(Box::new(ws)))
}

pub(crate) fn delete_custom_property_def(
    inner: &mut EngineInner,
    workspace_id: &WorkspaceId,
    property_id: &str,
) -> EngineResult<RpcData> {
    let mut ws = inner.require_workspace(workspace_id)?;
    let prev_len = ws.custom_properties.len();
    ws.custom_properties.retain(|p| p.id != property_id);
    if ws.custom_properties.len() == prev_len {
        return Err(EngineError::NotFound(format!(
            "custom property '{property_id}' not found in workspace '{workspace_id}'"
        )));
    }
    ws.updated_at = Utc::now();
    inner.storage.upsert_workspace(&ws)?;
    Ok(RpcData::Workspace(Box::new(ws)))
}
