#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use envori::core::{
    build_tree_lines, format_bytes, inspect_zip_for_restore, pack_env_files, parse_peek_lines,
    restore_env_files, scan_env_files, DiffKind, EnvEntry, RestoreEntry,
};
use envori::{AppWindow, DiffItem, PackItem, PeekLineItem, RestoreItem, Theme};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::process::Command;
use std::rc::Rc;

#[derive(Default)]
struct AppState {
    source_dir: Option<PathBuf>,
    all_pack_entries: Vec<EnvEntry>,
    pack_checked: Vec<bool>,
    visible_indices: Vec<usize>,
    last_zip_path: Option<PathBuf>,
    restore_zip_path: Option<PathBuf>,
    restore_target_dir: Option<PathBuf>,
    restore_entries: Vec<RestoreEntry>,
    restore_checked: Vec<bool>,
}

#[cfg(target_os = "windows")]
fn is_system_dark_mode() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) =
        hkcu.open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
    {
        if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
            return val == 0;
        }
    }
    true
}

#[cfg(not(target_os = "windows"))]
fn is_system_dark_mode() -> bool {
    true
}

fn load_folder_into_pack(ui: &AppWindow, state: &mut AppState, folder: PathBuf) {
    match scan_env_files(&folder, false) {
        Ok(entries) => {
            let count = entries.len();
            state.pack_checked = vec![true; count];
            state.all_pack_entries = entries;
            state.source_dir = Some(folder.clone());

            let proj_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "project".to_string());
            ui.set_source_dir_text(folder.display().to_string().into());
            ui.set_output_zip_name(format!("{}-envs", proj_name).into());
            ui.set_selected_pack_index(0);
            refresh_pack_model(ui, state);
            ui.set_active_screen(1);
            ui.set_status_message(format!("Loaded {} .env file(s)", count).into());
        }
        Err(err) => ui.set_status_message(err.into()),
    }
}

fn load_zip_into_restore(ui: &AppWindow, state: &mut AppState, zip_path: PathBuf) {
    let target_dir = state
        .restore_target_dir
        .clone()
        .or_else(|| zip_path.parent().map(|p| p.to_path_buf()));

    match inspect_zip_for_restore(&zip_path, target_dir.as_deref()) {
        Ok((manifest, entries)) => {
            let count = entries.len();
            // Auto-match subfolder if project_name exists next to the zip
            let matched_target = if let (Some(mf), Some(parent)) = (&manifest, zip_path.parent()) {
                let candidate = parent.join(&mf.project_name);
                if candidate.is_dir() {
                    Some(candidate)
                } else {
                    target_dir
                }
            } else {
                target_dir
            };

            let entries = if let Some(ref t) = matched_target {
                inspect_zip_for_restore(&zip_path, Some(t))
                    .map(|(_, e)| e)
                    .unwrap_or(entries)
            } else {
                entries
            };

            state.restore_checked = vec![true; count];
            state.restore_entries = entries;
            state.restore_zip_path = Some(zip_path.clone());
            state.restore_target_dir = matched_target.clone();
            ui.set_restore_zip_text(
                zip_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_restore_target_text(
                matched_target
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_selected_restore_index(0);
            refresh_restore_model(ui, state);
            ui.set_active_screen(3);
            ui.set_status_message(
                format!("Opened {} ({} files)", ui.get_restore_zip_text(), count).into(),
            );
        }
        Err(err) => ui.set_status_message(err.into()),
    }
}

fn refresh_pack_model(ui: &AppWindow, state: &mut AppState) {
    let query = ui.get_search_query().to_string().to_ascii_lowercase();
    let hide_example = ui.get_hide_example();

    state.visible_indices.clear();
    let mut items = Vec::new();
    let mut selected_count = 0usize;

    for (idx, entry) in state.all_pack_entries.iter().enumerate() {
        if hide_example && entry.env_tag == "example" {
            continue;
        }
        if !query.is_empty() && !entry.relative_path.to_ascii_lowercase().contains(&query) {
            continue;
        }
        let checked = state.pack_checked.get(idx).copied().unwrap_or(true);
        if checked {
            selected_count += 1;
        }
        state.visible_indices.push(idx);
        items.push(PackItem {
            relative_path: entry.relative_path.clone().into(),
            display_name: entry.display_name.clone().into(),
            repo_group: entry.repo_group.clone().into(),
            env_tag: entry.env_tag.clone().into(),
            size_label: format_bytes(entry.size_bytes).into(),
            checked,
        });
    }

    let total_visible = items.len();
    ui.set_pack_items(ModelRc::new(VecModel::from(items)));
    ui.set_pack_selected_count(selected_count as i32);
    ui.set_pack_summary_text(
        format!("{} of {} files selected", selected_count, total_visible).into(),
    );

    if total_visible > 0 {
        let cur = ui.get_selected_pack_index();
        let target_row = if cur >= 0 && (cur as usize) < total_visible {
            cur as usize
        } else {
            0
        };
        ui.set_selected_pack_index(target_row as i32);
        update_peek(ui, state, target_row);
    } else {
        ui.set_selected_pack_index(-1);
        ui.set_peek_filename("No matching files".into());
        ui.set_peek_lines(ModelRc::new(VecModel::from(Vec::<PeekLineItem>::new())));
    }
}

fn update_peek(ui: &AppWindow, state: &AppState, visible_row: usize) {
    let Some(&entry_idx) = state.visible_indices.get(visible_row) else {
        return;
    };
    let Some(entry) = state.all_pack_entries.get(entry_idx) else {
        return;
    };
    ui.set_peek_filename(entry.relative_path.clone().into());
    let lines: Vec<PeekLineItem> = parse_peek_lines(&entry.full_path, ui.get_mask_secrets())
        .into_iter()
        .map(|l| PeekLineItem {
            key: l.key.into(),
            value: l.value.into(),
            is_secret: l.is_secret,
            is_comment: l.is_comment,
        })
        .collect();
    ui.set_peek_lines(ModelRc::new(VecModel::from(lines)));
}

fn refresh_restore_model(ui: &AppWindow, state: &AppState) {
    let mut items = Vec::new();
    let mut selected_count = 0usize;
    let mut new_count = 0usize;
    let mut conflict_count = 0usize;

    for (idx, entry) in state.restore_entries.iter().enumerate() {
        if entry.exists {
            conflict_count += 1;
        } else {
            new_count += 1;
        }
        let checked = state.restore_checked.get(idx).copied().unwrap_or(true);
        if checked {
            selected_count += 1;
        }
        items.push(RestoreItem {
            relative_path: entry.relative_path.clone().into(),
            exists: entry.exists,
            checked,
        });
    }

    ui.set_restore_items(ModelRc::new(VecModel::from(items)));
    ui.set_restore_selected_count(selected_count as i32);
    ui.set_restore_summary_text(
        format!("{} New  •  {} Conflict", new_count, conflict_count).into(),
    );

    if !state.restore_entries.is_empty() {
        let cur = ui.get_selected_restore_index();
        let row = if cur >= 0 && (cur as usize) < state.restore_entries.len() {
            cur as usize
        } else {
            0
        };
        ui.set_selected_restore_index(row as i32);
        update_diff_preview(ui, state, row);
    } else {
        ui.set_selected_restore_index(-1);
        ui.set_diff_filename("".into());
        ui.set_diff_items(ModelRc::new(VecModel::from(Vec::<DiffItem>::new())));
    }
}

fn update_diff_preview(ui: &AppWindow, state: &AppState, row: usize) {
    let Some(entry) = state.restore_entries.get(row) else {
        return;
    };
    ui.set_diff_filename(entry.relative_path.clone().into());
    let diffs: Vec<DiffItem> = entry
        .diff_lines
        .iter()
        .map(|d| DiffItem {
            key: d.key.clone().into(),
            kind: match d.kind {
                DiffKind::Added => "added",
                DiffKind::Changed => "changed",
                DiffKind::Unchanged => "unchanged",
            }
            .into(),
        })
        .collect();
    ui.set_diff_items(ModelRc::new(VecModel::from(diffs)));
}

fn main() -> Result<(), slint::PlatformError> {
    if std::env::args().any(|a| a == "--software") && std::env::var_os("SLINT_BACKEND").is_none() {
        std::env::set_var("SLINT_BACKEND", "winit-software");
    } else if std::env::var_os("SLINT_BACKEND").is_none() {
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .select()?;
    }

    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::default()));

    // Detect Windows System Theme on startup
    Theme::get(&ui).set_dark_mode(is_system_dark_mode());

    // Optional CLI startup path: `envori.exe <folder-or-zip>` (supports Explorer "Open with" / drop onto exe)
    if let Some(startup_arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) {
        let p = PathBuf::from(&startup_arg);
        let mut st = state.borrow_mut();
        if p.is_dir() {
            load_folder_into_pack(&ui, &mut st, p);
        } else if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            load_zip_into_restore(&ui, &mut st, p);
        }
    }

    // OS Native Drag-and-Drop via winit window events
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.window()
            .on_winit_window_event(move |_win, event| match event {
                winit::event::WindowEvent::HoveredFile(_) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_is_dragging_over(true);
                    }
                    EventResult::Propagate
                }
                winit::event::WindowEvent::HoveredFileCancelled => {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_is_dragging_over(false);
                    }
                    EventResult::Propagate
                }
                winit::event::WindowEvent::DroppedFile(path) => {
                    if let Some(ui) = ui_weak.upgrade() {
                        ui.set_is_dragging_over(false);
                        let mut st = state.borrow_mut();
                        if path.is_dir() {
                            load_folder_into_pack(&ui, &mut st, path.clone());
                        } else if path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                        {
                            load_zip_into_restore(&ui, &mut st, path.clone());
                        } else {
                            ui.set_status_message(
                                "Please drop a project folder or a .zip file".into(),
                            );
                        }
                    }
                    EventResult::Propagate
                }
                _ => EventResult::Propagate,
            });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_choose_folder(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let mut st = state.borrow_mut();
                load_folder_into_pack(&ui, &mut st, folder);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_filter_changed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            refresh_pack_model(&ui, &mut st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_toggle_pack_item(move |row| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(&entry_idx) = st.visible_indices.get(row as usize) {
                if let Some(flag) = st.pack_checked.get_mut(entry_idx) {
                    *flag = !*flag;
                }
                refresh_pack_model(&ui, &mut st);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_pack_row(move |row| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            ui.set_selected_pack_index(row);
            update_peek(&ui, &st, row as usize);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_all_pack(move |val| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let indices = st.visible_indices.clone();
            for idx in indices {
                if let Some(flag) = st.pack_checked.get_mut(idx) {
                    *flag = val;
                }
            }
            refresh_pack_model(&ui, &mut st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_toggle_mask(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let next = !ui.get_mask_secrets();
            ui.set_mask_secrets(next);
            let st = state.borrow();
            let row = ui.get_selected_pack_index();
            if row >= 0 {
                update_peek(&ui, &st, row as usize);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_run_pack(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let Some(src) = st.source_dir.clone() else {
                return;
            };
            let selected: Vec<String> = st
                .visible_indices
                .iter()
                .filter_map(|&idx| {
                    if st.pack_checked.get(idx).copied().unwrap_or(false) {
                        st.all_pack_entries
                            .get(idx)
                            .map(|e| e.relative_path.clone())
                    } else {
                        None
                    }
                })
                .collect();

            let raw_name = ui.get_output_zip_name().to_string();
            let clean_name = raw_name.trim().trim_end_matches(".zip");
            let file_name = if clean_name.is_empty() {
                "project-envs.zip".to_string()
            } else {
                format!("{}.zip", clean_name)
            };
            let default_dir = src.parent().unwrap_or(&src);
            let output_zip = default_dir.join(&file_name);

            match pack_env_files(&src, &selected, &output_zip) {
                Ok(manifest) => {
                    let size = std::fs::metadata(&output_zip).map(|m| m.len()).unwrap_or(0);
                    let tree = build_tree_lines(&selected, &manifest.project_name).join("\n");
                    st.last_zip_path = Some(output_zip.clone());
                    ui.set_last_zip_path(output_zip.display().to_string().into());
                    ui.set_last_zip_summary(
                        format!(
                            "{}  •  {} file(s)  •  {}",
                            file_name,
                            manifest.total_files,
                            format_bytes(size)
                        )
                        .into(),
                    );
                    ui.set_last_tree_preview(tree.into());
                    ui.set_active_screen(2);
                    ui.set_status_message(format!("Saved {}", output_zip.display()).into());
                }
                Err(err) => ui.set_status_message(err.into()),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_copy_zip_file(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            if let Some(zip_path) = &st.last_zip_path {
                #[cfg(target_os = "windows")]
                {
                    let escaped = zip_path.display().to_string().replace('\'', "''");
                    let _ = Command::new("powershell")
                        .args([
                            "-NoProfile",
                            "-Command",
                            &format!("Set-Clipboard -Path '{}'", escaped),
                        ])
                        .spawn();
                }
                #[cfg(not(target_os = "windows"))]
                let _ = zip_path;
                ui.set_status_message(
                    "Copied .zip file to clipboard — press Ctrl+V in chat to send!".into(),
                );
            }
        });
    }

    {
        let state = Rc::clone(&state);
        ui.on_open_output_folder(move || {
            let st = state.borrow();
            if let Some(zip_path) = &st.last_zip_path {
                #[cfg(target_os = "windows")]
                {
                    let _ = Command::new("explorer")
                        .arg(format!("/select,{}", zip_path.display()))
                        .spawn();
                }
                #[cfg(not(target_os = "windows"))]
                let _ = zip_path;
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_open_zip(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(zip_path) = rfd::FileDialog::new()
                .add_filter("Zip Archive", &["zip"])
                .pick_file()
            {
                let mut st = state.borrow_mut();
                load_zip_into_restore(&ui, &mut st, zip_path);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_change_restore_target(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(target) = rfd::FileDialog::new().pick_folder() {
                let mut st = state.borrow_mut();
                if let Some(zip_path) = st.restore_zip_path.clone() {
                    if let Ok((_m, entries)) = inspect_zip_for_restore(&zip_path, Some(&target)) {
                        st.restore_checked = vec![true; entries.len()];
                        st.restore_entries = entries;
                    }
                }
                st.restore_target_dir = Some(target.clone());
                ui.set_restore_target_text(target.display().to_string().into());
                refresh_restore_model(&ui, &st);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_toggle_restore_item(move |row| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(flag) = st.restore_checked.get_mut(row as usize) {
                *flag = !*flag;
            }
            refresh_restore_model(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_restore_row(move |row| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            ui.set_selected_restore_index(row);
            update_diff_preview(&ui, &st, row as usize);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_all_restore(move |val| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.restore_checked.fill(val);
            refresh_restore_model(&ui, &st);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_new_only_restore(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let flags: Vec<bool> = st.restore_entries.iter().map(|e| !e.exists).collect();
            st.restore_checked = flags;
            refresh_restore_model(&ui, &st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_run_restore(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            let (Some(zip_path), Some(target)) = (&st.restore_zip_path, &st.restore_target_dir)
            else {
                return;
            };
            let selected: Vec<String> = st
                .restore_entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    if st.restore_checked.get(i).copied().unwrap_or(false) {
                        Some(e.relative_path.clone())
                    } else {
                        None
                    }
                })
                .collect();
            let overwrite = ui.get_overwrite_existing();
            match restore_env_files(zip_path, target, &selected, overwrite) {
                Ok(count) => {
                    ui.set_status_message(
                        format!("Restored {} .env file(s) into {}", count, target.display()).into(),
                    );
                }
                Err(err) => ui.set_status_message(err.into()),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_set_theme_mode(move |mode| {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_theme_mode(mode);
            let dark = match mode {
                1 => false,
                2 => true,
                _ => is_system_dark_mode(),
            };
            Theme::get(&ui).set_dark_mode(dark);
        });
    }

    ui.run()
}
