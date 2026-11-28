use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use walkdir::{DirEntry, WalkDir};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

pub const MANIFEST_FILENAME: &str = "env_manifest.json";
pub const README_FILENAME: &str = "README_ENV_PATHS.txt";
pub const BACKUP_DIR_NAME: &str = ".envori-backups";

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
    BACKUP_DIR_NAME,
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
    Removed,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub key: String,
    pub kind: DiffKind,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub is_secret: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueDiffSpan {
    pub common_prefix: String,
    pub old_diff: String,
    pub new_diff: String,
    pub common_suffix: String,
    pub diff_char_pos: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedDiffRow {
    pub key: String,
    pub kind: DiffKind,
    pub is_secret: bool,
    pub old_prefix: String,
    pub old_diff: String,
    pub old_suffix: String,
    pub new_prefix: String,
    pub new_diff: String,
    pub new_suffix: String,
    pub change_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvManifest {
    pub project_name: String,
    pub created_at: String,
    pub total_files: usize,
    pub files: Vec<ManifestFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

pub fn is_excluded_path(path: &Path) -> bool {
    path.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        EXCLUDED_DIRS.iter().any(|d| *d == s)
    })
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

pub fn is_safe_literal_value(val: &str) -> bool {
    let val_trim = val.trim();
    val_trim.is_empty()
        || val_trim.starts_with('<')
        || matches!(
            val_trim.to_ascii_lowercase().as_str(),
            "true" | "false" | "development" | "production" | "staging" | "local" | "uat" | "sit"
        )
        || val_trim.chars().all(|c| c.is_ascii_digit())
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
                let secret = !is_safe_literal_value(v);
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
    pack_env_files_with_options(source_dir, selected_rel_paths, output_zip, None)
}

pub fn pack_env_files_with_options(
    source_dir: &Path,
    selected_rel_paths: &[String],
    output_zip: &Path,
    passphrase: Option<&str>,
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
    let active_pw = passphrase.filter(|p| !p.is_empty());
    let options = match active_pw {
        Some(pw) => SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .with_aes_encryption(AesMode::Aes256, pw),
        None => SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    };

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
            let key = k
                .trim()
                .strip_prefix("export ")
                .unwrap_or(k.trim())
                .trim()
                .to_string();
            if !key.is_empty() {
                map.insert(key, v.trim().to_string());
            }
        }
    }
    map
}

fn is_diff_delimiter(c: char) -> bool {
    matches!(
        c,
        ':' | '/' | '@' | '.' | '_' | '-' | '=' | '?' | '&' | ',' | ' '
    )
}

pub fn split_value_diff(old_val: &str, new_val: &str) -> ValueDiffSpan {
    if old_val != new_val
        && old_val.chars().all(|c| c.is_ascii_digit())
        && new_val.chars().all(|c| c.is_ascii_digit())
    {
        return ValueDiffSpan {
            common_prefix: String::new(),
            old_diff: old_val.to_string(),
            new_diff: new_val.to_string(),
            common_suffix: String::new(),
            diff_char_pos: 1,
        };
    }

    let old_chars: Vec<char> = old_val.chars().collect();
    let new_chars: Vec<char> = new_val.chars().collect();
    let mut prefix_len = 0usize;
    while prefix_len < old_chars.len()
        && prefix_len < new_chars.len()
        && old_chars[prefix_len] == new_chars[prefix_len]
    {
        prefix_len += 1;
    }
    if prefix_len < 3 && !(prefix_len >= 2 && is_diff_delimiter(old_chars[prefix_len - 1])) {
        prefix_len = 0;
    }

    let mut suffix_len = 0usize;
    while prefix_len + suffix_len < old_chars.len()
        && prefix_len + suffix_len < new_chars.len()
        && old_chars[old_chars.len() - 1 - suffix_len]
            == new_chars[new_chars.len() - 1 - suffix_len]
    {
        suffix_len += 1;
    }
    if suffix_len < 3
        && !(suffix_len >= 2 && is_diff_delimiter(old_chars[old_chars.len() - suffix_len]))
    {
        suffix_len = 0;
    }

    let old_end = old_chars.len() - suffix_len;
    let new_end = new_chars.len() - suffix_len;

    ValueDiffSpan {
        common_prefix: old_chars[..prefix_len].iter().collect(),
        old_diff: old_chars[prefix_len..old_end].iter().collect(),
        new_diff: new_chars[prefix_len..new_end].iter().collect(),
        common_suffix: old_chars[old_end..].iter().collect(),
        diff_char_pos: prefix_len + 1,
    }
}

fn mask_single_diff_value(raw: &str, masked: bool) -> String {
    if raw.is_empty() {
        "(empty)".to_string()
    } else if !masked || is_safe_literal_value(raw) {
        raw.to_string()
    } else {
        format!("•••••••••••• ({} chars)", raw.chars().count())
    }
}

pub fn format_diff_entry(d: &DiffLine, masked: bool) -> FormattedDiffRow {
    format_diff_entry_i18n(d, masked, false)
}

pub fn format_diff_entry_i18n(d: &DiffLine, masked: bool, thai: bool) -> FormattedDiffRow {
    let old_raw = d.old_value.as_deref().unwrap_or("");
    let new_raw = d.new_value.as_deref().unwrap_or("");
    let old_len = old_raw.chars().count();
    let new_len = new_raw.chars().count();

    match d.kind {
        DiffKind::Changed => {
            let span = split_value_diff(old_raw, new_raw);
            let mut hint = if span.common_prefix.is_empty() && span.common_suffix.is_empty() {
                if thai {
                    format!("{} -> {} ตัว", old_len, new_len)
                } else {
                    format!("{} -> {} chars", old_len, new_len)
                }
            } else if thai {
                format!(
                    "ตำแหน่ง {}, {} -> {} ตัว",
                    span.diff_char_pos, old_len, new_len
                )
            } else {
                format!(
                    "col {}, {} -> {} chars",
                    span.diff_char_pos, old_len, new_len
                )
            };

            if masked && d.is_secret {
                hint.push_str(if thai {
                    " (ซ่อนค่า)"
                } else {
                    " (masked)"
                });
                FormattedDiffRow {
                    key: d.key.clone(),
                    kind: d.kind.clone(),
                    is_secret: true,
                    old_prefix: String::new(),
                    old_diff: mask_single_diff_value(old_raw, true),
                    old_suffix: String::new(),
                    new_prefix: String::new(),
                    new_diff: mask_single_diff_value(new_raw, true),
                    new_suffix: String::new(),
                    change_hint: hint,
                }
            } else {
                FormattedDiffRow {
                    key: d.key.clone(),
                    kind: d.kind.clone(),
                    is_secret: d.is_secret,
                    old_prefix: span.common_prefix.clone(),
                    old_diff: span.old_diff,
                    old_suffix: span.common_suffix.clone(),
                    new_prefix: span.common_prefix,
                    new_diff: span.new_diff,
                    new_suffix: span.common_suffix,
                    change_hint: hint,
                }
            }
        }
        DiffKind::Added => FormattedDiffRow {
            key: d.key.clone(),
            kind: d.kind.clone(),
            is_secret: d.is_secret,
            old_prefix: String::new(),
            old_diff: String::new(),
            old_suffix: String::new(),
            new_prefix: String::new(),
            new_diff: mask_single_diff_value(new_raw, masked && d.is_secret),
            new_suffix: String::new(),
            change_hint: if thai {
                format!("key ใหม่, {} ตัว", new_len)
            } else {
                format!("new, {} chars", new_len)
            },
        },
        DiffKind::Removed => FormattedDiffRow {
            key: d.key.clone(),
            kind: d.kind.clone(),
            is_secret: d.is_secret,
            old_prefix: String::new(),
            old_diff: mask_single_diff_value(old_raw, masked && d.is_secret),
            old_suffix: String::new(),
            new_prefix: String::new(),
            new_diff: String::new(),
            new_suffix: String::new(),
            change_hint: if thai {
                format!("เฉพาะบนเครื่อง, {} ตัว", old_len)
            } else {
                format!("disk only, {} chars", old_len)
            },
        },
        DiffKind::Unchanged => {
            let val = if new_raw.is_empty() {
                "(empty)".to_string()
            } else if masked && d.is_secret {
                "••••••••••••".to_string()
            } else {
                new_raw.to_string()
            };
            FormattedDiffRow {
                key: d.key.clone(),
                kind: d.kind.clone(),
                is_secret: d.is_secret,
                old_prefix: String::new(),
                old_diff: String::new(),
                old_suffix: String::new(),
                new_prefix: String::new(),
                new_diff: val,
                new_suffix: String::new(),
                change_hint: String::new(),
            }
        }
    }
}

pub fn compute_key_diff(incoming_content: &str, existing_content: Option<&str>) -> Vec<DiffLine> {
    let incoming = parse_env_kv(incoming_content);
    let Some(existing_raw) = existing_content else {
        return incoming
            .into_iter()
            .map(|(k, v)| DiffLine {
                key: k,
                kind: DiffKind::Added,
                old_value: None,
                is_secret: !is_safe_literal_value(&v),
                new_value: Some(v),
            })
            .collect();
    };

    let existing = parse_env_kv(existing_raw);
    let mut all_keys = BTreeSet::new();
    for k in incoming.keys() {
        all_keys.insert(k.clone());
    }
    for k in existing.keys() {
        all_keys.insert(k.clone());
    }

    let mut rows: Vec<DiffLine> = all_keys
        .into_iter()
        .filter_map(|k| match (incoming.get(&k), existing.get(&k)) {
            (Some(new_v), None) => Some(DiffLine {
                key: k,
                kind: DiffKind::Added,
                old_value: None,
                new_value: Some(new_v.clone()),
                is_secret: !is_safe_literal_value(new_v),
            }),
            (None, Some(old_v)) => Some(DiffLine {
                key: k,
                kind: DiffKind::Removed,
                old_value: Some(old_v.clone()),
                new_value: None,
                is_secret: !is_safe_literal_value(old_v),
            }),
            (Some(new_v), Some(old_v)) if new_v != old_v => Some(DiffLine {
                key: k,
                kind: DiffKind::Changed,
                old_value: Some(old_v.clone()),
                new_value: Some(new_v.clone()),
                is_secret: !(is_safe_literal_value(old_v) && is_safe_literal_value(new_v)),
            }),
            (Some(new_v), Some(_)) => Some(DiffLine {
                key: k,
                kind: DiffKind::Unchanged,
                old_value: Some(new_v.clone()),
                new_value: Some(new_v.clone()),
                is_secret: !is_safe_literal_value(new_v),
            }),
            (None, None) => None,
        })
        .collect();

    rows.sort_by_key(|d| {
        let rank = match d.kind {
            DiffKind::Changed => 0u8,
            DiffKind::Added => 1,
            DiffKind::Removed => 2,
            DiffKind::Unchanged => 3,
        };
        (rank, d.key.to_ascii_lowercase())
    });
    rows
}

fn metadata_stamp(path: &Path) -> (bool, u64, u128) {
    match fs::metadata(path) {
        Ok(m) => {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            (true, m.len(), mtime)
        }
        Err(_) => (false, 0, 0),
    }
}

pub fn compute_pack_tree_fingerprint(
    root_dir: &Path,
    exclude_example: bool,
) -> Result<Vec<(String, u64, u128)>, String> {
    if !root_dir.is_dir() {
        return Err(format!(
            "Source directory not found: {}",
            root_dir.display()
        ));
    }

    let mut stamps = Vec::new();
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
        let Ok(rel) = item.path().strip_prefix(root_dir) else {
            continue;
        };
        let rel_posix = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let (size, mtime) = item
            .metadata()
            .ok()
            .map(|m| {
                let ns = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                (m.len(), ns)
            })
            .unwrap_or((0, 0));
        stamps.push((rel_posix, size, mtime));
    }

    stamps.sort_by_key(|a| a.0.to_lowercase());
    Ok(stamps)
}

pub type RestoreFingerprint = ((bool, u64, u128), Vec<(bool, u64, u128)>);

pub fn compute_restore_fingerprint(
    zip_path: &Path,
    target_dir: Option<&Path>,
    rel_paths: &[String],
) -> RestoreFingerprint {
    let zip_stamp = metadata_stamp(zip_path);
    let target_stamps = match target_dir {
        Some(base) => rel_paths
            .iter()
            .map(|rel| {
                let mut p = base.to_path_buf();
                for seg in rel.split('/') {
                    p.push(seg);
                }
                metadata_stamp(&p)
            })
            .collect(),
        None => Vec::new(),
    };
    (zip_stamp, target_stamps)
}

#[derive(Debug, Clone)]
pub struct RestoreInspectResult {
    pub manifest: Option<EnvManifest>,
    pub entries: Vec<RestoreEntry>,
    pub is_encrypted: bool,
    pub password_required: bool,
    pub wrong_password: bool,
}

#[derive(Debug, Clone)]
pub struct RestoreOutcome {
    pub restored_count: usize,
    pub backup_zip_path: Option<PathBuf>,
}

fn target_dest_path(target_dir: Option<&Path>, rel: &str) -> Option<PathBuf> {
    target_dir.map(|base| {
        let mut p = base.to_path_buf();
        for seg in rel.split('/') {
            p.push(seg);
        }
        p
    })
}

fn read_archive_entry_bytes(
    archive: &mut ZipArchive<File>,
    idx: usize,
    encrypted: bool,
    password: Option<&[u8]>,
) -> Result<Vec<u8>, ZipError> {
    let mut entry = if encrypted {
        let pw = password
            .filter(|b| !b.is_empty())
            .ok_or(ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED))?;
        archive.by_index_decrypt(idx, pw)?
    } else {
        archive.by_index(idx)?
    };
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf)?;
    Ok(buf)
}

fn is_password_auth_error(err: &ZipError) -> bool {
    match err {
        ZipError::InvalidPassword => true,
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => true,
        ZipError::Io(io_err) => {
            let msg = io_err.to_string().to_lowercase();
            msg.contains("password")
                || msg.contains("authentication")
                || msg.contains("invalid hmac")
        }
        _ => false,
    }
}

pub fn inspect_zip_for_restore(
    zip_path: &Path,
    target_dir: Option<&Path>,
) -> Result<(Option<EnvManifest>, Vec<RestoreEntry>), String> {
    let res = inspect_zip_for_restore_with_password(zip_path, target_dir, None)?;
    if res.password_required {
        return Err("Archive is encrypted with AES-256. Enter a password to inspect.".to_string());
    }
    Ok((res.manifest, res.entries))
}

pub fn inspect_zip_for_restore_with_password(
    zip_path: &Path,
    target_dir: Option<&Path>,
    password: Option<&str>,
) -> Result<RestoreInspectResult, String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

    let mut is_encrypted = false;
    let mut manifest_meta: Option<(usize, bool)> = None;
    let mut file_metas: Vec<(usize, String, bool)> = Vec::new();

    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if !is_safe_relative_path(&name) {
            return Err(format!("Unsafe zip entry path detected: {}", name));
        }
        let encrypted = entry.encrypted();
        is_encrypted |= encrypted;

        if name == MANIFEST_FILENAME {
            manifest_meta = Some((i, encrypted));
            continue;
        }
        if name == README_FILENAME {
            continue;
        }
        file_metas.push((i, name, encrypted));
    }

    let make_locked_entries = || -> Vec<RestoreEntry> {
        let mut locked: Vec<RestoreEntry> = file_metas
            .iter()
            .map(|(_, name, _)| {
                let exists = target_dest_path(target_dir, name).is_some_and(|p| p.exists());
                RestoreEntry {
                    relative_path: name.clone(),
                    exists,
                    diff_lines: Vec::new(),
                }
            })
            .collect();
        locked.sort_by(|a, b| {
            a.relative_path
                .to_lowercase()
                .cmp(&b.relative_path.to_lowercase())
        });
        locked
    };

    let active_pw = password.filter(|p| !p.is_empty()).map(|p| p.as_bytes());
    if is_encrypted && active_pw.is_none() {
        return Ok(RestoreInspectResult {
            manifest: None,
            entries: make_locked_entries(),
            is_encrypted: true,
            password_required: true,
            wrong_password: false,
        });
    }

    let mut manifest: Option<EnvManifest> = None;
    if let Some((mf_idx, mf_encrypted)) = manifest_meta {
        match read_archive_entry_bytes(&mut archive, mf_idx, mf_encrypted, active_pw) {
            Ok(bytes) => {
                if let Ok(text) = String::from_utf8(bytes) {
                    manifest = serde_json::from_str(&text).ok();
                }
            }
            Err(err) if mf_encrypted && is_password_auth_error(&err) => {
                return Ok(RestoreInspectResult {
                    manifest: None,
                    entries: make_locked_entries(),
                    is_encrypted: true,
                    password_required: true,
                    wrong_password: true,
                });
            }
            Err(_) => {}
        }
    }

    let mut entries = Vec::with_capacity(file_metas.len());
    for (idx, name, encrypted) in &file_metas {
        let bytes = match read_archive_entry_bytes(&mut archive, *idx, *encrypted, active_pw) {
            Ok(b) => b,
            Err(err) if *encrypted && is_password_auth_error(&err) => {
                return Ok(RestoreInspectResult {
                    manifest: None,
                    entries: make_locked_entries(),
                    is_encrypted: true,
                    password_required: true,
                    wrong_password: true,
                });
            }
            Err(err) => return Err(err.to_string()),
        };

        let incoming_text = String::from_utf8_lossy(&bytes).into_owned();
        let existing_path = target_dest_path(target_dir, name);
        let exists = existing_path.as_ref().is_some_and(|p| p.exists());
        let existing_text = existing_path
            .as_ref()
            .filter(|p| p.is_file())
            .and_then(|p| fs::read_to_string(p).ok());

        let diff_lines = compute_key_diff(&incoming_text, existing_text.as_deref());
        entries.push(RestoreEntry {
            relative_path: name.clone(),
            exists,
            diff_lines,
        });
    }

    entries.sort_by(|a, b| {
        a.relative_path
            .to_lowercase()
            .cmp(&b.relative_path.to_lowercase())
    });
    Ok(RestoreInspectResult {
        manifest,
        entries,
        is_encrypted,
        password_required: false,
        wrong_password: false,
    })
}

fn next_backup_zip_path(backup_dir: &Path) -> PathBuf {
    let now = OffsetDateTime::now_utc();
    let stamp = format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    );
    let base = backup_dir.join(format!("envori-backup-{}.zip", stamp));
    if !base.exists() {
        return base;
    }
    for seq in 1..1000u32 {
        let candidate = backup_dir.join(format!("envori-backup-{}-{}.zip", stamp, seq));
        if !candidate.exists() {
            return candidate;
        }
    }
    backup_dir.join(format!(
        "envori-backup-{}-{}.zip",
        stamp,
        std::process::id()
    ))
}

pub fn restore_env_files(
    zip_path: &Path,
    target_dir: &Path,
    selected_rel_paths: &[String],
    overwrite: bool,
) -> Result<usize, String> {
    restore_env_files_with_options(
        zip_path,
        target_dir,
        selected_rel_paths,
        overwrite,
        None,
        false,
    )
    .map(|out| out.restored_count)
}

pub fn restore_env_files_with_options(
    zip_path: &Path,
    target_dir: &Path,
    selected_rel_paths: &[String],
    overwrite: bool,
    password: Option<&str>,
    backup_before_overwrite: bool,
) -> Result<RestoreOutcome, String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

    let selected: BTreeSet<&str> = selected_rel_paths.iter().map(|s| s.as_str()).collect();
    let active_pw = password.filter(|p| !p.is_empty()).map(|p| p.as_bytes());
    let mut pending_writes: Vec<(PathBuf, String, Vec<u8>)> = Vec::new();

    for i in 0..archive.len() {
        let raw = archive.by_index_raw(i).map_err(|e| e.to_string())?;
        if raw.is_dir() {
            continue;
        }
        let name = raw.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if name == MANIFEST_FILENAME || name == README_FILENAME || !selected.contains(name.as_str())
        {
            continue;
        }
        if !is_safe_relative_path(&name) {
            return Err(format!("Unsafe zip entry path detected: {}", name));
        }
        let encrypted = raw.encrypted();
        drop(raw);

        let dest = target_dest_path(Some(target_dir), &name).expect("target_dir provided");
        if dest.exists() && !overwrite {
            continue;
        }

        let buf = match read_archive_entry_bytes(&mut archive, i, encrypted, active_pw) {
            Ok(b) => b,
            Err(err) if encrypted && is_password_auth_error(&err) => {
                return Err(if active_pw.is_none() {
                    "Archive is encrypted. Unlock with password before restoring.".to_string()
                } else {
                    "Incorrect archive password.".to_string()
                });
            }
            Err(err) => return Err(err.to_string()),
        };
        pending_writes.push((dest, name, buf));
    }

    fs::create_dir_all(target_dir).map_err(|e| e.to_string())?;

    let mut backup_zip_path = None;
    if overwrite && backup_before_overwrite {
        let existing_to_backup: Vec<(&Path, &str)> = pending_writes
            .iter()
            .filter(|(dest, _, _)| dest.is_file())
            .map(|(dest, rel, _)| (dest.as_path(), rel.as_str()))
            .collect();

        if !existing_to_backup.is_empty() {
            let backup_dir = target_dir.join(BACKUP_DIR_NAME);
            fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
            let backup_path = next_backup_zip_path(&backup_dir);
            let backup_file = File::create(&backup_path).map_err(|e| e.to_string())?;
            let mut backup_zip = ZipWriter::new(backup_file);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

            for (existing_file, rel) in existing_to_backup {
                let bytes = fs::read(existing_file).map_err(|e| e.to_string())?;
                backup_zip
                    .start_file(rel, opts)
                    .map_err(|e| e.to_string())?;
                backup_zip.write_all(&bytes).map_err(|e| e.to_string())?;
            }
            backup_zip.finish().map_err(|e| e.to_string())?;
            backup_zip_path = Some(backup_path);
        }
    }

    let mut restored_count = 0usize;
    for (dest, _, buf) in &pending_writes {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(dest, buf).map_err(|e| e.to_string())?;
        restored_count += 1;
    }

    Ok(RestoreOutcome {
        restored_count,
        backup_zip_path,
    })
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

    #[test]
    fn test_value_diff_span_and_masked_formatting() {
        let span = split_value_diff(
            "postgres://localhost:5432/app_dev",
            "postgres://prod.internal:5432/app_prod",
        );
        assert_eq!(span.common_prefix, "postgres://");
        assert_eq!(span.old_diff, "localhost:5432/app_dev");
        assert_eq!(span.new_diff, "prod.internal:5432/app_prod");
        assert_eq!(span.diff_char_pos, 12);

        let thai_span = split_value_diff("สวัสดี_dev", "สวัสดี_prod");
        assert_eq!(thai_span.common_prefix, "สวัสดี_");
        assert_eq!(thai_span.old_diff, "dev");
        assert_eq!(thai_span.new_diff, "prod");

        let diff_lines = compute_key_diff(
            "PORT=8080\nSECRET=new_secret_1234\nNEW_KEY=true\n",
            Some("PORT=3000\nSECRET=old_sec\nLEGACY_VAR=abc\n"),
        );
        assert_eq!(diff_lines[0].kind, DiffKind::Changed);
        assert!(diff_lines
            .iter()
            .any(|d| d.key == "LEGACY_VAR" && d.kind == DiffKind::Removed));

        let secret_line = diff_lines.iter().find(|d| d.key == "SECRET").unwrap();
        let masked_row = format_diff_entry(secret_line, true);
        assert!(!masked_row.old_diff.contains("old_sec"));
        assert!(!masked_row.new_diff.contains("new_secret_1234"));
        assert!(masked_row.change_hint.contains("masked"));

        let visible_row = format_diff_entry(secret_line, false);
        assert_eq!(visible_row.old_prefix, "");
        assert!(visible_row.new_diff.contains("new_secret_1234"));

        let port_line = diff_lines.iter().find(|d| d.key == "PORT").unwrap();
        let port_masked = format_diff_entry(port_line, true);
        // Safe numeric literal stays readable even while masked is active
        assert_eq!(port_masked.old_diff, "3000");
        assert_eq!(port_masked.new_diff, "8080");

        let bool_span = split_value_diff("false", "true");
        assert_eq!(bool_span.common_prefix, "");
        assert_eq!(bool_span.common_suffix, "");
        assert_eq!(bool_span.old_diff, "false");
        assert_eq!(bool_span.new_diff, "true");
    }

    #[test]
    fn test_fingerprints_detect_realtime_file_changes() {
        let root = temp_dir("realtime_fp");
        let env_path = root.join(".env");
        fs::write(&env_path, "A=1\n").unwrap();

        let fp1 = compute_pack_tree_fingerprint(&root, false).unwrap();
        assert_eq!(fp1.len(), 1);

        // Delete file -> fingerprint shrinks
        fs::remove_file(&env_path).unwrap();
        let fp2 = compute_pack_tree_fingerprint(&root, false).unwrap();
        assert!(fp2.is_empty());

        // Restore file -> fingerprint reflects recreated file
        fs::write(&env_path, "A=222\n").unwrap();
        let fp3 = compute_pack_tree_fingerprint(&root, false).unwrap();
        assert_eq!(fp3.len(), 1);
        assert_ne!(fp1, fp3);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_aes256_encrypted_pack_inspect_and_restore() {
        let root = temp_dir("aes256_zip");
        let src = root.join("vault-app");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join(".env"), "PORT=4000\nAPI_KEY=aes_secret_token\n").unwrap();

        let zip_path = root.join("locked.zip");
        let selected = vec![".env".to_string()];
        let manifest = pack_env_files_with_options(&src, &selected, &zip_path, Some("hunter2!"))
            .expect("pack encrypted");
        assert_eq!(manifest.total_files, 1);

        let target = root.join("target");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join(".env"), "PORT=3000\nAPI_KEY=old_token\n").unwrap();

        // Missing password prompts lock state without failing
        let locked = inspect_zip_for_restore_with_password(&zip_path, Some(&target), None).unwrap();
        assert!(locked.is_encrypted);
        assert!(locked.password_required);
        assert!(!locked.wrong_password);
        assert_eq!(locked.entries.len(), 1);
        assert!(locked.entries[0].exists);
        assert!(locked.entries[0].diff_lines.is_empty());

        // Wrong password sets wrong_password flag safely
        let bad =
            inspect_zip_for_restore_with_password(&zip_path, Some(&target), Some("nope")).unwrap();
        assert!(bad.is_encrypted);
        assert!(bad.password_required);
        assert!(bad.wrong_password);

        // Correct password unlocks manifest + diffs
        let unlocked =
            inspect_zip_for_restore_with_password(&zip_path, Some(&target), Some("hunter2!"))
                .unwrap();
        assert!(unlocked.is_encrypted);
        assert!(!unlocked.password_required);
        assert!(!unlocked.wrong_password);
        assert_eq!(unlocked.manifest.unwrap().project_name, "vault-app");
        assert!(unlocked.entries[0]
            .diff_lines
            .iter()
            .any(|d| d.key == "API_KEY" && d.kind == DiffKind::Changed));

        // Restore with wrong password fails before modifying disk
        assert!(restore_env_files_with_options(
            &zip_path,
            &target,
            &selected,
            true,
            Some("wrong"),
            false,
        )
        .is_err());
        assert_eq!(
            fs::read_to_string(target.join(".env")).unwrap(),
            "PORT=3000\nAPI_KEY=old_token\n"
        );

        // Restore with correct password + backup writes new file and preserves old one
        let outcome = restore_env_files_with_options(
            &zip_path,
            &target,
            &selected,
            true,
            Some("hunter2!"),
            true,
        )
        .unwrap();
        assert_eq!(outcome.restored_count, 1);
        let backup_zip = outcome.backup_zip_path.expect("backup zip expected");
        assert!(backup_zip.exists());
        assert_eq!(
            fs::read_to_string(target.join(".env")).unwrap(),
            "PORT=4000\nAPI_KEY=aes_secret_token\n"
        );

        // Inspect backup zip verifies pre-overwrite file was preserved
        let (_, backup_entries) = inspect_zip_for_restore(&backup_zip, None).unwrap();
        assert_eq!(backup_entries.len(), 1);
        assert!(backup_entries[0]
            .diff_lines
            .iter()
            .any(|d| d.key == "API_KEY" && d.new_value.as_deref() == Some("old_token")));

        let _ = fs::remove_dir_all(&root);
    }
}
