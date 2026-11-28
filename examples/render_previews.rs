use envori::core::{
    build_pack_filter_chips, build_tree_lines, format_bytes, format_diff_entry,
    inspect_zip_for_restore, pack_env_files, parse_peek_lines, scan_env_files, DiffKind,
};
use envori::platform::{clean_display_path, clean_parent_dir};
use envori::{
    AppWindow, DiffItem, FilterChipItem, I18n, PackItem, PeekLineItem, RestoreItem, Theme,
};
use slint::{ComponentHandle, Global, ModelRc, VecModel};
use std::fs;
use std::path::Path;
use std::time::Duration;

fn save_snapshot(ui: &AppWindow, out_dir: &Path, name: &str) {
    let snap = ui.window().take_snapshot().expect("snapshot failed");
    let width = snap.width();
    let height = snap.height();
    let bytes = snap.as_bytes();
    let raw_path = out_dir.join(format!("{}_{}x{}.rgba", name, width, height));
    fs::write(&raw_path, bytes).expect("write rgba");
    println!("Saved snapshot: {}", raw_path.display());
}

fn load_pack_view(ui: &AppWindow, dir: &Path, zip_name: &str) -> (usize, Vec<String>) {
    let entries = scan_env_files(dir, false).expect("scan_env_files failed");
    let (env_specs, repo_specs) = build_pack_filter_chips(&entries, false);
    let total_env = env_specs.first().map(|c| c.count).unwrap_or(0);
    let total_repos = repo_specs.len().saturating_sub(1);
    ui.set_env_dropdown_label(format!("Env: All ({})", total_env).into());
    ui.set_repo_dropdown_label(format!("Repo: All ({})", total_repos).into());
    ui.set_pack_env_chips(ModelRc::new(VecModel::from(
        env_specs
            .into_iter()
            .map(|c| FilterChipItem {
                active: c.id == "all",
                id: c.id.into(),
                label: c.label.into(),
                count: c.count as i32,
            })
            .collect::<Vec<_>>(),
    )));
    let repo_items: Vec<FilterChipItem> = repo_specs
        .into_iter()
        .map(|c| FilterChipItem {
            active: c.id == "all",
            id: c.id.into(),
            label: c.label.into(),
            count: c.count as i32,
        })
        .collect();
    ui.set_pack_repo_chips(ModelRc::new(VecModel::from(repo_items.clone())));
    ui.set_pack_repo_dropdown_items(ModelRc::new(VecModel::from(repo_items)));

    let total_size: u64 = entries.iter().map(|e| e.size_bytes).sum();
    let items: Vec<PackItem> = entries
        .iter()
        .map(|e| PackItem {
            relative_path: e.relative_path.clone().into(),
            display_name: e.display_name.clone().into(),
            repo_group: e.repo_group.clone().into(),
            env_tag: e.env_tag.clone().into(),
            size_label: format_bytes(e.size_bytes).into(),
            full_path: clean_display_path(&e.full_path).into(),
            dir_path: clean_parent_dir(&e.full_path).into(),
            matched_key: "".into(),
            checked: true,
        })
        .collect();
    let count = items.len();
    let selected_paths: Vec<String> = entries.iter().map(|e| e.relative_path.clone()).collect();
    ui.set_source_dir_text(clean_display_path(dir).into());
    ui.set_output_zip_name(zip_name.into());
    ui.set_pack_items(ModelRc::new(VecModel::from(items)));
    ui.set_pack_selected_count(count as i32);
    ui.set_pack_summary_text(format!("{} of {} files selected", count, count).into());
    ui.set_selected_pack_index(0);
    if let Some(first) = entries.first() {
        ui.set_peek_filename(first.relative_path.clone().into());
        ui.set_peek_full_path(clean_display_path(&first.full_path).into());
        ui.set_peek_dir_path(clean_parent_dir(&first.full_path).into());
        let peek: Vec<PeekLineItem> = parse_peek_lines(&first.full_path, true)
            .into_iter()
            .map(|l| PeekLineItem {
                key: l.key.into(),
                value: l.value.into(),
                is_secret: l.is_secret,
                is_comment: l.is_comment,
            })
            .collect();
        ui.set_peek_lines(ModelRc::new(VecModel::from(peek)));
    }
    let root_label = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".to_string());
    let sample_zip = dir
        .parent()
        .unwrap_or(dir)
        .join(format!("{}.zip", zip_name));
    ui.set_last_zip_path(clean_display_path(&sample_zip).into());
    ui.set_last_zip_dir(clean_parent_dir(&sample_zip).into());
    ui.set_last_zip_summary(
        format!(
            "{}.zip ({} files, {})",
            zip_name,
            count,
            format_bytes(total_size)
        )
        .into(),
    );
    ui.set_last_tree_preview(
        build_tree_lines(&selected_paths, &root_label)
            .join("\n")
            .into(),
    );
    ui.set_status_message(format!("Loaded {} .env files", count).into());
    (count, selected_paths)
}

fn load_restore_view(ui: &AppWindow, zip_path: &Path, target_dir: &Path, masked: bool) {
    let (_m, rentries) = inspect_zip_for_restore(zip_path, Some(target_dir))
        .expect("inspect_zip_for_restore failed");
    let conflict_count = rentries.iter().filter(|e| e.exists).count();
    let new_count = rentries.len() - conflict_count;
    let ritems: Vec<RestoreItem> = rentries
        .iter()
        .map(|e| {
            let mut dest = target_dir.to_path_buf();
            for seg in e.relative_path.split('/') {
                dest.push(seg);
            }
            RestoreItem {
                relative_path: e.relative_path.clone().into(),
                full_target_path: clean_display_path(&dest).into(),
                dir_target_path: clean_parent_dir(&dest).into(),
                exists: e.exists,
                checked: true,
            }
        })
        .collect();
    let rcount = ritems.len();
    ui.set_restore_zip_text(
        zip_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
            .into(),
    );
    ui.set_restore_zip_full_path(clean_display_path(zip_path).into());
    ui.set_restore_zip_dir(clean_parent_dir(zip_path).into());
    ui.set_restore_target_text(clean_display_path(target_dir).into());
    ui.set_restore_items(ModelRc::new(VecModel::from(ritems)));
    ui.set_restore_select_mode(1);
    ui.set_restore_new_count(new_count as i32);
    ui.set_restore_conflict_count(conflict_count as i32);
    ui.set_restore_selected_count(rcount as i32);
    ui.set_restore_summary_text(format!("{} new, {} existing", new_count, conflict_count).into());
    ui.set_selected_restore_index(0);
    ui.set_diff_mask_secrets(masked);
    if let Some(first) = rentries.first() {
        ui.set_diff_filename(first.relative_path.clone().into());
        let mut dest = target_dir.to_path_buf();
        for seg in first.relative_path.split('/') {
            dest.push(seg);
        }
        ui.set_diff_full_path(clean_display_path(&dest).into());
        ui.set_diff_dir_path(clean_parent_dir(&dest).into());
        let mut ch = 0usize;
        let mut ad = 0usize;
        let mut rm = 0usize;
        for d in &first.diff_lines {
            match d.kind {
                DiffKind::Changed => ch += 1,
                DiffKind::Added => ad += 1,
                DiffKind::Removed => rm += 1,
                DiffKind::Unchanged => {}
            }
        }
        let mut parts = Vec::new();
        if ch > 0 {
            parts.push(format!("{} changed", ch));
        }
        if ad > 0 {
            parts.push(format!("{} added", ad));
        }
        if rm > 0 {
            parts.push(format!("{} removed", rm));
        }
        ui.set_diff_summary_text(parts.join(", ").into());

        let diffs: Vec<DiffItem> = first
            .diff_lines
            .iter()
            .map(|d| {
                let row = format_diff_entry(d, masked);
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
}

fn main() -> Result<(), slint::PlatformError> {
    std::env::set_var("SLINT_BACKEND", "winit-software");

    let out_dir = std::path::PathBuf::from(
        r"C:\Users\FOXTE\.gemini\antigravity\brain\2954e272-7d02-4f0b-8564-da53e4c4da51\scratch",
    );
    fs::create_dir_all(&out_dir).unwrap();

    let ui = AppWindow::new()?;
    Theme::get(&ui).set_dark_mode(true);
    ui.show()?;

    let ui_weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(250), move || {
        let Some(ui) = ui_weak.upgrade() else { return };

        // 1. Home Dark
        ui.set_active_screen(0);
        save_snapshot(&ui, &out_dir, "01_home_dark");

        // 2. Empty Restore Dropzone Dark
        ui.set_active_screen(3);
        save_snapshot(&ui, &out_dir, "02_restore_empty_dark");

        // 3. Load example-project -> Pack Dark (with Env + Repo filter chips)
        let example_dir = std::path::PathBuf::from(r"c:\Users\FOXTE\เดสก์ท็อป\example-project");
        let tmp_root = std::env::temp_dir().join("envori-preview-tmp");
        let _ = fs::remove_dir_all(&tmp_root);
        fs::create_dir_all(&tmp_root).unwrap();
        let ex_zip = tmp_root.join("example-project-envs.zip");

        let (_ex_count, ex_paths) = load_pack_view(&ui, &example_dir, "example-project-envs");
        pack_env_files(&example_dir, &ex_paths, &ex_zip).expect("pack example failed");

        ui.set_active_screen(1);
        save_snapshot(&ui, &out_dir, "03_pack_dark");

        ui.set_open_pack_dropdown(1);
        save_snapshot(&ui, &out_dir, "08_pack_env_dropdown_dark");
        ui.set_open_pack_dropdown(2);
        save_snapshot(&ui, &out_dir, "09_pack_repo_dropdown_dark");
        ui.set_open_pack_dropdown(0);

        // 4. Success / Created Dark (AES-256 protected)
        ui.set_status_message("".into());
        ui.set_last_zip_encrypted(true);
        ui.set_active_screen(2);
        save_snapshot(&ui, &out_dir, "04_success_dark");
        ui.set_last_zip_encrypted(false);

        // 5. Populated Restore Dark + Pack Light
        let pop_src = tmp_root.join("monorepo-app");
        let pop_target = tmp_root.join("monorepo-target");
        fs::create_dir_all(pop_src.join("apps/api")).unwrap();
        fs::create_dir_all(pop_src.join("apps/web")).unwrap();
        fs::create_dir_all(pop_target.join("apps/api")).unwrap();

        fs::write(
            pop_src.join("apps/api/.env"),
            "# API Server Config\nNODE_ENV=production\nPORT=8080\nDATABASE_URL=postgres://localhost:5432/app\nJWT_SECRET=demo-placeholder-value\nSTRIPE_KEY=demo-billing-placeholder\n",
        )
        .unwrap();
        fs::write(
            pop_src.join("apps/web/.env.production"),
            "NEXT_PUBLIC_API_URL=https://api.example.com\nNEXT_PUBLIC_STAGE=production\n",
        )
        .unwrap();
        fs::write(
            pop_target.join("apps/api/.env"),
            "NODE_ENV=development\nPORT=3000\nDATABASE_URL=postgres://staging.local:5432/app\nJWT_SECRET=old-secret-token\nLEGACY_TEMP_VAR=remove-me\n",
        )
        .unwrap();

        let (_pcount, ppaths) = load_pack_view(&ui, &pop_src, "monorepo-envs");
        let pop_zip = tmp_root.join("monorepo-envs.zip");
        pack_env_files(&pop_src, &ppaths, &pop_zip).expect("pack pop failed");

        // Showcase safe key search match badge in Dark Mode before switching to Light
        ui.set_search_query("jwt".into());
        ui.set_pack_items(ModelRc::new(VecModel::from(vec![PackItem {
            relative_path: "apps/api/.env".into(),
            display_name: ".env".into(),
            repo_group: "apps".into(),
            env_tag: "base".into(),
            size_label: "163 B".into(),
            full_path: clean_display_path(&pop_src.join("apps/api/.env")).into(),
            dir_path: clean_parent_dir(&pop_src.join("apps/api/.env")).into(),
            matched_key: "JWT_SECRET".into(),
            checked: true,
        }])));
        ui.set_pack_selected_count(1);
        ui.set_pack_summary_text("1 of 1 files selected".into());
        ui.set_active_screen(1);
        save_snapshot(&ui, &out_dir, "10_pack_key_search_dark");
        ui.set_search_query("".into());

        load_restore_view(&ui, &pop_zip, &pop_target, true);
        ui.set_status_message("Selected all 2 files for restore".into());
        ui.set_active_screen(3);
        save_snapshot(&ui, &out_dir, "06_restore_populated_dark");

        load_restore_view(&ui, &pop_zip, &pop_target, false);
        save_snapshot(&ui, &out_dir, "11_restore_diff_visible_dark");

        // Showcase AES-256 Locked Archive prompt on Restore screen
        ui.set_restore_zip_encrypted(true);
        ui.set_restore_zip_locked(true);
        ui.set_restore_zip_wrong_password(false);
        ui.set_restore_password("".into());
        ui.set_status_message("Opened monorepo-envs.zip (2 files, AES-256 locked)".into());
        save_snapshot(&ui, &out_dir, "13_restore_locked_dark");
        ui.set_restore_zip_encrypted(false);
        ui.set_restore_zip_locked(false);

        // Showcase floating Tools & Preferences Popover over Pack workspace
        let (_ec, _) = load_pack_view(&ui, &example_dir, "example-project-envs");
        ui.set_status_message("".into());
        ui.set_active_screen(1);
        ui.set_open_tools_popover(true);
        save_snapshot(&ui, &out_dir, "07_tools_popover_dark");

        // Showcase Update Available state inside Tools Popover + Header
        ui.set_update_status(3);
        ui.set_update_latest_version("1.2.0".into());
        ui.set_update_detail("v1.2.0 ready (14.8 MB)".into());
        save_snapshot(&ui, &out_dir, "14_tools_update_dark");
        ui.set_update_status(0);
        ui.set_update_latest_version("".into());
        ui.set_update_detail("".into());

        // Showcase Thai Localization with Tools Popover open
        I18n::get(&ui).set_thai(true);
        ui.set_env_dropdown_label("ประเภท: ทั้งหมด (16)".into());
        ui.set_repo_dropdown_label("โฟลเดอร์: ทั้งหมด (3)".into());
        ui.set_pack_summary_text("เลือก 16 จาก 16 ไฟล์".into());
        ui.set_status_message("โหลดไฟล์ .env แล้ว 16 ไฟล์".into());
        save_snapshot(&ui, &out_dir, "12_pack_thai_dark");

        I18n::get(&ui).set_thai(false);
        ui.set_open_tools_popover(false);
        let (_pc, _) = load_pack_view(&ui, &pop_src, "monorepo-envs");
        Theme::get(&ui).set_dark_mode(false);
        ui.set_theme_mode(1);
        ui.set_active_screen(1);

        let ui_weak_light = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(260), move || {
            if let Some(ui) = ui_weak_light.upgrade() {
                save_snapshot(&ui, &out_dir, "05_pack_light");
            }
            let _ = fs::remove_dir_all(&tmp_root);
            let _ = slint::quit_event_loop();
        });
    });

    ui.run()
}
