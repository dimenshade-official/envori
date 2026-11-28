#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use envori::core::{
    build_pack_filter_chips, build_tree_lines, compute_pack_tree_fingerprint,
    compute_restore_fingerprint, find_matching_key, format_bytes, format_diff_entry_i18n,
    format_env_tag_label, inspect_zip_for_restore_with_password, is_excluded_path,
    pack_env_files_with_options, parse_peek_lines, restore_env_files_with_options, scan_env_files,
    DiffKind, EnvEntry, FilterChipSpec, RestoreEntry, RestoreFingerprint,
};
use envori::platform::{
    clean_display_path, clean_parent_dir, copy_file_to_clipboard, copy_text_to_clipboard,
    open_in_explorer, send_os_notification,
};
use envori::updater::{
    check_latest_release, cleanup_stale_update_artifacts, current_app_version,
    download_and_apply_update, relaunch_and_exit, UpdateApplyOutcome, UpdateCheckOutcome,
    UpdateInfo,
};
use envori::{
    AppWindow, DiffItem, FilterChipItem, I18n, PackItem, PeekLineItem, RestoreItem, Theme,
};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct AppState {
    source_dir: Option<PathBuf>,
    all_pack_entries: Vec<EnvEntry>,
    pack_checked: Vec<bool>,
    pack_unchecked_paths: BTreeSet<String>,
    pack_fingerprint: Vec<(String, u64, u128)>,
    pack_dir_missing: bool,
    visible_indices: Vec<usize>,
    last_zip_path: Option<PathBuf>,
    restore_zip_path: Option<PathBuf>,
    restore_target_dir: Option<PathBuf>,
    restore_entries: Vec<RestoreEntry>,
    restore_checked: Vec<bool>,
    restore_custom_unchecked: BTreeSet<String>,
    restore_fingerprint: Option<RestoreFingerprint>,
    restore_zip_missing: bool,
    restore_password: Option<String>,
    restore_locked: bool,
}

struct LiveWatcher {
    watcher: Option<RecommendedWatcher>,
    watched: BTreeSet<(PathBuf, bool)>,
}

impl LiveWatcher {
    fn new(
        dirty: Arc<AtomicBool>,
        wake_flag: Arc<AtomicBool>,
        ui_weak: slint::Weak<AppWindow>,
    ) -> Self {
        let dirty_cb = Arc::clone(&dirty);
        let wake_cb = Arc::clone(&wake_flag);
        let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(event) = res else { return };
            if matches!(event.kind, EventKind::Access(_)) {
                return;
            }
            if !event.paths.is_empty() && event.paths.iter().all(|p| is_excluded_path(p)) {
                return;
            }
            dirty_cb.store(true, Ordering::Release);
            if !wake_cb.swap(true, Ordering::AcqRel) {
                let ui_w = ui_weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(_ui) = ui_w.upgrade() {
                        // Event loop wakeup lets live reconcile run cleanly via scheduled check
                    }
                });
            }
        })
        .ok();
        Self {
            watcher,
            watched: BTreeSet::new(),
        }
    }

    fn sync_targets(&mut self, state: &AppState) {
        let Some(ref mut w) = self.watcher else {
            return;
        };
        let mut desired: BTreeSet<(PathBuf, bool)> = BTreeSet::new();

        if let Some(ref src) = state.source_dir {
            if src.is_dir() {
                desired.insert((src.clone(), true));
            } else if let Some(parent) = nearest_existing_ancestor(src) {
                desired.insert((parent, false));
            }
        }
        if let Some(ref target) = state.restore_target_dir {
            if target.is_dir() {
                desired.insert((target.clone(), true));
            } else if let Some(parent) = nearest_existing_ancestor(target) {
                desired.insert((parent, false));
            }
        }
        if let Some(ref zip) = state.restore_zip_path {
            if let Some(parent) = zip.parent() {
                if parent.is_dir() {
                    desired.insert((parent.to_path_buf(), false));
                }
            }
        }

        if desired == self.watched {
            return;
        }

        for (old_path, _) in self.watched.difference(&desired) {
            let _ = w.unwatch(old_path);
        }
        let mut active = BTreeSet::new();
        for (path, recursive) in &desired {
            let mode = if *recursive {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            if w.watch(path, mode).is_ok() {
                active.insert((path.clone(), *recursive));
            }
        }
        self.watched = active;
    }
}

fn nearest_existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut cur = path.parent();
    while let Some(p) = cur {
        if p.is_dir() {
            return Some(p.to_path_buf());
        }
        cur = p.parent();
    }
    None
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

#[cfg(target_os = "macos")]
fn is_system_dark_mode() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .map(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains("dark")
        })
        .unwrap_or(false)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn is_system_dark_mode() -> bool {
    if let Ok(theme) = std::env::var("GTK_THEME") {
        if theme.to_lowercase().contains(":dark") {
            return true;
        }
    }
    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
    {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .to_lowercase()
                .contains("prefer-dark");
        }
    }
    true
}

fn is_thai(ui: &AppWindow) -> bool {
    I18n::get(ui).get_thai()
}

fn set_status(ui: &AppWindow, msg: impl Into<String>, is_error: bool) {
    ui.set_status_is_error(is_error);
    ui.set_status_message(msg.into().into());
}

fn specs_to_chips(
    specs: &[FilterChipSpec],
    active_id: &str,
    is_repo: bool,
    thai: bool,
) -> ModelRc<FilterChipItem> {
    let items: Vec<FilterChipItem> = specs
        .iter()
        .map(|s| {
            let label = if s.id == "all" {
                match (is_repo, thai) {
                    (false, true) => "ทั้งหมด".to_string(),
                    (false, false) => "All".to_string(),
                    (true, true) => "ทุกโฟลเดอร์".to_string(),
                    (true, false) => "All Folders".to_string(),
                }
            } else {
                s.label.clone()
            };
            FilterChipItem {
                id: s.id.clone().into(),
                label: label.into(),
                count: s.count as i32,
                active: s.id == active_id,
            }
        })
        .collect();
    ModelRc::new(VecModel::from(items))
}

fn load_folder_into_pack(ui: &AppWindow, state: &mut AppState, folder: PathBuf) {
    match scan_env_files(&folder, false) {
        Ok(entries) => {
            let count = entries.len();
            state.pack_unchecked_paths.clear();
            state.pack_checked = vec![true; count];
            state.pack_fingerprint =
                compute_pack_tree_fingerprint(&folder, false).unwrap_or_default();
            state.pack_dir_missing = false;
            state.all_pack_entries = entries;
            state.source_dir = Some(folder.clone());

            let proj_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "project".to_string());
            ui.set_source_dir_text(clean_display_path(&folder).into());
            ui.set_output_zip_name(format!("{}-envs", proj_name).into());
            ui.set_search_query("".into());
            ui.set_repo_dropdown_search("".into());
            ui.set_open_pack_dropdown(0);
            ui.set_active_env_filter("all".into());
            ui.set_active_repo_filter("all".into());
            ui.set_selected_pack_index(0);
            refresh_pack_model(ui, state);
            ui.set_active_screen(1);
            let msg = if is_thai(ui) {
                format!("โหลดไฟล์ .env แล้ว {} ไฟล์", count)
            } else {
                format!("Loaded {} .env files", count)
            };
            set_status(ui, msg, false);
        }
        Err(err) => set_status(ui, err, true),
    }
}

fn reconcile_pack_live(ui: &AppWindow, state: &mut AppState) -> bool {
    let Some(ref src) = state.source_dir.clone() else {
        return false;
    };

    match compute_pack_tree_fingerprint(src, false) {
        Ok(new_fp) => {
            if !state.pack_dir_missing && new_fp == state.pack_fingerprint {
                return false;
            }
            let prev_selected = {
                let row = ui.get_selected_pack_index();
                if row >= 0 {
                    state
                        .visible_indices
                        .get(row as usize)
                        .and_then(|&idx| state.all_pack_entries.get(idx))
                        .map(|e| e.relative_path.clone())
                } else {
                    None
                }
            };

            let Ok(entries) = scan_env_files(src, false) else {
                return false;
            };
            state.pack_dir_missing = false;
            state.pack_fingerprint = new_fp;
            state.pack_checked = entries
                .iter()
                .map(|e| !state.pack_unchecked_paths.contains(&e.relative_path))
                .collect();
            state.all_pack_entries = entries;
            refresh_pack_model_preserving(ui, state, prev_selected.as_deref());
            true
        }
        Err(_) => {
            if !state.pack_dir_missing {
                state.pack_dir_missing = true;
                state.pack_fingerprint.clear();
                state.all_pack_entries.clear();
                state.pack_checked.clear();
                refresh_pack_model_preserving(ui, state, None);
                let msg = if is_thai(ui) {
                    "ไม่พบโฟลเดอร์ต้นทาง กำลังรอโฟลเดอร์กลับมา..."
                } else {
                    "Source folder missing. Waiting for folder..."
                };
                set_status(ui, msg, true);
                return true;
            }
            false
        }
    }
}

fn inspect_and_apply_restore(
    ui: &AppWindow,
    state: &mut AppState,
    zip_path: PathBuf,
    explicit_target: Option<PathBuf>,
    password: Option<&str>,
) {
    let initial_target = explicit_target
        .clone()
        .or_else(|| state.restore_target_dir.clone())
        .or_else(|| zip_path.parent().map(|p| p.to_path_buf()));

    match inspect_zip_for_restore_with_password(&zip_path, initial_target.as_deref(), password) {
        Ok(res) => {
            let mut entries = res.entries;
            let mut count = entries.len();
            // Auto-match subfolder only if user has NOT explicitly chosen/set a target folder yet.
            let final_target = if explicit_target.is_none() && state.restore_target_dir.is_none() {
                if let (Some(mf), Some(parent)) = (&res.manifest, zip_path.parent()) {
                    let candidate = parent.join(&mf.project_name);
                    if candidate.is_dir() {
                        Some(candidate)
                    } else {
                        initial_target
                    }
                } else {
                    initial_target
                }
            } else {
                initial_target
            };

            let final_entries = if !res.password_required {
                if let Some(ref t) = final_target {
                    match inspect_zip_for_restore_with_password(&zip_path, Some(t), password) {
                        Ok(updated) => {
                            count = updated.entries.len();
                            updated.entries
                        }
                        Err(_) => entries,
                    }
                } else {
                    entries
                }
            } else {
                std::mem::take(&mut entries)
            };

            let rel_paths: Vec<String> = final_entries
                .iter()
                .map(|e| e.relative_path.clone())
                .collect();
            state.restore_custom_unchecked.clear();
            state.restore_checked = vec![true; count];
            state.restore_entries = final_entries;
            state.restore_zip_path = Some(zip_path.clone());
            state.restore_target_dir = final_target.clone();
            state.restore_zip_missing = false;
            state.restore_locked = res.password_required;
            state.restore_password = if !res.password_required {
                password.filter(|p| !p.is_empty()).map(|p| p.to_string())
            } else {
                None
            };
            state.restore_fingerprint = Some(compute_restore_fingerprint(
                &zip_path,
                final_target.as_deref(),
                &rel_paths,
            ));

            ui.set_restore_zip_missing(false);
            ui.set_restore_zip_encrypted(res.is_encrypted);
            ui.set_restore_zip_locked(res.password_required);
            ui.set_restore_zip_wrong_password(res.wrong_password);
            if password.is_none() {
                ui.set_restore_password("".into());
            }
            ui.set_restore_zip_text(
                zip_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_restore_zip_full_path(clean_display_path(&zip_path).into());
            ui.set_restore_zip_dir(clean_parent_dir(&zip_path).into());
            ui.set_restore_target_text(
                final_target
                    .as_deref()
                    .map(clean_display_path)
                    .unwrap_or_default()
                    .into(),
            );
            ui.set_restore_select_mode(1);
            ui.set_selected_restore_index(0);
            refresh_restore_model(ui, state);
            ui.set_active_screen(3);
            let msg = if res.wrong_password {
                if is_thai(ui) {
                    "รหัสผ่านไม่ถูกต้อง กรุณาลองใหม่".to_string()
                } else {
                    "Incorrect passphrase. Please try again.".to_string()
                }
            } else if res.password_required {
                if is_thai(ui) {
                    format!(
                        "เปิด {} แล้ว ({} ไฟล์, เข้ารหัส AES-256)",
                        ui.get_restore_zip_text(),
                        count
                    )
                } else {
                    format!(
                        "Opened {} ({} files, AES-256 locked)",
                        ui.get_restore_zip_text(),
                        count
                    )
                }
            } else if is_thai(ui) {
                format!("เปิดไฟล์ {} แล้ว ({} ไฟล์)", ui.get_restore_zip_text(), count)
            } else {
                format!("Opened {} ({} files)", ui.get_restore_zip_text(), count)
            };
            set_status(ui, msg, res.wrong_password);
        }
        Err(err) => set_status(ui, err, true),
    }
}

fn reconcile_restore_live(ui: &AppWindow, state: &mut AppState) -> bool {
    let Some(ref zip_path) = state.restore_zip_path.clone() else {
        return false;
    };
    let rel_paths: Vec<String> = state
        .restore_entries
        .iter()
        .map(|e| e.relative_path.clone())
        .collect();
    let new_fp =
        compute_restore_fingerprint(zip_path, state.restore_target_dir.as_deref(), &rel_paths);
    if state.restore_fingerprint.as_ref() == Some(&new_fp) {
        return false;
    }

    let zip_exists = new_fp.0 .0;
    state.restore_fingerprint = Some(new_fp);

    if !zip_exists {
        if !state.restore_zip_missing {
            state.restore_zip_missing = true;
            ui.set_restore_zip_missing(true);
            let msg = if is_thai(ui) {
                "ไม่พบไฟล์ .zip ต้นทาง กำลังรอไฟล์กลับมา..."
            } else {
                "Archive file missing. Waiting for file..."
            };
            set_status(ui, msg, true);
            return true;
        }
        return false;
    }

    let prev_selected = {
        let row = ui.get_selected_restore_index();
        if row >= 0 {
            state
                .restore_entries
                .get(row as usize)
                .map(|e| e.relative_path.clone())
        } else {
            None
        }
    };

    let Ok(res) = inspect_zip_for_restore_with_password(
        zip_path,
        state.restore_target_dir.as_deref(),
        state.restore_password.as_deref(),
    ) else {
        return false;
    };
    let updated_entries = res.entries;

    let updated_rel_paths: Vec<String> = updated_entries
        .iter()
        .map(|e| e.relative_path.clone())
        .collect();
    state.restore_fingerprint = Some(compute_restore_fingerprint(
        zip_path,
        state.restore_target_dir.as_deref(),
        &updated_rel_paths,
    ));

    let was_missing = state.restore_zip_missing;
    state.restore_zip_missing = false;
    state.restore_locked = res.password_required;
    ui.set_restore_zip_missing(false);
    ui.set_restore_zip_encrypted(res.is_encrypted);
    ui.set_restore_zip_locked(res.password_required);
    ui.set_restore_zip_wrong_password(res.wrong_password);

    let mode = ui.get_restore_select_mode();
    state.restore_checked = updated_entries
        .iter()
        .map(|e| match mode {
            1 => true,
            2 => !e.exists,
            3 => e.exists,
            4 => false,
            _ => !state.restore_custom_unchecked.contains(&e.relative_path),
        })
        .collect();
    state.restore_entries = updated_entries;

    if let Some(ref prev) = prev_selected {
        if let Some(pos) = state
            .restore_entries
            .iter()
            .position(|e| &e.relative_path == prev)
        {
            ui.set_selected_restore_index(pos as i32);
        }
    }
    refresh_restore_model(ui, state);

    if was_missing {
        let msg = if is_thai(ui) {
            "โหลดไฟล์ .zip กลับคืนมาแล้ว"
        } else {
            "Archive reloaded"
        };
        set_status(ui, msg, false);
    }
    true
}

fn load_zip_into_restore(ui: &AppWindow, state: &mut AppState, zip_path: PathBuf) {
    let existing = state.restore_target_dir.clone();
    inspect_and_apply_restore(ui, state, zip_path, existing, None);
}

fn set_restore_target_folder(ui: &AppWindow, state: &mut AppState, target: PathBuf) {
    let display = clean_display_path(&target);
    state.restore_target_dir = Some(target.clone());
    ui.set_restore_target_text(display.clone().into());

    if let Some(zip_path) = state.restore_zip_path.clone() {
        let existing_pw = state.restore_password.clone();
        inspect_and_apply_restore(ui, state, zip_path, Some(target), existing_pw.as_deref());
        if !state.restore_locked {
            let msg = if is_thai(ui) {
                format!("เปลี่ยนโฟลเดอร์ปลายทาง: {}", display)
            } else {
                format!("Restore target updated: {}", display)
            };
            set_status(ui, msg, false);
        }
    } else {
        let rel_paths: Vec<String> = state
            .restore_entries
            .iter()
            .map(|e| e.relative_path.clone())
            .collect();
        state.restore_fingerprint = state
            .restore_zip_path
            .as_deref()
            .map(|zp| compute_restore_fingerprint(zp, Some(&target), &rel_paths));
        ui.set_active_screen(3);
        let msg = if is_thai(ui) {
            format!("เลือกปลายทาง {} แล้ว กรุณาลากหรือเปิดไฟล์ .zip", display)
        } else {
            format!("Target set to {}. Open or drop a .zip archive.", display)
        };
        set_status(ui, msg, false);
    }
}

fn refresh_repo_dropdown_list(ui: &AppWindow) {
    let query = ui
        .get_repo_dropdown_search()
        .to_string()
        .trim()
        .to_ascii_lowercase();
    let all_chips = ui.get_pack_repo_chips();
    let mut filtered = Vec::new();
    for i in 0..all_chips.row_count() {
        if let Some(chip) = all_chips.row_data(i) {
            if query.is_empty()
                || chip.id == "all"
                || chip.label.to_string().to_ascii_lowercase().contains(&query)
            {
                filtered.push(chip);
            }
        }
    }
    ui.set_pack_repo_dropdown_items(ModelRc::new(VecModel::from(filtered)));
}

fn refresh_pack_model(ui: &AppWindow, state: &mut AppState) {
    refresh_pack_model_preserving(ui, state, None);
}

fn refresh_pack_model_preserving(
    ui: &AppWindow,
    state: &mut AppState,
    preserve_rel_path: Option<&str>,
) {
    let query = ui.get_search_query().to_string().to_ascii_lowercase();
    let hide_example = ui.get_hide_example();
    let (env_specs, repo_specs) = build_pack_filter_chips(&state.all_pack_entries, hide_example);

    let mut active_env = ui.get_active_env_filter().to_string();
    if !env_specs.iter().any(|c| c.id == active_env) {
        active_env = "all".to_string();
        ui.set_active_env_filter("all".into());
    }
    let mut active_repo = ui.get_active_repo_filter().to_string();
    if !repo_specs.iter().any(|c| c.id == active_repo) {
        active_repo = "all".to_string();
        ui.set_active_repo_filter("all".into());
    }

    let thai = is_thai(ui);
    let env_count = env_specs
        .iter()
        .find(|c| c.id == active_env)
        .map(|c| c.count)
        .unwrap_or(0);
    let env_label = if active_env == "all" {
        if thai {
            format!("ประเภท: ทั้งหมด ({})", env_count)
        } else {
            format!("Env: All ({})", env_count)
        }
    } else if thai {
        format!(
            "ประเภท: {} ({})",
            format_env_tag_label(&active_env),
            env_count
        )
    } else {
        format!("Env: {} ({})", format_env_tag_label(&active_env), env_count)
    };
    ui.set_env_dropdown_label(env_label.into());

    let repo_label = if active_repo == "all" {
        let n = repo_specs.len().saturating_sub(1);
        if thai {
            format!("โฟลเดอร์: ทั้งหมด ({})", n)
        } else {
            format!("Folder: All ({})", n)
        }
    } else {
        let rc = repo_specs
            .iter()
            .find(|c| c.id == active_repo)
            .map(|c| c.count)
            .unwrap_or(0);
        if thai {
            format!("โฟลเดอร์: {} ({})", active_repo, rc)
        } else {
            format!("Folder: {} ({})", active_repo, rc)
        }
    };
    ui.set_repo_dropdown_label(repo_label.into());

    ui.set_pack_env_chips(specs_to_chips(&env_specs, &active_env, false, thai));
    ui.set_pack_repo_chips(specs_to_chips(&repo_specs, &active_repo, true, thai));
    refresh_repo_dropdown_list(ui);

    state.visible_indices.clear();
    let mut items = Vec::new();
    let mut selected_count = 0usize;

    for (idx, entry) in state.all_pack_entries.iter().enumerate() {
        if hide_example && entry.env_tag == "example" {
            continue;
        }
        if active_env != "all" && entry.env_tag != active_env {
            continue;
        }
        if active_repo != "all" && entry.repo_group != active_repo {
            continue;
        }
        let query_trim = query.trim();
        let path_match = query_trim.is_empty()
            || entry
                .relative_path
                .to_ascii_lowercase()
                .contains(query_trim);
        let key_match = if query_trim.is_empty() {
            None
        } else {
            find_matching_key(&entry.env_keys, query_trim)
        };
        if !path_match && key_match.is_none() {
            continue;
        }
        let matched_key = if !path_match {
            key_match.unwrap_or("")
        } else {
            ""
        };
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
            full_path: clean_display_path(&entry.full_path).into(),
            dir_path: clean_parent_dir(&entry.full_path).into(),
            matched_key: matched_key.into(),
            checked,
        });
    }

    let total_visible = items.len();
    let preserved_row = preserve_rel_path.and_then(|rel| {
        state.visible_indices.iter().position(|&idx| {
            state
                .all_pack_entries
                .get(idx)
                .is_some_and(|e| e.relative_path == rel)
        })
    });
    ui.set_pack_items(ModelRc::new(VecModel::from(items)));
    ui.set_pack_selected_count(selected_count as i32);
    let summary = if thai {
        format!("เลือก {} จาก {} ไฟล์", selected_count, total_visible)
    } else {
        format!("{} of {} files selected", selected_count, total_visible)
    };
    ui.set_pack_summary_text(summary.into());

    if total_visible > 0 {
        let target_row = if let Some(r) = preserved_row {
            r
        } else {
            let cur = ui.get_selected_pack_index();
            if cur >= 0 && (cur as usize) < total_visible {
                cur as usize
            } else {
                0
            }
        };
        ui.set_selected_pack_index(target_row as i32);
        update_peek(ui, state, target_row);
    } else {
        ui.set_selected_pack_index(-1);
        ui.set_peek_filename(
            if thai {
                "ไม่พบไฟล์ที่ตรงกัน"
            } else {
                "No matching files"
            }
            .into(),
        );
        ui.set_peek_full_path("".into());
        ui.set_peek_dir_path("".into());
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
    ui.set_peek_full_path(clean_display_path(&entry.full_path).into());
    ui.set_peek_dir_path(clean_parent_dir(&entry.full_path).into());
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
        let (full_target_path, dir_target_path) = if let Some(base) = &state.restore_target_dir {
            let mut dest = base.clone();
            for seg in entry.relative_path.split('/') {
                dest.push(seg);
            }
            (clean_display_path(&dest), clean_parent_dir(&dest))
        } else {
            (String::new(), String::new())
        };

        items.push(RestoreItem {
            relative_path: entry.relative_path.clone().into(),
            full_target_path: full_target_path.into(),
            dir_target_path: dir_target_path.into(),
            exists: entry.exists,
            checked,
        });
    }

    let thai = is_thai(ui);
    ui.set_restore_items(ModelRc::new(VecModel::from(items)));
    ui.set_restore_selected_count(selected_count as i32);
    ui.set_restore_new_count(new_count as i32);
    ui.set_restore_conflict_count(conflict_count as i32);
    let r_summary = if thai {
        format!("ใหม่ {} / ซ้ำ {}", new_count, conflict_count)
    } else {
        format!("{} new, {} existing", new_count, conflict_count)
    };
    ui.set_restore_summary_text(r_summary.into());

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
        ui.set_diff_full_path("".into());
        ui.set_diff_dir_path("".into());
        ui.set_diff_summary_text("".into());
        ui.set_diff_items(ModelRc::new(VecModel::from(Vec::<DiffItem>::new())));
    }
}

fn update_diff_preview(ui: &AppWindow, state: &AppState, row: usize) {
    let Some(entry) = state.restore_entries.get(row) else {
        return;
    };
    ui.set_diff_filename(entry.relative_path.clone().into());
    if let Some(base) = &state.restore_target_dir {
        let mut dest = base.clone();
        for seg in entry.relative_path.split('/') {
            dest.push(seg);
        }
        ui.set_diff_full_path(clean_display_path(&dest).into());
        ui.set_diff_dir_path(clean_parent_dir(&dest).into());
    } else {
        ui.set_diff_full_path("".into());
        ui.set_diff_dir_path("".into());
    }

    let masked = ui.get_diff_mask_secrets();
    let only_changes = ui.get_diff_only_changes();
    let thai = is_thai(ui);

    let mut changed_n = 0usize;
    let mut added_n = 0usize;
    let mut removed_n = 0usize;
    for d in &entry.diff_lines {
        match d.kind {
            DiffKind::Changed => changed_n += 1,
            DiffKind::Added => added_n += 1,
            DiffKind::Removed => removed_n += 1,
            DiffKind::Unchanged => {}
        }
    }
    let mut parts = Vec::new();
    if changed_n > 0 {
        parts.push(if thai {
            format!("เปลี่ยน {}", changed_n)
        } else {
            format!("{} changed", changed_n)
        });
    }
    if added_n > 0 {
        parts.push(if thai {
            format!("เพิ่ม {}", added_n)
        } else {
            format!("{} added", added_n)
        });
    }
    if removed_n > 0 {
        parts.push(if thai {
            format!("หาย {}", removed_n)
        } else {
            format!("{} removed", removed_n)
        });
    }
    ui.set_diff_summary_text(parts.join(", ").into());

    let diffs: Vec<DiffItem> = entry
        .diff_lines
        .iter()
        .filter(|d| !only_changes || d.kind != DiffKind::Unchanged)
        .map(|d| {
            let row = format_diff_entry_i18n(d, masked, thai);
            DiffItem {
                key: row.key.into(),
                kind: match row.kind {
                    DiffKind::Added => "added",
                    DiffKind::Changed => "changed",
                    DiffKind::Removed => "removed",
                    DiffKind::Unchanged => "unchanged",
                }
                .into(),
                is_secret: row.is_secret,
                old_prefix: row.old_prefix.into(),
                old_diff: row.old_diff.into(),
                old_suffix: row.old_suffix.into(),
                new_prefix: row.new_prefix.into(),
                new_diff: row.new_diff.into(),
                new_suffix: row.new_suffix.into(),
                change_hint: row.change_hint.into(),
            }
        })
        .collect();
    ui.set_diff_items(ModelRc::new(VecModel::from(diffs)));
}

fn spawn_update_check(
    ui: &AppWindow,
    latest_slot: &Arc<Mutex<Option<UpdateInfo>>>,
    update_busy: &Arc<AtomicBool>,
    silent_on_error: bool,
) {
    if update_busy.swap(true, Ordering::AcqRel) {
        return;
    }
    ui.set_update_status(1);
    if !silent_on_error {
        ui.set_update_detail("".into());
    }

    let ui_weak = ui.as_weak();
    let slot = Arc::clone(latest_slot);
    let busy = Arc::clone(update_busy);

    std::thread::spawn(move || {
        let res = check_latest_release();
        let _ = slint::invoke_from_event_loop(move || {
            busy.store(false, Ordering::Release);
            let Some(ui) = ui_weak.upgrade() else { return };
            let thai = is_thai(&ui);
            match res {
                Ok(UpdateCheckOutcome::UpdateAvailable(info)) => {
                    let ver = info.latest_version.clone();
                    let detail = if info.asset_size > 0 {
                        format!("v{} ({})", ver, format_bytes(info.asset_size))
                    } else {
                        format!("v{}", ver)
                    };
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(info);
                    }
                    ui.set_update_latest_version(ver.clone().into());
                    ui.set_update_detail(detail.into());
                    ui.set_update_status(3);
                    if !silent_on_error {
                        let msg = if thai {
                            format!("พบเวอร์ชันใหม่ v{} พร้อมอัปเดตในตัวโปรแกรม", ver)
                        } else {
                            format!("Envori v{} is available for in-app update", ver)
                        };
                        set_status(&ui, msg, false);
                    }
                }
                Ok(UpdateCheckOutcome::UpToDate { current_version }) => {
                    if let Ok(mut guard) = slot.lock() {
                        *guard = None;
                    }
                    ui.set_update_latest_version("".into());
                    ui.set_update_detail(format!("v{}", current_version).into());
                    ui.set_update_status(2);
                    if !silent_on_error {
                        let msg = if thai {
                            format!("คุณใช้งานเวอร์ชันล่าสุดแล้ว (v{})", current_version)
                        } else {
                            format!("Envori is up to date (v{})", current_version)
                        };
                        set_status(&ui, msg, false);
                    }
                }
                Err(err) => {
                    if silent_on_error {
                        ui.set_update_status(0);
                        ui.set_update_detail("".into());
                    } else {
                        ui.set_update_status(5);
                        ui.set_update_detail(err.clone().into());
                        set_status(&ui, err, true);
                    }
                }
            }
        });
    });
}

fn spawn_install_update(ui: &AppWindow, info: UpdateInfo, update_busy: &Arc<AtomicBool>) {
    if update_busy.swap(true, Ordering::AcqRel) {
        return;
    }
    let thai = is_thai(ui);
    ui.set_update_status(4);
    ui.set_update_detail(
        if thai {
            "กำลังดาวน์โหลดและตรวจ SHA-256..."
        } else {
            "Downloading & verifying SHA-256..."
        }
        .into(),
    );

    let ui_weak = ui.as_weak();
    let busy = Arc::clone(update_busy);

    std::thread::spawn(move || {
        let mut last_reported: u64 = 0;
        let prog_weak = ui_weak.clone();
        let res = download_and_apply_update(&info, |dl, total| {
            if dl.saturating_sub(last_reported) < 256 * 1024 && (total == 0 || dl < total) {
                return;
            }
            last_reported = dl;
            let pw = prog_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = pw.upgrade() else { return };
                let label = if total > 0 && dl >= total {
                    if is_thai(&ui) {
                        "กำลังตรวจสอบ SHA-256 และสลับไฟล์...".to_string()
                    } else {
                        "Verifying SHA-256 & applying...".to_string()
                    }
                } else if total > 0 {
                    format!("{} / {}", format_bytes(dl), format_bytes(total))
                } else {
                    format_bytes(dl)
                };
                ui.set_update_detail(label.into());
            });
        });

        let target_ver = info.latest_version.clone();
        let _ = slint::invoke_from_event_loop(move || {
            busy.store(false, Ordering::Release);
            let Some(ui) = ui_weak.upgrade() else { return };
            match res {
                Ok(UpdateApplyOutcome::RelaunchReady { executable }) => {
                    if let Err(err) = relaunch_and_exit(&executable) {
                        ui.set_update_status(5);
                        ui.set_update_detail(err.clone().into());
                        set_status(&ui, err, true);
                    } else {
                        let _ = target_ver;
                        let _ = slint::quit_event_loop();
                    }
                }
                Ok(UpdateApplyOutcome::DeferredHelperSpawned) => {
                    let _ = slint::quit_event_loop();
                }
                Err(err) => {
                    ui.set_update_status(5);
                    ui.set_update_detail(err.clone().into());
                    set_status(&ui, err, true);
                }
            }
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    cleanup_stale_update_artifacts();

    if std::env::args().any(|a| a == "--software") && std::env::var_os("SLINT_BACKEND").is_none() {
        std::env::set_var("SLINT_BACKEND", "winit-software");
    } else if std::env::var_os("SLINT_BACKEND").is_none() {
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .select()?;
    }

    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::default()));
    let update_busy = Arc::new(AtomicBool::new(false));
    let latest_update: Arc<Mutex<Option<UpdateInfo>>> = Arc::new(Mutex::new(None));
    let watcher_dirty = Arc::new(AtomicBool::new(false));
    let watcher_wake = Arc::new(AtomicBool::new(false));
    let live_watcher = Rc::new(RefCell::new(LiveWatcher::new(
        Arc::clone(&watcher_dirty),
        Arc::clone(&watcher_wake),
        ui.as_weak(),
    )));

    // Detect Windows System Theme on startup and sync bundled metadata
    Theme::get(&ui).set_dark_mode(is_system_dark_mode());
    {
        let i18n = I18n::get(&ui);
        i18n.set_app_version(current_app_version().into());
        i18n.set_macos(cfg!(target_os = "macos"));
        i18n.set_linux(cfg!(all(unix, not(target_os = "macos"))));
    }

    if !std::env::args().any(|a| a == "--no-update-check") {
        let ui_weak_upd = ui.as_weak();
        let slot_upd = Arc::clone(&latest_update);
        let busy_upd = Arc::clone(&update_busy);
        Timer::single_shot(Duration::from_millis(1800), move || {
            if let Some(ui) = ui_weak_upd.upgrade() {
                spawn_update_check(&ui, &slot_upd, &busy_upd, true);
            }
        });
    }

    // Optional CLI startup path: `envori.exe <folder-or-zip>`
    if let Some(startup_arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) {
        let p = PathBuf::from(&startup_arg);
        let mut st = state.borrow_mut();
        if p.is_dir() {
            load_folder_into_pack(&ui, &mut st, p);
        } else if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            load_zip_into_restore(&ui, &mut st, p);
        }
        live_watcher.borrow_mut().sync_targets(&st);
    }

    // Real-time background event coalescer + safety-net reconcile timer
    let live_timer = Timer::default();
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        let dirty = Arc::clone(&watcher_dirty);
        let wake = Arc::clone(&watcher_wake);
        let tick_counter = Rc::new(std::cell::Cell::new(0u8));

        live_timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            wake.store(false, Ordering::Release);
            let tick = tick_counter.get().wrapping_add(1) % 4;
            tick_counter.set(tick);
            let os_dirty = dirty.swap(false, Ordering::AcqRel);
            if !os_dirty && tick != 0 {
                return;
            }
            if let Ok(mut st) = state.try_borrow_mut() {
                let mut changed = false;
                if st.source_dir.is_some() {
                    changed |= reconcile_pack_live(&ui, &mut st);
                }
                if st.restore_zip_path.is_some() {
                    changed |= reconcile_restore_live(&ui, &mut st);
                }
                if changed || tick == 0 {
                    if let Ok(mut lw) = live_watcher.try_borrow_mut() {
                        lw.sync_targets(&st);
                    }
                }
            }
        });
    }

    // Context-aware OS Native Drag-and-Drop via winit window events
    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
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
                        let on_restore = ui.get_active_screen() == 3;
                        let mut st = state.borrow_mut();
                        if path.is_dir() {
                            if on_restore {
                                set_restore_target_folder(&ui, &mut st, path.clone());
                            } else {
                                load_folder_into_pack(&ui, &mut st, path.clone());
                            }
                            live_watcher.borrow_mut().sync_targets(&st);
                        } else if path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                        {
                            load_zip_into_restore(&ui, &mut st, path.clone());
                            live_watcher.borrow_mut().sync_targets(&st);
                        } else {
                            let msg = if is_thai(&ui) {
                                "กรุณาวางโฟลเดอร์โปรเจกต์หรือไฟล์ .zip"
                            } else {
                                "Drop a project folder or .zip archive"
                            };
                            set_status(&ui, msg, true);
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
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_choose_folder(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let mut st = state.borrow_mut();
                load_folder_into_pack(&ui, &mut st, folder);
                live_watcher.borrow_mut().sync_targets(&st);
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
        ui.on_select_env_filter(move |tag| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let next = tag.to_string();
            let cur = ui.get_active_env_filter().to_string();
            let resolved = if next != "all" && cur == next {
                "all".to_string()
            } else {
                next
            };
            ui.set_active_env_filter(resolved.into());
            ui.set_selected_pack_index(0);
            let mut st = state.borrow_mut();
            refresh_pack_model(&ui, &mut st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_repo_filter(move |repo| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let next = repo.to_string();
            let cur = ui.get_active_repo_filter().to_string();
            let resolved = if next != "all" && cur == next {
                "all".to_string()
            } else {
                next
            };
            ui.set_active_repo_filter(resolved.into());
            ui.set_selected_pack_index(0);
            let mut st = state.borrow_mut();
            refresh_pack_model(&ui, &mut st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_repo_dropdown_search_changed(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            refresh_repo_dropdown_list(&ui);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_reset_pack_filters(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_search_query("".into());
            ui.set_repo_dropdown_search("".into());
            ui.set_open_pack_dropdown(0);
            ui.set_hide_example(false);
            ui.set_active_env_filter("all".into());
            ui.set_active_repo_filter("all".into());
            ui.set_selected_pack_index(0);
            let mut st = state.borrow_mut();
            refresh_pack_model(&ui, &mut st);
            let msg = if is_thai(&ui) {
                "ล้างตัวกรองทั้งหมดแล้ว"
            } else {
                "Filters cleared"
            };
            set_status(&ui, msg, false);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_toggle_pack_item(move |row| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if let Some(&entry_idx) = st.visible_indices.get(row as usize) {
                let mut now_checked = true;
                if let Some(flag) = st.pack_checked.get_mut(entry_idx) {
                    *flag = !*flag;
                    now_checked = *flag;
                }
                if let Some(rel) = st
                    .all_pack_entries
                    .get(entry_idx)
                    .map(|e| e.relative_path.clone())
                {
                    if now_checked {
                        st.pack_unchecked_paths.remove(&rel);
                    } else {
                        st.pack_unchecked_paths.insert(rel);
                    }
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
            let vis_len = indices.len();
            for idx in indices {
                if let Some(flag) = st.pack_checked.get_mut(idx) {
                    *flag = val;
                }
                if let Some(rel) = st
                    .all_pack_entries
                    .get(idx)
                    .map(|e| e.relative_path.clone())
                {
                    if val {
                        st.pack_unchecked_paths.remove(&rel);
                    } else {
                        st.pack_unchecked_paths.insert(rel);
                    }
                }
            }
            refresh_pack_model(&ui, &mut st);
            let thai = is_thai(&ui);
            let msg = match (val, thai) {
                (true, true) => format!("เลือกแล้ว {} ไฟล์", vis_len),
                (true, false) => format!("Selected {} visible files", vis_len),
                (false, true) => "ล้างรายการที่เลือกแล้ว".to_string(),
                (false, false) => "Selection cleared".to_string(),
            };
            set_status(&ui, msg, false);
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
        ui.on_toggle_diff_mask(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_diff_mask_secrets(!ui.get_diff_mask_secrets());
            let st = state.borrow();
            let row = ui.get_selected_restore_index();
            if row >= 0 {
                update_diff_preview(&ui, &st, row as usize);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_toggle_diff_only_changes(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            ui.set_diff_only_changes(!ui.get_diff_only_changes());
            let st = state.borrow();
            let row = ui.get_selected_restore_index();
            if row >= 0 {
                update_diff_preview(&ui, &st, row as usize);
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
            let passphrase = ui.get_pack_password().to_string();
            let encrypted = !passphrase.is_empty();

            match pack_env_files_with_options(&src, &selected, &output_zip, Some(&passphrase)) {
                Ok(manifest) => {
                    let size = std::fs::metadata(&output_zip).map(|m| m.len()).unwrap_or(0);
                    let tree = build_tree_lines(&selected, &manifest.project_name).join("\n");
                    let clean_zip = clean_display_path(&output_zip);
                    let clean_dir = clean_parent_dir(&output_zip);
                    st.last_zip_path = Some(output_zip);
                    ui.set_last_zip_path(clean_zip.clone().into());
                    ui.set_last_zip_dir(clean_dir.into());
                    ui.set_last_zip_encrypted(encrypted);
                    ui.set_last_zip_summary(
                        if is_thai(&ui) {
                            format!(
                                "{} ({} ไฟล์, {})",
                                file_name,
                                manifest.total_files,
                                format_bytes(size)
                            )
                        } else {
                            format!(
                                "{} ({} files, {})",
                                file_name,
                                manifest.total_files,
                                format_bytes(size)
                            )
                        }
                        .into(),
                    );
                    ui.set_last_tree_preview(tree.into());
                    ui.set_active_screen(2);
                    let thai = is_thai(&ui);
                    let status = if thai {
                        if encrypted {
                            format!("บันทึกไฟล์เข้ารหัส AES-256 แล้ว {}", clean_zip)
                        } else {
                            format!("บันทึกแล้ว {}", clean_zip)
                        }
                    } else if encrypted {
                        format!("Saved AES-256 encrypted archive {}", clean_zip)
                    } else {
                        format!("Saved {}", clean_zip)
                    };
                    set_status(&ui, status, false);
                    if ui.get_os_notifications_enabled() {
                        if thai {
                            send_os_notification(
                                "สร้างแพ็กเกจสำเร็จ",
                                &format!("แพ็ก {} ไฟล์ลงใน {} แล้ว", manifest.total_files, file_name),
                            );
                        } else {
                            send_os_notification(
                                "Package created",
                                &format!(
                                    "Packed {} files into {}",
                                    manifest.total_files, file_name
                                ),
                            );
                        }
                    }
                }
                Err(err) => set_status(&ui, err, true),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_copy_zip_file(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            let thai = is_thai(&ui);
            let Some(zip_path) = &st.last_zip_path else {
                let msg = if thai {
                    "ยังไม่มีไฟล์ .zip สำหรับคัดลอก"
                } else {
                    "No archive file to copy."
                };
                set_status(&ui, msg, true);
                return;
            };
            match copy_file_to_clipboard(zip_path) {
                Ok(()) => {
                    let msg = if thai {
                        if cfg!(target_os = "macos") {
                            "คัดลอกไฟล์ .zip ลงคลิปบอร์ดแล้ว (กด Cmd+V เพื่อวาง)"
                        } else {
                            "คัดลอกไฟล์ .zip ลงคลิปบอร์ดแล้ว (กด Ctrl+V เพื่อวาง)"
                        }
                    } else if cfg!(target_os = "macos") {
                        "Copied archive file to clipboard (Cmd+V to paste)"
                    } else {
                        "Copied archive file to clipboard (Ctrl+V to paste)"
                    };
                    set_status(&ui, msg, false);
                }
                Err(err) => set_status(&ui, err, true),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_copy_text_path(move |text| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let raw = text.to_string();
            let thai = is_thai(&ui);
            match copy_text_to_clipboard(&raw) {
                Ok(()) => {
                    let banner = if raw.contains('\n') {
                        if thai {
                            format!("คัดลอกโครงสร้างโฟลเดอร์ ({} บรรทัด) แล้ว", raw.lines().count())
                        } else {
                            format!("Copied directory tree ({} lines)", raw.lines().count())
                        }
                    } else if thai {
                        format!("คัดลอกแล้ว: {}", raw)
                    } else {
                        format!("Copied: {}", raw)
                    };
                    set_status(&ui, banner, false);
                }
                Err(err) => set_status(&ui, err, true),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        ui.on_show_in_explorer(move |path_str| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let path = PathBuf::from(path_str.as_str());
            let thai = is_thai(&ui);
            match open_in_explorer(&path) {
                Ok(opened) => {
                    let msg = if thai {
                        format!("เปิดโฟลเดอร์แล้ว: {}", opened)
                    } else {
                        format!("Revealed: {}", opened)
                    };
                    set_status(&ui, msg, false);
                }
                Err(err) => set_status(&ui, err, true),
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_open_output_folder(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let st = state.borrow();
            let thai = is_thai(&ui);
            if let Some(zip_path) = &st.last_zip_path {
                match open_in_explorer(zip_path) {
                    Ok(opened) => {
                        let msg = if thai {
                            format!("เปิดโฟลเดอร์แล้ว: {}", opened)
                        } else {
                            format!("Revealed: {}", opened)
                        };
                        set_status(&ui, msg, false);
                    }
                    Err(err) => set_status(&ui, err, true),
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_open_zip(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(zip_path) = rfd::FileDialog::new()
                .add_filter("Zip Archive", &["zip"])
                .pick_file()
            {
                let mut st = state.borrow_mut();
                load_zip_into_restore(&ui, &mut st, zip_path);
                live_watcher.borrow_mut().sync_targets(&st);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_change_restore_target(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            if let Some(target) = rfd::FileDialog::new().pick_folder() {
                let mut st = state.borrow_mut();
                set_restore_target_folder(&ui, &mut st, target);
                live_watcher.borrow_mut().sync_targets(&st);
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
            st.restore_custom_unchecked = st
                .restore_entries
                .iter()
                .zip(st.restore_checked.iter())
                .filter(|(_, checked)| !**checked)
                .map(|(e, _)| e.relative_path.clone())
                .collect();
            ui.set_restore_select_mode(0);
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
            let total = st.restore_checked.len();
            ui.set_restore_select_mode(if val { 1 } else { 4 });
            refresh_restore_model(&ui, &st);
            let thai = is_thai(&ui);
            let msg = match (val, thai) {
                (true, true) => format!("เลือกทั้ง {} ไฟล์สำหรับคืนค่า", total),
                (true, false) => format!("Selected all {} files for restore", total),
                (false, true) => "ล้างการเลือกรายการคืนค่าแล้ว".to_string(),
                (false, false) => "Restore selection cleared".to_string(),
            };
            set_status(&ui, msg, false);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_new_only_restore(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let flags: Vec<bool> = st.restore_entries.iter().map(|e| !e.exists).collect();
            let new_count = flags.iter().filter(|&&b| b).count();
            let conflict_count = st.restore_entries.len().saturating_sub(new_count);
            st.restore_checked = flags;
            ui.set_restore_select_mode(2);
            refresh_restore_model(&ui, &st);
            let thai = is_thai(&ui);
            let msg = if new_count > 0 {
                if thai {
                    format!(
                        "เลือกเฉพาะไฟล์ใหม่ {} ไฟล์ (ข้ามไฟล์ซ้ำ {})",
                        new_count, conflict_count
                    )
                } else {
                    format!(
                        "Selected {} new files (skipping {} existing)",
                        new_count, conflict_count
                    )
                }
            } else if thai {
                format!("ไม่มีไฟล์ใหม่ (ไฟล์ทั้ง {} รายการมีอยู่แล้ว)", conflict_count)
            } else {
                format!("All {} files already exist at target", conflict_count)
            };
            set_status(&ui, msg, new_count == 0);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_select_conflicts_restore(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let flags: Vec<bool> = st.restore_entries.iter().map(|e| e.exists).collect();
            let conflict_count = flags.iter().filter(|&&b| b).count();
            st.restore_checked = flags;
            ui.set_restore_select_mode(3);
            refresh_restore_model(&ui, &st);
            let thai = is_thai(&ui);
            let msg = if conflict_count > 0 {
                if thai {
                    format!("เลือกไฟล์ที่มีอยู่แล้ว {} ไฟล์", conflict_count)
                } else {
                    format!("Selected {} existing files", conflict_count)
                }
            } else if thai {
                "ไม่พบไฟล์ซ้ำที่โฟลเดอร์ปลายทาง".to_string()
            } else {
                "No existing files at target folder".to_string()
            };
            set_status(&ui, msg, conflict_count == 0);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_unlock_restore_zip(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let Some(zip_path) = st.restore_zip_path.clone() else {
                return;
            };
            let pw = ui.get_restore_password().to_string();
            let target = st.restore_target_dir.clone();
            inspect_and_apply_restore(&ui, &mut st, zip_path, target, Some(&pw));
            live_watcher.borrow_mut().sync_targets(&st);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_run_restore(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            let thai = is_thai(&ui);
            let Some(zip_path) = st.restore_zip_path.clone() else {
                let msg = if thai {
                    "กรุณาเลือกหรือลากไฟล์ .zip เข้ามาก่อน"
                } else {
                    "Choose or drop a .zip archive first."
                };
                set_status(&ui, msg, true);
                return;
            };
            if st.restore_locked {
                let msg = if thai {
                    "กรุณาปลดล็อกไฟล์ .zip ด้วยรหัสผ่านก่อนคืนค่า"
                } else {
                    "Unlock the AES-256 archive with its passphrase first."
                };
                set_status(&ui, msg, true);
                return;
            }
            let Some(target) = st.restore_target_dir.clone() else {
                let msg = if thai {
                    "กรุณาเลือกโฟลเดอร์ปลายทางก่อน"
                } else {
                    "Choose or drop a restore target folder first."
                };
                set_status(&ui, msg, true);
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
            let backup_before_overwrite = ui.get_backup_before_overwrite();
            match restore_env_files_with_options(
                &zip_path,
                &target,
                &selected,
                overwrite,
                st.restore_password.as_deref(),
                backup_before_overwrite,
            ) {
                Ok(outcome) => {
                    let count = outcome.restored_count;
                    let display = clean_display_path(&target);
                    reconcile_restore_live(&ui, &mut st);
                    live_watcher.borrow_mut().sync_targets(&st);
                    let backup_note = outcome
                        .backup_zip_path
                        .as_ref()
                        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
                    let msg = match (thai, backup_note) {
                        (true, Some(b)) => {
                            format!("คืนค่าแล้ว {} ไฟล์ ไปยัง {} (สำรองเดิมที่ {})", count, display, b)
                        }
                        (true, None) => format!("คืนค่าแล้ว {} ไฟล์ ไปยัง {}", count, display),
                        (false, Some(b)) => format!(
                            "Restored {} files into {} (backup saved: {})",
                            count, display, b
                        ),
                        (false, None) => format!("Restored {} files into {}", count, display),
                    };
                    set_status(&ui, msg.clone(), false);
                    if ui.get_os_notifications_enabled() {
                        let title = if thai {
                            "คืนค่าเสร็จสิ้น"
                        } else {
                            "Restore complete"
                        };
                        send_os_notification(title, &msg);
                    }
                }
                Err(err) => set_status(&ui, err, true),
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

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        ui.on_set_language(move |thai| {
            let Some(ui) = ui_weak.upgrade() else { return };
            I18n::get(&ui).set_thai(thai);
            let mut st = state.borrow_mut();
            refresh_pack_model(&ui, &mut st);
            refresh_restore_model(&ui, &st);
            set_status(
                &ui,
                if thai {
                    "เปลี่ยนเป็นภาษาไทยแล้ว"
                } else {
                    "Switched language to English"
                },
                false,
            );
        });
    }

    {
        let ui_weak = ui.as_weak();
        let state = Rc::clone(&state);
        let live_watcher = Rc::clone(&live_watcher);
        ui.on_manual_rescan(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            st.pack_fingerprint.clear();
            st.restore_fingerprint = None;
            reconcile_pack_live(&ui, &mut st);
            reconcile_restore_live(&ui, &mut st);
            live_watcher.borrow_mut().sync_targets(&st);
            set_status(
                &ui,
                if is_thai(&ui) {
                    "ซิงค์ข้อมูลล่าสุดเรียบร้อยแล้ว"
                } else {
                    "Workspace synced"
                },
                false,
            );
        });
    }

    {
        let ui_weak = ui.as_weak();
        let slot = Arc::clone(&latest_update);
        let busy = Arc::clone(&update_busy);
        ui.on_check_for_updates(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            spawn_update_check(&ui, &slot, &busy, false);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let slot = Arc::clone(&latest_update);
        let busy = Arc::clone(&update_busy);
        ui.on_install_update(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let maybe_info = slot.lock().ok().and_then(|g| g.clone());
            if let Some(info) = maybe_info {
                spawn_install_update(&ui, info, &busy);
            } else {
                spawn_update_check(&ui, &slot, &busy, false);
            }
        });
    }

    ui.run()
}
