//! Exhaustive RPC dispatcher routing all 93 [`la_model::RpcRequest`] operations.

pub(crate) mod ai;
pub(crate) mod blocks;
pub(crate) mod canvas;
pub(crate) mod database;
pub(crate) mod docs;
pub(crate) mod history;
pub(crate) mod io;
pub(crate) mod organize;
pub(crate) mod workspace;

use la_model::{RpcData, RpcRequest};

use crate::error::EngineResult;
use crate::state::EngineInner;

/// Exhaustively dispatch every [`RpcRequest`] variant to its domain handler.
pub(crate) fn dispatch_inner(inner: &mut EngineInner, req: RpcRequest) -> EngineResult<RpcData> {
    match req {
        // System (1)
        RpcRequest::Ping => workspace::ping(),

        // Workspaces & Settings (8)
        RpcRequest::ListWorkspaces => workspace::list_workspaces(inner),
        RpcRequest::CreateWorkspace {
            name,
            icon,
            description,
        } => workspace::create_workspace(inner, name, icon, description),
        RpcRequest::GetWorkspace { workspace_id } => workspace::get_workspace(inner, &workspace_id),
        RpcRequest::UpdateWorkspaceMeta { workspace_id, meta } => {
            workspace::update_workspace_meta(inner, &workspace_id, *meta)
        }
        RpcRequest::UpdateWorkspaceSettings {
            workspace_id,
            settings,
        } => workspace::update_workspace_settings(inner, &workspace_id, *settings),
        RpcRequest::DeleteWorkspace { workspace_id } => {
            workspace::delete_workspace(inner, &workspace_id)
        }
        RpcRequest::UpsertCustomPropertyDef { workspace_id, def } => {
            workspace::upsert_custom_property_def(inner, &workspace_id, def)
        }
        RpcRequest::DeleteCustomPropertyDef {
            workspace_id,
            property_id,
        } => workspace::delete_custom_property_def(inner, &workspace_id, &property_id),

        // Docs, Journals & Templates (12)
        RpcRequest::ListDocs {
            workspace_id,
            include_trashed,
            folder_id,
            tag_id,
            templates_only,
            journals_only,
        } => docs::list_docs(
            inner,
            &workspace_id,
            include_trashed,
            folder_id,
            tag_id,
            templates_only,
            journals_only,
        ),
        RpcRequest::CreateDoc {
            workspace_id,
            title,
            mode,
            folder_id,
            template_id,
            tags,
            is_template,
        } => docs::create_doc(
            inner,
            &workspace_id,
            title,
            mode,
            folder_id,
            template_id,
            tags,
            is_template,
        ),
        RpcRequest::GetDoc {
            workspace_id,
            doc_id,
        } => docs::get_doc(inner, &workspace_id, &doc_id),
        RpcRequest::UpdateDocMeta {
            workspace_id,
            doc_id,
            meta,
        } => docs::update_doc_meta(inner, &workspace_id, &doc_id, *meta),
        RpcRequest::DuplicateDoc {
            workspace_id,
            doc_id,
        } => docs::duplicate_doc(inner, &workspace_id, &doc_id),
        RpcRequest::TrashDoc {
            workspace_id,
            doc_id,
        } => docs::trash_doc(inner, &workspace_id, &doc_id),
        RpcRequest::RestoreDoc {
            workspace_id,
            doc_id,
        } => docs::restore_doc(inner, &workspace_id, &doc_id),
        RpcRequest::DeleteDocPermanently {
            workspace_id,
            doc_id,
        } => docs::delete_doc_permanently(inner, &workspace_id, &doc_id),
        RpcRequest::EmptyTrash { workspace_id } => docs::empty_trash(inner, &workspace_id),
        RpcRequest::GetOrCreateJournal { workspace_id, date } => {
            docs::get_or_create_journal(inner, &workspace_id, date)
        }
        RpcRequest::ListJournalsByMonth {
            workspace_id,
            year,
            month,
        } => docs::list_journals_by_month(inner, &workspace_id, year, month),
        RpcRequest::SaveDocAsTemplate {
            workspace_id,
            doc_id,
            title,
        } => docs::save_doc_as_template(inner, &workspace_id, &doc_id, title),

        // Page Blocks (5)
        RpcRequest::InsertBlock {
            workspace_id,
            doc_id,
            parent_id,
            after_block_id,
            kind,
            content,
        } => blocks::insert_block(
            inner,
            &workspace_id,
            &doc_id,
            parent_id,
            after_block_id,
            *kind,
            content,
        ),
        RpcRequest::UpdateBlock {
            workspace_id,
            doc_id,
            block_id,
            kind,
            content,
        } => blocks::update_block(
            inner,
            &workspace_id,
            &doc_id,
            &block_id,
            kind.map(|k| *k),
            content,
        ),
        RpcRequest::MoveBlock {
            workspace_id,
            doc_id,
            block_id,
            new_parent_id,
            index,
        } => blocks::move_block(inner, &workspace_id, &doc_id, &block_id, new_parent_id, index),
        RpcRequest::DeleteBlock {
            workspace_id,
            doc_id,
            block_id,
        } => blocks::delete_block(inner, &workspace_id, &doc_id, &block_id),
        RpcRequest::ReplaceDocBlocks {
            workspace_id,
            doc_id,
            root_block_ids,
            blocks,
        } => blocks::replace_doc_blocks(inner, &workspace_id, &doc_id, root_block_ids, blocks),

        // Edgeless Canvas (11)
        RpcRequest::UpsertElement {
            workspace_id,
            doc_id,
            element,
        } => canvas::upsert_element(inner, &workspace_id, &doc_id, *element),
        RpcRequest::BatchUpsertElements {
            workspace_id,
            doc_id,
            elements,
        } => canvas::batch_upsert_elements(inner, &workspace_id, &doc_id, elements),
        RpcRequest::DeleteElements {
            workspace_id,
            doc_id,
            element_ids,
        } => canvas::delete_elements(inner, &workspace_id, &doc_id, element_ids),
        RpcRequest::UpdateViewport {
            workspace_id,
            doc_id,
            viewport,
        } => canvas::update_viewport(inner, &workspace_id, &doc_id, viewport),
        RpcRequest::AlignElements {
            workspace_id,
            doc_id,
            element_ids,
            alignment,
        } => canvas::align_elements(inner, &workspace_id, &doc_id, element_ids, alignment),
        RpcRequest::ReorderElements {
            workspace_id,
            doc_id,
            element_ids,
            action,
        } => canvas::reorder_elements(inner, &workspace_id, &doc_id, element_ids, action),
        RpcRequest::GroupElements {
            workspace_id,
            doc_id,
            element_ids,
            title,
        } => canvas::group_elements(inner, &workspace_id, &doc_id, element_ids, title),
        RpcRequest::UngroupElement {
            workspace_id,
            doc_id,
            group_id,
        } => canvas::ungroup_element(inner, &workspace_id, &doc_id, &group_id),
        RpcRequest::AutoLayoutMindmap {
            workspace_id,
            doc_id,
            element_id,
        } => canvas::auto_layout_mindmap(inner, &workspace_id, &doc_id, &element_id),
        RpcRequest::RouteConnector {
            workspace_id,
            doc_id,
            element_id,
        } => canvas::route_connector(inner, &workspace_id, &doc_id, &element_id),
        RpcRequest::ExportCanvasSvg {
            workspace_id,
            doc_id,
            frame_id,
        } => canvas::export_canvas_svg(inner, &workspace_id, &doc_id, frame_id),

        // Undo / Redo & History Snapshots (6)
        RpcRequest::Undo {
            workspace_id,
            doc_id,
        } => history::undo(inner, &workspace_id, &doc_id),
        RpcRequest::Redo {
            workspace_id,
            doc_id,
        } => history::redo(inner, &workspace_id, &doc_id),
        RpcRequest::CreateSnapshot {
            workspace_id,
            doc_id,
            label,
        } => history::create_snapshot(inner, &workspace_id, &doc_id, label),
        RpcRequest::ListSnapshots {
            workspace_id,
            doc_id,
        } => history::list_snapshots(inner, &workspace_id, &doc_id),
        RpcRequest::GetSnapshot {
            workspace_id,
            snapshot_id,
        } => history::get_snapshot(inner, &workspace_id, &snapshot_id),
        RpcRequest::RestoreSnapshot {
            workspace_id,
            doc_id,
            snapshot_id,
        } => history::restore_snapshot(inner, &workspace_id, &doc_id, &snapshot_id),

        // Local Comments (4)
        RpcRequest::AddComment {
            workspace_id,
            doc_id,
            block_id,
            anchor_quote,
            author,
            body,
        } => history::add_comment(
            inner,
            &workspace_id,
            &doc_id,
            block_id,
            anchor_quote,
            author,
            body,
        ),
        RpcRequest::ReplyComment {
            workspace_id,
            doc_id,
            comment_id,
            author,
            body,
        } => history::reply_comment(inner, &workspace_id, &doc_id, &comment_id, author, body),
        RpcRequest::ResolveComment {
            workspace_id,
            doc_id,
            comment_id,
            resolved,
        } => history::resolve_comment(inner, &workspace_id, &doc_id, &comment_id, resolved),
        RpcRequest::DeleteComment {
            workspace_id,
            doc_id,
            comment_id,
        } => history::delete_comment(inner, &workspace_id, &doc_id, &comment_id),

        // Databases (14)
        RpcRequest::CreateDatabase {
            workspace_id,
            doc_id,
            title,
        } => database::create_database(inner, &workspace_id, &doc_id, title),
        RpcRequest::GetDatabase {
            workspace_id,
            database_id,
        } => database::get_database(inner, &workspace_id, &database_id),
        RpcRequest::UpdateDatabase {
            workspace_id,
            database,
        } => database::update_database(inner, &workspace_id, *database),
        RpcRequest::DeleteDatabase {
            workspace_id,
            database_id,
        } => database::delete_database(inner, &workspace_id, &database_id),
        RpcRequest::AddDatabaseColumn {
            workspace_id,
            database_id,
            column,
        } => database::add_database_column(inner, &workspace_id, &database_id, column),
        RpcRequest::UpdateDatabaseColumn {
            workspace_id,
            database_id,
            column,
        } => database::update_database_column(inner, &workspace_id, &database_id, column),
        RpcRequest::DeleteDatabaseColumn {
            workspace_id,
            database_id,
            column_id,
        } => database::delete_database_column(inner, &workspace_id, &database_id, &column_id),
        RpcRequest::AddDatabaseRow {
            workspace_id,
            database_id,
            cells,
            create_doc,
        } => database::add_database_row(inner, &workspace_id, &database_id, cells, create_doc),
        RpcRequest::UpdateDatabaseCell {
            workspace_id,
            database_id,
            row_id,
            column_id,
            value,
        } => database::update_database_cell(
            inner,
            &workspace_id,
            &database_id,
            &row_id,
            &column_id,
            value,
        ),
        RpcRequest::ReorderDatabaseRow {
            workspace_id,
            database_id,
            row_id,
            new_order,
        } => database::reorder_database_row(inner, &workspace_id, &database_id, &row_id, new_order),
        RpcRequest::DeleteDatabaseRow {
            workspace_id,
            database_id,
            row_id,
        } => database::delete_database_row(inner, &workspace_id, &database_id, &row_id),
        RpcRequest::UpsertDatabaseView {
            workspace_id,
            database_id,
            view,
        } => database::upsert_database_view(inner, &workspace_id, &database_id, *view),
        RpcRequest::DeleteDatabaseView {
            workspace_id,
            database_id,
            view_id,
        } => database::delete_database_view(inner, &workspace_id, &database_id, &view_id),
        RpcRequest::QueryDatabaseView {
            workspace_id,
            database_id,
            view_id,
        } => database::query_database_view(inner, &workspace_id, &database_id, &view_id),

        // Organization: Collections, Tags, Folders, Favorites (13)
        RpcRequest::ListCollections { workspace_id } => {
            organize::list_collections(inner, &workspace_id)
        }
        RpcRequest::UpsertCollection {
            workspace_id,
            collection,
        } => organize::upsert_collection(inner, &workspace_id, *collection),
        RpcRequest::DeleteCollection {
            workspace_id,
            collection_id,
        } => organize::delete_collection(inner, &workspace_id, &collection_id),
        RpcRequest::EvaluateCollection {
            workspace_id,
            collection_id,
        } => organize::evaluate_collection(inner, &workspace_id, &collection_id),
        RpcRequest::ListTags { workspace_id } => organize::list_tags(inner, &workspace_id),
        RpcRequest::UpsertTag { workspace_id, tag } => {
            organize::upsert_tag(inner, &workspace_id, tag)
        }
        RpcRequest::DeleteTag {
            workspace_id,
            tag_id,
        } => organize::delete_tag(inner, &workspace_id, &tag_id),
        RpcRequest::ListFolders { workspace_id } => organize::list_folders(inner, &workspace_id),
        RpcRequest::UpsertFolder {
            workspace_id,
            folder,
        } => organize::upsert_folder(inner, &workspace_id, folder),
        RpcRequest::DeleteFolder {
            workspace_id,
            folder_id,
        } => organize::delete_folder(inner, &workspace_id, &folder_id),
        RpcRequest::ListFavorites { workspace_id } => {
            organize::list_favorites(inner, &workspace_id)
        }
        RpcRequest::UpsertFavorite { workspace_id, item } => {
            organize::upsert_favorite(inner, &workspace_id, item)
        }
        RpcRequest::DeleteFavorite {
            workspace_id,
            favorite_id,
        } => organize::delete_favorite(inner, &workspace_id, &favorite_id),

        // Search & Knowledge Graph (3)
        RpcRequest::Search {
            workspace_id,
            query,
        } => organize::search(inner, &workspace_id, query),
        RpcRequest::GetBacklinks {
            workspace_id,
            doc_id,
        } => organize::get_backlinks(inner, &workspace_id, &doc_id),
        RpcRequest::GetLinkGraph { workspace_id } => {
            organize::get_link_graph(inner, &workspace_id)
        }

        // Blobs & Import / Export (6)
        RpcRequest::ListBlobs { workspace_id } => io::list_blobs(inner, &workspace_id),
        RpcRequest::DeleteBlob { workspace_id, hash } => {
            io::delete_blob(inner, &workspace_id, &hash)
        }
        RpcRequest::ExportDoc {
            workspace_id,
            doc_id,
            format,
        } => io::export_doc(inner, &workspace_id, &doc_id, format),
        RpcRequest::ImportDoc {
            workspace_id,
            format,
            filename,
            content,
            folder_id,
        } => io::import_doc(inner, &workspace_id, format, filename, content, folder_id),
        RpcRequest::ExportWorkspaceZip { workspace_id } => {
            io::export_workspace_zip(inner, &workspace_id)
        }
        RpcRequest::ImportWorkspaceZip {
            archive_base64,
            workspace_name,
        } => io::import_workspace_zip(inner, &archive_base64, workspace_name),

        // Local AI, Hybrid GraphRAG, Agent, Verification & Feedback (10)
        RpcRequest::GetAiStatus { workspace_id } => ai::get_ai_status(inner, &workspace_id),
        RpcRequest::UpdateAiConfig {
            workspace_id,
            config,
        } => ai::update_ai_config(inner, &workspace_id, *config),
        RpcRequest::DiscoverLocalProviders {} => ai::discover_local_providers(),
        RpcRequest::ReindexEmbeddings { workspace_id } => {
            ai::reindex_embeddings(inner, &workspace_id)
        }
        RpcRequest::HybridRagQuery {
            workspace_id,
            query,
            scope_doc_id,
            limit,
        } => ai::hybrid_rag_query(inner, &workspace_id, query, scope_doc_id, limit),
        RpcRequest::RunAgentAction {
            workspace_id,
            doc_id,
            prompt,
            action_hint,
            confirmed,
        } => ai::run_agent_action(inner, &workspace_id, doc_id, prompt, action_hint, confirmed),
        RpcRequest::RunMarginReview {
            workspace_id,
            doc_id,
        } => ai::run_margin_review(inner, &workspace_id, &doc_id),
        RpcRequest::VerifyDatabase {
            workspace_id,
            database_id,
        } => ai::verify_database(inner, &workspace_id, &database_id),
        RpcRequest::SubmitAiFeedback {
            workspace_id,
            interaction_id,
            rating,
            reason_tag,
            note,
            prompt,
            output_summary,
        } => ai::submit_ai_feedback(
            inner,
            &workspace_id,
            interaction_id,
            rating,
            reason_tag,
            note,
            prompt,
            output_summary,
        ),
        RpcRequest::ListAiFeedback {
            workspace_id,
            limit,
        } => ai::list_ai_feedback(inner, &workspace_id, limit),
    }
}
