//! Native desktop application menu (macOS, Linux, Windows).
//!
//! Compiled exclusively under `#[cfg(desktop)]` so mobile targets (Android / iOS)
//! build cleanly without desktop menu APIs.

use serde::Serialize;
use tauri::menu::{Menu, MenuBuilder, MenuEvent, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

/// WebView event name emitted whenever a custom desktop menu action is triggered.
pub const MENU_ACTION_EVENT: &str = "la:menu-action";

/// Payload emitted to the WebView over [`MENU_ACTION_EVENT`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuActionPayload {
    pub action: &'static str,
}

/// Stable action identifiers shared between menu items and WebView event listeners.
pub const ACTION_NEW_DOCUMENT: &str = "new-document";
pub const ACTION_IMPORT: &str = "import";
pub const ACTION_EXPORT: &str = "export";
pub const ACTION_FIND: &str = "find";
pub const ACTION_QUICK_SEARCH: &str = "quick-search";
pub const ACTION_TOGGLE_MODE: &str = "toggle-mode";
pub const ACTION_TOGGLE_SIDEBAR: &str = "toggle-sidebar";
pub const ACTION_SHORTCUTS: &str = "shortcuts";
pub const ACTION_ABOUT: &str = "about";

/// Build the native macOS-friendly application menu bar for Looseleaf AFFiNE.
pub fn build_app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    // File submenu
    let new_doc = MenuItemBuilder::with_id(ACTION_NEW_DOCUMENT, "New Document")
        .accelerator("CmdOrCtrl+N")
        .build(app)?;
    let import_item = MenuItemBuilder::with_id(ACTION_IMPORT, "Import...")
        .accelerator("CmdOrCtrl+Shift+I")
        .build(app)?;
    let export_item = MenuItemBuilder::with_id(ACTION_EXPORT, "Export...")
        .accelerator("CmdOrCtrl+Shift+E")
        .build(app)?;

    let file_builder = SubmenuBuilder::new(app, "File")
        .item(&new_doc)
        .separator()
        .item(&import_item)
        .item(&export_item);

    #[cfg(not(target_os = "macos"))]
    let file_builder = file_builder.separator().quit();
    let file_menu = file_builder.build()?;

    // Edit submenu (standard system editing items + Find)
    let find_item = MenuItemBuilder::with_id(ACTION_FIND, "Find")
        .accelerator("CmdOrCtrl+F")
        .build(app)?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&find_item)
        .build()?;

    // View submenu
    let quick_search = MenuItemBuilder::with_id(ACTION_QUICK_SEARCH, "Quick Search")
        .accelerator("CmdOrCtrl+K")
        .build(app)?;
    let toggle_mode = MenuItemBuilder::with_id(ACTION_TOGGLE_MODE, "Toggle Page / Edgeless")
        .accelerator("Alt+S")
        .build(app)?;
    let toggle_sidebar = MenuItemBuilder::with_id(ACTION_TOGGLE_SIDEBAR, "Toggle Sidebar")
        .accelerator("CmdOrCtrl+\\")
        .build(app)?;

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&quick_search)
        .item(&toggle_mode)
        .item(&toggle_sidebar)
        .separator()
        .fullscreen()
        .build()?;

    // Window submenu
    let maximize_item = PredefinedMenuItem::maximize(app, None)?;
    let window_menu = SubmenuBuilder::new(app, "Window")
        .minimize()
        .item(&maximize_item)
        .separator()
        .close_window()
        .build()?;

    // Help submenu
    let shortcuts_item = MenuItemBuilder::with_id(ACTION_SHORTCUTS, "Keyboard Shortcuts")
        .accelerator("CmdOrCtrl+/")
        .build(app)?;
    let about_item = MenuItemBuilder::with_id(ACTION_ABOUT, "About Looseleaf AFFiNE").build(app)?;

    let help_menu = SubmenuBuilder::new(app, "Help")
        .item(&shortcuts_item)
        .separator()
        .item(&about_item)
        .build()?;

    #[cfg(target_os = "macos")]
    let menu_builder = {
        let app_menu = SubmenuBuilder::new(app, "Looseleaf AFFiNE")
            .about(None)
            .separator()
            .services()
            .separator()
            .hide()
            .hide_others()
            .show_all()
            .separator()
            .quit()
            .build()?;
        MenuBuilder::new(app).item(&app_menu)
    };

    #[cfg(not(target_os = "macos"))]
    let menu_builder = MenuBuilder::new(app);

    menu_builder
        .items(&[&file_menu, &edit_menu, &view_menu, &window_menu, &help_menu])
        .build()
}

/// Resolve a menu item ID into a canonical action string, returning `None` for predefined OS items.
#[must_use]
pub fn resolve_menu_action(id: &str) -> Option<&'static str> {
    match id {
        ACTION_NEW_DOCUMENT => Some(ACTION_NEW_DOCUMENT),
        ACTION_IMPORT => Some(ACTION_IMPORT),
        ACTION_EXPORT => Some(ACTION_EXPORT),
        ACTION_FIND => Some(ACTION_FIND),
        ACTION_QUICK_SEARCH => Some(ACTION_QUICK_SEARCH),
        ACTION_TOGGLE_MODE => Some(ACTION_TOGGLE_MODE),
        ACTION_TOGGLE_SIDEBAR => Some(ACTION_TOGGLE_SIDEBAR),
        ACTION_SHORTCUTS => Some(ACTION_SHORTCUTS),
        ACTION_ABOUT => Some(ACTION_ABOUT),
        _ => None,
    }
}

/// Forward custom desktop menu selections to the frontend WebView via [`MENU_ACTION_EVENT`].
pub fn handle_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if let Some(action) = resolve_menu_action(event.id().as_ref()) {
        let payload = MenuActionPayload { action };
        if let Err(err) = app.emit(MENU_ACTION_EVENT, payload) {
            tracing::error!(action, error = %err, "failed to emit desktop menu action event");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_menu_ids_resolve_and_serialize() {
        let expected = [
            ACTION_NEW_DOCUMENT,
            ACTION_IMPORT,
            ACTION_EXPORT,
            ACTION_FIND,
            ACTION_QUICK_SEARCH,
            ACTION_TOGGLE_MODE,
            ACTION_TOGGLE_SIDEBAR,
            ACTION_SHORTCUTS,
            ACTION_ABOUT,
        ];
        for id in expected {
            assert_eq!(resolve_menu_action(id), Some(id));
            let json = serde_json::to_value(MenuActionPayload { action: id }).unwrap();
            assert_eq!(json, serde_json::json!({ "action": id }));
        }
        assert_eq!(resolve_menu_action("predefined.quit"), None);
    }
}
