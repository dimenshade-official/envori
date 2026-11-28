use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns a clean user-facing display path without the Windows `\\?\` UNC verbatim prefix.
pub fn clean_display_path(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_string_lossy();
    let stripped = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", unc)
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.into_owned()
    };

    #[cfg(target_os = "windows")]
    {
        stripped.replace('/', r"\")
    }
    #[cfg(not(target_os = "windows"))]
    {
        stripped
    }
}

/// Returns the parent directory display path of `path`, or `clean_display_path(path)` if no parent exists.
pub fn clean_parent_dir(path: &Path) -> String {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => clean_display_path(parent),
        _ => clean_display_path(path),
    }
}

/// Resolves the best existing path on disk for revealing in Explorer/file manager.
pub fn resolve_reveal_target(path: &Path) -> Option<(PathBuf, bool)> {
    if path.is_file() {
        return Some((path.to_path_buf(), true));
    }
    if path.is_dir() {
        return Some((path.to_path_buf(), false));
    }
    for anc in path.ancestors().skip(1) {
        if anc.is_dir() {
            return Some((anc.to_path_buf(), false));
        }
    }
    None
}

#[cfg(target_os = "windows")]
mod win_clipboard {
    use super::clean_display_path;
    use std::ffi::c_void;
    use std::path::Path;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const GMEM_ZEROINIT: u32 = 0x0040;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, hmem: *mut c_void) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(hmem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(hmem: *mut c_void) -> i32;
        fn GlobalFree(hmem: *mut c_void) -> *mut c_void;
    }

    struct ClipboardGuard;

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    fn alloc_global_bytes(data: &[u8]) -> Result<*mut c_void, String> {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, data.len()) };
        if hmem.is_null() {
            return Err("Failed to allocate Windows clipboard memory.".to_string());
        }
        let locked = unsafe { GlobalLock(hmem) };
        if locked.is_null() {
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err("Failed to lock Windows clipboard memory.".to_string());
        }
        unsafe {
            ptr::copy_nonoverlapping(data.as_ptr(), locked.cast::<u8>(), data.len());
            let _ = GlobalUnlock(hmem);
        }
        Ok(hmem)
    }

    fn set_clipboard_bytes(format: u32, data: &[u8]) -> Result<(), String> {
        let hmem = alloc_global_bytes(data)?;

        let mut opened = false;
        for _ in 0..8 {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
        if !opened {
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err(
                "Clipboard is currently busy in another application. Please try again.".to_string(),
            );
        }

        let _guard = ClipboardGuard;
        if unsafe { EmptyClipboard() } == 0 {
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err("Failed to clear Windows clipboard.".to_string());
        }

        let res = unsafe { SetClipboardData(format, hmem) };
        if res.is_null() {
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err("Failed to write data to Windows clipboard.".to_string());
        }
        Ok(())
    }

    pub fn copy_text(text: &str) -> Result<(), String> {
        let mut bytes = Vec::with_capacity((text.len() + 1) * 2);
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
        set_clipboard_bytes(CF_UNICODETEXT, &bytes)
    }

    pub fn copy_file(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("File not found on disk: {}", path.display()));
        }
        let clean = clean_display_path(path);
        // Win32 DROPFILES header: pFiles (u32=20), pt.x (i32=0), pt.y (i32=0), fNC (i32=0), fWide (i32=1)
        let mut bytes = Vec::with_capacity(20 + (clean.len() + 2) * 2);
        bytes.extend_from_slice(&20u32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&1i32.to_le_bytes());
        for unit in clean.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        // Double null terminator for DROPFILES file list
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());

        set_clipboard_bytes(CF_HDROP, &bytes)
    }
}

pub fn escape_applescript_string(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn path_to_file_uri(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 8);
    encoded.push_str("file://");
    if !raw.starts_with('/') {
        encoded.push('/');
    }
    for byte in raw.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(*byte as char)
            }
            b => {
                use std::fmt::Write as _;
                let _ = write!(encoded, "%{:02X}", b);
            }
        }
    }
    encoded
}

#[cfg(unix)]
fn pipe_to_first_available_cmd(cmds: &[(&str, &[&str])], data: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut last_err = None;
    for (prog, args) in cmds {
        match Command::new(prog)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    if stdin.write_all(data).is_ok() {
                        drop(stdin);
                        if child.wait().is_ok_and(|s| s.success()) {
                            return Ok(());
                        }
                    }
                }
            }
            Err(err) => {
                last_err = Some(err.to_string());
            }
        }
    }
    let names: Vec<&str> = cmds.iter().map(|(p, _)| *p).collect();
    Err(format!(
        "Clipboard tool unavailable ({}): {}",
        names.join("/"),
        last_err.unwrap_or_else(|| "command failed".to_string())
    ))
}

pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("Nothing to copy.".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        win_clipboard::copy_text(text)
    }
    #[cfg(target_os = "macos")]
    {
        pipe_to_first_available_cmd(&[("pbcopy", &[])], text.as_bytes())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        pipe_to_first_available_cmd(
            &[
                ("wl-copy", &[]),
                ("xclip", &["-selection", "clipboard"]),
                ("xsel", &["--clipboard", "--input"]),
            ],
            text.as_bytes(),
        )
    }
}

pub fn copy_file_to_clipboard(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("File not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        win_clipboard::copy_file(path)
    }
    #[cfg(target_os = "macos")]
    {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let escaped = escape_applescript_string(&canonical.to_string_lossy());
        let script = format!("set the clipboard to POSIX file \"{}\"", escaped);
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map_err(|e| format!("Failed to invoke osascript: {}", e))?;
        if status.success() {
            Ok(())
        } else {
            Err("macOS clipboard script exited with failure.".to_string())
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let uri_list = format!("{}\r\n", path_to_file_uri(path));
        pipe_to_first_available_cmd(
            &[
                ("wl-copy", &["--type", "text/uri-list"]),
                ("xclip", &["-selection", "clipboard", "-t", "text/uri-list"]),
            ],
            uri_list.as_bytes(),
        )
    }
}

pub fn open_in_explorer(path: &Path) -> Result<String, String> {
    let Some((target, is_file)) = resolve_reveal_target(path) else {
        return Err(format!("Path does not exist: {}", path.display()));
    };
    let clean = clean_display_path(&target);

    #[cfg(target_os = "windows")]
    {
        if is_file {
            Command::new("explorer.exe")
                .arg(format!("/select,{}", clean))
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {}", e))?;
        } else {
            Command::new("explorer.exe")
                .arg(&clean)
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {}", e))?;
        }
        Ok(clean)
    }
    #[cfg(target_os = "macos")]
    {
        if is_file {
            Command::new("open")
                .args(["-R", &clean])
                .spawn()
                .map_err(|e| format!("Failed to open Finder: {}", e))?;
        } else {
            Command::new("open")
                .arg(&clean)
                .spawn()
                .map_err(|e| format!("Failed to open Finder: {}", e))?;
        }
        Ok(clean)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let open_target = if is_file {
            target
                .parent()
                .map(clean_display_path)
                .unwrap_or_else(|| clean.clone())
        } else {
            clean.clone()
        };
        Command::new("xdg-open")
            .arg(&open_target)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {}", e))?;
        Ok(clean)
    }
}

pub fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn encode_utf16le_base64(text: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b2 & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn build_windows_toast_script(title: &str, body: &str) -> String {
    let x_title = xml_escape(title);
    let x_body = xml_escape(body);
    let ps_title = title.replace('\'', "''");
    let ps_body = body.replace('\'', "''");
    format!(
        "$appId = 'Envori.Desktop'\n\
         $regPath = 'HKCU:\\SOFTWARE\\Classes\\AppUserModelId\\Envori.Desktop'\n\
         if (-not (Test-Path $regPath)) {{ New-Item -Path $regPath -Force | Out-Null }}\n\
         Set-ItemProperty -Path $regPath -Name 'DisplayName' -Value 'Envori'\n\
         try {{\n\
           [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null\n\
           [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null\n\
           $x = New-Object Windows.Data.Xml.Dom.XmlDocument\n\
           $x.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{x_title}</text><text>{x_body}</text></binding></visual></toast>')\n\
           $t = [Windows.UI.Notifications.ToastNotification]::new($x)\n\
           [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($t)\n\
         }} catch {{\n\
           try {{\n\
             Add-Type -AssemblyName System.Windows.Forms\n\
             $n = New-Object System.Windows.Forms.NotifyIcon\n\
             $n.Icon = [System.Drawing.SystemIcons]::Information\n\
             $n.BalloonTipTitle = '{ps_title}'\n\
             $n.BalloonTipText = '{ps_body}'\n\
             $n.Visible = $true\n\
             $n.ShowBalloonTip(4000)\n\
             Start-Sleep -Milliseconds 4200\n\
             $n.Dispose()\n\
           }} catch {{}}\n\
         }}"
    )
}

pub fn send_os_notification(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = build_windows_toast_script(title, body);
        let encoded = encode_utf16le_base64(&script);
        std::thread::spawn(move || {
            let _ = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-EncodedCommand",
                    &encoded,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        });
    }
    #[cfg(target_os = "macos")]
    {
        let esc_body = escape_applescript_string(body);
        let esc_title = escape_applescript_string(title);
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc_body, esc_title
        );
        std::thread::spawn(move || {
            let _ = Command::new("osascript").args(["-e", &script]).output();
        });
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let title_owned = title.to_string();
        let body_owned = body.to_string();
        std::thread::spawn(move || {
            let _ = Command::new("notify-send")
                .args(["-a", "Envori", &title_owned, &body_owned])
                .output();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_display_path_and_reveal() {
        let cwd = std::env::current_dir().unwrap();
        let cleaned = clean_display_path(&cwd);
        assert!(!cleaned.starts_with(r"\\?\"));

        let missing = cwd.join("__nonexistent_envori_dir__").join(".env");
        let resolved = resolve_reveal_target(&missing).unwrap();
        assert_eq!(resolved.0, cwd);
        assert!(!resolved.1);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_win32_clipboard_text_and_file_drop() {
        use std::ffi::c_void;
        use std::ptr;

        #[link(name = "user32")]
        extern "system" {
            fn OpenClipboard(hwnd: *mut c_void) -> i32;
            fn GetClipboardData(format: u32) -> *mut c_void;
            fn CloseClipboard() -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalLock(hmem: *mut c_void) -> *mut c_void;
            fn GlobalUnlock(hmem: *mut c_void) -> i32;
        }

        let sample = r"C:\Users\FOXTE\เดสก์ท็อป\envori-clip-test.txt";
        copy_text_to_clipboard(sample).expect("copy text failed");
        unsafe {
            assert_ne!(OpenClipboard(ptr::null_mut()), 0);
            let h = GetClipboardData(13); // CF_UNICODETEXT
            assert!(!h.is_null());
            let ptr = GlobalLock(h).cast::<u16>();
            assert!(!ptr.is_null());
            let mut units = Vec::new();
            let mut idx = 0usize;
            loop {
                let u = *ptr.add(idx);
                if u == 0 {
                    break;
                }
                units.push(u);
                idx += 1;
            }
            let _ = GlobalUnlock(h);
            let _ = CloseClipboard();
            assert_eq!(String::from_utf16(&units).unwrap(), sample);
        }

        let temp_file = std::env::temp_dir().join("envori_ทดสอบ_clipboard.zip");
        std::fs::write(&temp_file, b"PK\x05\x06").unwrap();
        copy_file_to_clipboard(&temp_file).expect("copy file drop failed");
        unsafe {
            assert_ne!(OpenClipboard(ptr::null_mut()), 0);
            let h = GetClipboardData(15); // CF_HDROP
            assert!(!h.is_null());
            let ptr = GlobalLock(h).cast::<u8>();
            assert!(!ptr.is_null());
            let offset = u32::from_le_bytes([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)]) as usize;
            assert_eq!(offset, 20);
            let wide_ptr = ptr.add(offset).cast::<u16>();
            let mut units = Vec::new();
            let mut idx = 0usize;
            loop {
                let u = *wide_ptr.add(idx);
                if u == 0 {
                    break;
                }
                units.push(u);
                idx += 1;
            }
            let _ = GlobalUnlock(h);
            let _ = CloseClipboard();
            assert_eq!(
                String::from_utf16(&units).unwrap(),
                clean_display_path(&temp_file)
            );
        }
        let _ = std::fs::remove_file(&temp_file);
    }

    #[test]
    fn test_toast_script_escaping_and_base64() {
        assert_eq!(xml_escape("A & <B>'\"C"), "A &amp; &lt;B&gt;&apos;&quot;C");
        assert_eq!(encode_utf16le_base64("OK"), "TwBLAA==");
        let script = build_windows_toast_script("Envori", "Saved <test> & 'งาน'.zip");
        assert!(script.contains("&lt;test&gt; &amp; &apos;งาน&apos;.zip"));
        assert!(script.contains("Saved <test> & ''งาน''.zip"));
    }

    #[test]
    fn test_cross_platform_helpers() {
        assert_eq!(
            escape_applescript_string(r#"a\b "quote""#),
            r#"a\\b \"quote\""#
        );
        let uri = path_to_file_uri(Path::new("dir/my env archive.zip"));
        assert!(uri.starts_with("file://"));
        assert!(uri.contains("my%20env%20archive.zip"));
    }
}
