use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use walkdir::{DirEntry, WalkDir};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const MANIFEST_FILENAME: &str = "env_manifest.json";
pub const README_FILENAME: &str = "README_ENV_PATHS.txt";

const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".svn",
    ".hg",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".nuxt",
    "dist",
    "build",
    "out",
    ".turbo",
    ".cache",
    "target",
];

#[derive(Debug, Clone)]
pub struct EnvEntry {
    pub relative_path: String,
    pub display_name: String,
    pub repo_group: String,
    pub env_tag: String,
    pub size_bytes: u64,
    pub full_path: PathBuf,
    pub env_keys: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RestoreEntry {
    pub relative_path: String,
    pub exists: bool,
    pub diff_lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Changed,
    Unchanged,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub key: String,
    pub kind: DiffKind,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EnvManifest {
    pub project_name: String,
    pub created_at: String,
    pub total_files: usize,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ManifestFile {
    pub relative_path: String,
    pub size_bytes: u64,
}

pub fn is_env_file(filename: &str, exclude_example: bool) -> bool {
    let lower = filename.to_ascii_lowercase();
    if exclude_example && (lower.contains("example") || lower.contains("sample")) {
        return false;
    }
    lower == ".env" || lower.starts_with(".env.") || lower.ends_with(".env")
}

pub fn extract_env_tag(filename: &str) -> String {
    let lower = filename.to_ascii_lowercase();
    if lower.contains("example") || lower.contains("sample") {
        return "example".to_string();
    }
    if lower == ".env" {
        return "base".to_string();
    }
    if let Some(rest) = lower.strip_prefix(".env.") {
        if !rest.is_empty() {
            return rest.to_string();
        }
    }
    if let Some(rest) = lower.strip_suffix(".env") {
        let trimmed = rest.trim_start_matches('.').trim_end_matches('.');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "other".to_string()
}

fn is_excluded_dir(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    EXCLUDED_DIRS.iter().any(|d| *d == name)
}

pub fn scan_env_files(root_dir: &Path, exclude_example: bool) -> Result<Vec<EnvEntry>, String> {
    if !root_dir.is_dir() {
        return Err(format!(
            "Source directory not found: {}",
            root_dir.display()
        ));
    }

    let mut entries = Vec::new();
    let walker = WalkDir::new(root_dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_excluded_dir(e));

    for item in walker.flatten() {
        if !item.file_type().is_file() {
            continue;
        }
        let file_name = item.file_name().to_string_lossy();
        if !is_env_file(&file_name, exclude_example) {
            continue;
        }

        let rel = item
            .path()
            .strip_prefix(root_dir)
            .map_err(|e| e.to_string())?;
        let rel_posix = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");

        let parts: Vec<&str> = rel_posix.split('/').collect();
        let repo_group = if parts.len() > 1 {
            parts[0].to_string()
        } else {
            "(root)".to_string()
        };
        let display_name = if parts.len() > 1 {
            parts[1..].join("/")
        } else {
            rel_posix.clone()
        };

        let size_bytes = item.metadata().map(|m| m.len()).unwrap_or(0);
        let env_keys = if size_bytes <= 512 * 1024 {
            extract_env_keys(item.path())
        } else {
            Vec::new()
        };
        entries.push(EnvEntry {
            relative_path: rel_posix,
            display_name,
            repo_group,
            env_tag: extract_env_tag(&file_name),
            size_bytes,
            full_path: item.path().to_path_buf(),
            env_keys,
        });
    }

    entries.sort_by(|a, b| {
        a.relative_path
            .to_lowercase()
            .cmp(&b.relative_path.to_lowercase())
    });
    Ok(entries)
}

/// Parses ONLY variable key names (left of `=`) for safe search indexing; values are never stored.
pub fn extract_env_keys(path: &Path) -> Vec<String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut keys = BTreeSet::new();
    for line in raw.lines().take(1000) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((raw_key, _)) = trimmed.split_once('=') {
            let clean = raw_key
                .trim()
                .strip_prefix("export ")
                .unwrap_or(raw_key.trim())
                .trim();
            if !clean.is_empty() && !clean.contains(char::is_whitespace) {
                keys.insert(clean.to_string());
            }
        }
    }
    keys.into_iter().collect()
}

pub fn find_matching_key<'a>(keys: &'a [String], query_lower: &str) -> Option<&'a str> {
    if query_lower.is_empty() {
        return None;
    }
    keys.iter()
        .find(|k| k.to_ascii_lowercase().contains(query_lower))
        .map(String::as_str)
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterChipSpec {
    pub id: String,
    pub label: String,
    pub count: usize,
}

pub fn format_env_tag_label(tag: &str) -> String {
    match tag {
        "all" => "All".to_string(),
        "base" => ".env".to_string(),
        other => format!(".{}", other),
    }
}

fn env_tag_rank(tag: &str) -> (u8, String) {
    let rank = match tag {
        "base" => 0,
        "local" => 1,
        "dev" | "development" => 2,
        "sit" => 3,
        "uat" => 4,
        "staging" => 5,
        "prod" | "production" => 6,
        "example" => 99,
        _ => 50,
    };
    (rank, tag.to_string())
}

pub fn build_pack_filter_chips(
    entries: &[EnvEntry],
    hide_example: bool,
) -> (Vec<FilterChipSpec>, Vec<FilterChipSpec>) {
    let mut env_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut repo_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;

    for e in entries {
        if hide_example && e.env_tag == "example" {
            continue;
        }
        total += 1;
        *env_counts.entry(e.env_tag.clone()).or_insert(0) += 1;
        *repo_counts.entry(e.repo_group.clone()).or_insert(0) += 1;
    }

    let mut env_chips = vec![FilterChipSpec {
        id: "all".to_string(),
        label: "All".to_string(),
        count: total,
    }];
    let mut env_tags: Vec<(String, usize)> = env_counts.into_iter().collect();
    env_tags.sort_by_key(|(tag, _)| env_tag_rank(tag));
    for (tag, count) in env_tags {
        env_chips.push(FilterChipSpec {
            label: format_env_tag_label(&tag),
            id: tag,
            count,
        });
    }

    let mut repo_chips = vec![FilterChipSpec {
        id: "all".to_string(),
        label: "All Repos".to_string(),
        count: total,
    }];
    for (repo, count) in repo_counts {
        repo_chips.push(FilterChipSpec {
            id: repo.clone(),
            label: repo,
            count,
        });
    }

    (env_chips, repo_chips)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeekEntry {
    pub key: String,
    pub value: String,
    pub is_secret: bool,
    pub is_comment: bool,
}

pub fn parse_peek_lines(path: &Path, masked: bool) -> Vec<PeekEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return vec![PeekEntry {
            key: String::new(),
            value: "(Unable to read file preview)".to_string(),
            is_secret: false,
            is_comment: true,
        }];
    };

    raw.lines()
        .take(50)
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                return PeekEntry {
                    key: String::new(),
                    value: trimmed.to_string(),
                    is_secret: false,
                    is_comment: true,
                };
            }
            if let Some((k, v)) = line.split_once('=') {
                let val_trim = v.trim();
                let is_safe_literal = val_trim.is_empty()
                    || val_trim.starts_with('<')
                    || matches!(
                        val_trim.to_ascii_lowercase().as_str(),
                        "true"
                            | "false"
                            | "development"
                            | "production"
                            | "staging"
                            | "local"
                            | "uat"
                            | "sit"
                    )
                    || val_trim.chars().all(|c| c.is_ascii_digit());
                let secret = !is_safe_literal;
                let shown = if masked && secret {
                    "••••••••••••".to_string()
                } else {
                    v.to_string()
                };
                PeekEntry {
                    key: k.trim().to_string(),
                    value: shown,
                    is_secret: secret,
                    is_comment: false,
                }
            } else {
                PeekEntry {
                    key: String::new(),
                    value: trimmed.to_string(),
                    is_secret: false,
                    is_comment: true,
                }
            }
        })
        .collect()
}

#[derive(Default)]
struct TreeNode {
    children: BTreeMap<String, TreeNode>,
}

pub fn build_tree_lines(relative_paths: &[String], root_label: &str) -> Vec<String> {
    let mut root = TreeNode::default();
    for rel in relative_paths {
        let mut cur = &mut root;
        for part in rel.split('/') {
            cur = cur.children.entry(part.to_string()).or_default();
        }
    }

    let mut lines = vec![format!("{}/", root_label)];
    fn render(node: &TreeNode, prefix: &str, lines: &mut Vec<String>) {
        let mut items: Vec<(&String, &TreeNode)> = node.children.iter().collect();
        items.sort_by(|a, b| {
            let a_is_file = a.1.children.is_empty();
            let b_is_file = b.1.children.is_empty();
            a_is_file
                .cmp(&b_is_file)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });

        let count = items.len();
        for (idx, (name, child)) in items.into_iter().enumerate() {
            let is_last = idx + 1 == count;
            let connector = if is_last { "└── " } else { "├── " };
            let suffix = if child.children.is_empty() { "" } else { "/" };
            lines.push(format!("{}{}{}{}", prefix, connector, name, suffix));
            if !child.children.is_empty() {
                let ext = if is_last { "    " } else { "│   " };
                render(child, &format!("{}{}", prefix, ext), lines);
            }
        }
    }

    render(&root, "", &mut lines);
    lines
}

pub fn build_readme_content(
    project_name: &str,
    relative_paths: &[String],
    created_at: &str,
) -> String {
    let tree_block = build_tree_lines(relative_paths, project_name).join("\n");
    let numbered = relative_paths
        .iter()
        .enumerate()
        .map(|(i, p)| format!("  {:>2}. {}", i + 1, p))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        "========================================================================\n\
         ENVORI .ENV PACKAGE MANIFEST - {project_name}\n\
         Generated at: {created_at}\n\
         Total files : {count}\n\
         ========================================================================\n\n\
         All .env files in this zip are stored in their EXACT relative paths\n\
         from the \"{project_name}\" project root folder.\n\n\
         [1] DIRECTORY TREE (Where each .env file belongs)\n\
         ------------------------------------------------------------------------\n\
         {tree_block}\n\n\
         [2] EXACT FILE PATH LIST (Relative to \"{project_name}/\")\n\
         ------------------------------------------------------------------------\n\
         {numbered}\n\n\
         [3] HOW TO RESTORE\n\
         ------------------------------------------------------------------------\n\
         Option A - Open this .zip with Envori (Restore tab) for automatic placement.\n\
         Option B - Extract directly into your \"{project_name}\" root folder.\n\
         ========================================================================\n",
        count = relative_paths.len()
    )
}

pub fn pack_env_files(
    source_dir: &Path,
    selected_rel_paths: &[String],
    output_zip: &Path,
) -> Result<EnvManifest, String> {
    if !source_dir.is_dir() {
        return Err(format!(
            "Source directory not found: {}",
            source_dir.display()
        ));
    }
    if selected_rel_paths.is_empty() {
        return Err("No .env files selected to pack.".to_string());
    }

    if let Some(parent) = output_zip.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    let project_name = source_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".to_string());
    let created_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string());

    let file = File::create(output_zip).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut manifest_files = Vec::new();
    let mut sorted_paths = selected_rel_paths.to_vec();
    sorted_paths.sort();

    for rel in &sorted_paths {
        let mut full = source_dir.to_path_buf();
        for seg in rel.split('/') {
            full.push(seg);
        }
        let bytes = fs::read(&full).map_err(|e| format!("Failed reading {}: {}", rel, e))?;
        manifest_files.push(ManifestFile {
            relative_path: rel.clone(),
            size_bytes: bytes.len() as u64,
        });
        zip.start_file(rel, options).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }

    let readme = build_readme_content(&project_name, &sorted_paths, &created_at);
    zip.start_file(README_FILENAME, options)
        .map_err(|e| e.to_string())?;
    zip.write_all(readme.as_bytes())
        .map_err(|e| e.to_string())?;

    let manifest = EnvManifest {
        project_name,
        created_at,
        total_files: manifest_files.len(),
        files: manifest_files,
    };
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    zip.start_file(MANIFEST_FILENAME, options)
        .map_err(|e| e.to_string())?;
    zip.write_all(manifest_json.as_bytes())
        .map_err(|e| e.to_string())?;

    zip.finish().map_err(|e| e.to_string())?;
    Ok(manifest)
}

fn is_safe_relative_path(rel: &str) -> bool {
    let path = Path::new(rel);
    if path.is_absolute() {
        return false;
    }
    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
            _ => {}
        }
    }
    true
}

fn parse_env_kv(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_string();
            if !key.is_empty() {
                map.insert(key, v.trim().to_string());
            }
        }
    }
    map
}

pub fn compute_key_diff(incoming_content: &str, existing_content: Option<&str>) -> Vec<DiffLine> {
    let incoming = parse_env_kv(incoming_content);
    let Some(existing_raw) = existing_content else {
        return incoming
            .keys()
            .map(|k| DiffLine {
                key: k.clone(),
                kind: DiffKind::Added,
            })
            .collect();
    };

    let existing = parse_env_kv(existing_raw);
    let mut all_keys = BTreeSet::new();
    for k in incoming.keys() {
        all_keys.insert(k.clone());
    }

    all_keys
        .into_iter()
        .map(|k| {
            let kind = match (incoming.get(&k), existing.get(&k)) {
                (Some(_), None) => DiffKind::Added,
                (Some(new_v), Some(old_v)) if new_v != old_v => DiffKind::Changed,
                _ => DiffKind::Unchanged,
            };
            DiffLine { key: k, kind }
        })
        .collect()
}

pub fn inspect_zip_for_restore(
    zip_path: &Path,
    target_dir: Option<&Path>,
) -> Result<(Option<EnvManifest>, Vec<RestoreEntry>), String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

    let mut manifest: Option<EnvManifest> = None;
    if let Ok(mut mf) = archive.by_name(MANIFEST_FILENAME) {
        let mut buf = String::new();
        if mf.read_to_string(&mut buf).is_ok() {
            manifest = serde_json::from_str(&buf).ok();
        }
    }

    let mut entries = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if name == MANIFEST_FILENAME || name == README_FILENAME {
            continue;
        }
        if !is_safe_relative_path(&name) {
            return Err(format!("Unsafe zip entry path detected: {}", name));
        }

        let mut incoming_text = String::new();
        let _ = entry.read_to_string(&mut incoming_text);

        let existing_path = target_dir.map(|base| {
            let mut p = base.to_path_buf();
            for seg in name.split('/') {
                p.push(seg);
            }
            p
        });
        let exists = existing_path.as_ref().is_some_and(|p| p.exists());
        let existing_text = existing_path
            .as_ref()
            .filter(|p| p.is_file())
            .and_then(|p| fs::read_to_string(p).ok());

        let diff_lines = compute_key_diff(&incoming_text, existing_text.as_deref());
        entries.push(RestoreEntry {
            relative_path: name,
            exists,
            diff_lines,
        });
    }

    entries.sort_by(|a, b| {
        a.relative_path
            .to_lowercase()
            .cmp(&b.relative_path.to_lowercase())
    });
    Ok((manifest, entries))
}

pub fn restore_env_files(
    zip_path: &Path,
    target_dir: &Path,
    selected_rel_paths: &[String],
    overwrite: bool,
) -> Result<usize, String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    fs::create_dir_all(target_dir).map_err(|e| e.to_string())?;

    let selected: BTreeSet<&str> = selected_rel_paths.iter().map(|s| s.as_str()).collect();
    let mut restored_count = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if name == MANIFEST_FILENAME || name == README_FILENAME || !selected.contains(name.as_str())
        {
            continue;
        }
        if !is_safe_relative_path(&name) {
            return Err(format!("Unsafe zip entry path detected: {}", name));
        }

        let mut dest = target_dir.to_path_buf();
        for seg in name.split('/') {
            dest.push(seg);
        }

        if dest.exists() && !overwrite {
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        fs::write(&dest, &buf).map_err(|e| e.to_string())?;
        restored_count += 1;
    }

    Ok(restored_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("envori_test_{}_{}", label, nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_env_matching_and_tags() {
        assert!(is_env_file(".env", false));
        assert!(is_env_file(".env.local", false));
        assert!(is_env_file(".dev.env", false));
        assert!(!is_env_file("main.rs", false));
        assert!(!is_env_file(".env.example", true));

        assert_eq!(extract_env_tag(".env"), "base");
        assert_eq!(extract_env_tag(".env.local"), "local");
        assert_eq!(extract_env_tag(".dev.env"), "dev");
        assert_eq!(extract_env_tag(".env.example"), "example");

        let sample = vec![
            EnvEntry {
                relative_path: "api/.env".into(),
                display_name: ".env".into(),
                repo_group: "api".into(),
                env_tag: "base".into(),
                size_bytes: 10,
                full_path: PathBuf::from("api/.env"),
                env_keys: vec!["PORT".into(), "DATABASE_URL".into()],
            },
            EnvEntry {
                relative_path: "api/.env.example".into(),
                display_name: ".env.example".into(),
                repo_group: "api".into(),
                env_tag: "example".into(),
                size_bytes: 10,
                full_path: PathBuf::from("api/.env.example"),
                env_keys: vec!["PORT".into()],
            },
        ];
        let (env_all, repo_all) = build_pack_filter_chips(&sample, false);
        assert_eq!(env_all[0].count, 2);
        assert_eq!(env_all[1].label, ".env");
        assert_eq!(env_all[2].label, ".example");
        assert_eq!(repo_all[1].label, "api");

        let (env_no_ex, _) = build_pack_filter_chips(&sample, true);
        assert_eq!(env_no_ex.len(), 2);
        assert_eq!(env_no_ex[0].count, 1);
    }

    #[test]
    fn test_pack_inspect_and_restore() {
        let root = temp_dir("pack_restore");
        let src = root.join("my-project");
        fs::create_dir_all(src.join("repo-a")).unwrap();
        fs::create_dir_all(src.join("node_modules/pkg")).unwrap();

        fs::write(src.join(".env"), "PORT=3000\nSECRET=abc\n").unwrap();
        fs::write(src.join("repo-a/.env.uat"), "API_KEY=uat123\n").unwrap();
        fs::write(src.join("node_modules/pkg/.env"), "SKIP=1\n").unwrap();

        let scanned = scan_env_files(&src, false).unwrap();
        assert_eq!(scanned.len(), 2);

        let zip_path = root.join("out.zip");
        let selected: Vec<String> = scanned.iter().map(|e| e.relative_path.clone()).collect();
        let manifest = pack_env_files(&src, &selected, &zip_path).unwrap();
        assert_eq!(manifest.total_files, 2);

        let target = root.join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join(".env"), "PORT=3000\nSECRET=old\n").unwrap();

        let (parsed_manifest, restore_entries) =
            inspect_zip_for_restore(&zip_path, Some(&target)).unwrap();
        assert_eq!(parsed_manifest.unwrap().project_name, "my-project");
        assert_eq!(restore_entries.len(), 2);

        let env_entry = restore_entries
            .iter()
            .find(|e| e.relative_path == ".env")
            .unwrap();
        assert!(env_entry.exists);
        assert!(env_entry
            .diff_lines
            .iter()
            .any(|d| d.key == "SECRET" && d.kind == DiffKind::Changed));

        // Skip existing
        let count_skip = restore_env_files(&zip_path, &target, &selected, false).unwrap();
        assert_eq!(count_skip, 1);
        assert_eq!(
            fs::read_to_string(target.join(".env")).unwrap(),
            "PORT=3000\nSECRET=old\n"
        );

        // Overwrite existing
        let count_overwrite = restore_env_files(&zip_path, &target, &selected, true).unwrap();
        assert_eq!(count_overwrite, 2);
        assert_eq!(
            fs::read_to_string(target.join(".env")).unwrap(),
            "PORT=3000\nSECRET=abc\n"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_rejects_path_traversal_in_zip() {
        let root = temp_dir("evil_zip");
        let zip_path = root.join("evil.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = ZipWriter::new(f);
            zw.start_file("../escape.env", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"BAD=1\n").unwrap();
            zw.finish().unwrap();
        }
        let res = inspect_zip_for_restore(&zip_path, None);
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_parse_peek_lines_masks_secrets() {
        let root = temp_dir("peek_mask");
        let env_file = root.join(".env");
        fs::write(&env_file, "# comment\nPORT=3000\nAPI_KEY=sk_live_secret\n").unwrap();

        let masked = parse_peek_lines(&env_file, true);
        assert_eq!(masked.len(), 3);
        assert!(masked[0].is_comment);
        assert!(!masked[1].is_secret);
        assert_eq!(masked[1].value, "3000");
        assert!(masked[2].is_secret);
        assert_eq!(masked[2].value, "••••••••••••");

        let unmasked = parse_peek_lines(&env_file, false);
        assert_eq!(unmasked[2].value, "sk_live_secret");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_extract_env_keys_and_safe_key_search() {
        let root = temp_dir("key_search");
        let env_file = root.join(".env");
        fs::write(
            &env_file,
            "# Comment line\nexport STRIPE_SECRET=super_hidden_token\nPORT=8080\n",
        )
        .unwrap();

        let keys = extract_env_keys(&env_file);
        assert_eq!(keys, vec!["PORT".to_string(), "STRIPE_SECRET".to_string()]);
        assert_eq!(find_matching_key(&keys, "stripe"), Some("STRIPE_SECRET"));
        // Values must NEVER match safe key search
        assert_eq!(find_matching_key(&keys, "super_hidden"), None);

        let _ = fs::remove_dir_all(&root);
    }
}
