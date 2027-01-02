//! Cross-platform HTML clipboard writing (`CF_HTML` on Windows, `osascript` on macOS,
//! `wl-copy`/`xclip` on Unix/Linux) with plain-text fallback.

/// Formats an HTML fragment as a Windows `CF_HTML` (`HTML Format`) payload with exact
/// 10-digit zero-padded UTF-8 byte offsets per Microsoft's HTML Clipboard Format specification.
pub fn format_win_cf_html(fragment: &str) -> String {
    const PREFIX: &str = "<html><body>\r\n<!--StartFragment-->";
    const SUFFIX: &str = "<!--EndFragment-->\r\n</body></html>\r\n";

    // Fixed header length: every offset is formatted to exactly 10 ASCII digits.
    let dummy_header = format!(
        "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
        0, 0, 0, 0
    );
    let start_html = dummy_header.len();
    let start_fragment = start_html + PREFIX.len();
    let end_fragment = start_fragment + fragment.len();
    let end_html = end_fragment + SUFFIX.len();

    let mut out = String::with_capacity(end_html);
    out.push_str(&format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_fragment:010}\r\nEndFragment:{end_fragment:010}\r\n"
    ));
    out.push_str(PREFIX);
    out.push_str(fragment);
    out.push_str(SUFFIX);
    out
}

/// Writes `html_fragment` to the system clipboard alongside `plain_fallback`.
///
/// - Windows: native Win32 `HTML Format` (`CF_HTML`) + `CF_UNICODETEXT`.
/// - macOS: temp files + `osascript` writing `«class HTML»` and `«class utf8»`, falling back to
///   GPUI plain-text clipboard if `osascript` fails.
/// - Linux/Unix: pipes `text/html` to `wl-copy` or `xclip`, falling back to GPUI plain-text
///   clipboard when neither tool succeeds.
pub fn write_html_to_clipboard(
    html_fragment: &str,
    plain_fallback: &str,
    cx: &mut gpui::App,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = cx;
        let cf_html = format_win_cf_html(html_fragment);
        win32::write_cf_html_and_text(&cf_html, plain_fallback)
    }

    #[cfg(target_os = "macos")]
    {
        if macos::write_html_via_osascript(html_fragment, plain_fallback).is_err() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(plain_fallback.to_string()));
        }
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if unix::write_html_via_cli(html_fragment).is_err() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(plain_fallback.to_string()));
        }
        Ok(())
    }
}

#[cfg(windows)]
mod win32 {
    use core::ffi::c_void;
    use std::ptr;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
        fn RegisterClipboardFormatW(lpsz_format: *const u16) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    }

    struct ClipboardGuard;

    impl ClipboardGuard {
        fn open() -> Result<Self, String> {
            // Brief retry handles transient locks from IMEs or clipboard managers.
            for attempt in 0..3 {
                if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                    return Ok(Self);
                }
                if attempt < 2 {
                    std::thread::sleep(std::time::Duration::from_millis(12));
                }
            }
            Err("OpenClipboard failed".to_string())
        }
    }

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    fn set_global_bytes(format: u32, bytes: &[u8]) -> Result<(), String> {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if hmem.is_null() {
            return Err("GlobalAlloc failed".to_string());
        }
        let dst = unsafe { GlobalLock(hmem) };
        if dst.is_null() {
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err("GlobalLock failed".to_string());
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(hmem);
        }
        let result = unsafe { SetClipboardData(format, hmem) };
        if result.is_null() {
            // Caller retains ownership only when SetClipboardData fails.
            unsafe {
                let _ = GlobalFree(hmem);
            }
            return Err(format!("SetClipboardData failed for format {format}"));
        }
        Ok(())
    }

    pub fn write_cf_html_and_text(cf_html: &str, plain_text: &str) -> Result<(), String> {
        let _guard = ClipboardGuard::open()?;
        if unsafe { EmptyClipboard() } == 0 {
            return Err("EmptyClipboard failed".to_string());
        }

        let fmt_name: Vec<u16> = "HTML Format"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let html_format = unsafe { RegisterClipboardFormatW(fmt_name.as_ptr()) };
        if html_format == 0 {
            return Err("RegisterClipboardFormatW(HTML Format) failed".to_string());
        }

        let mut html_bytes = Vec::with_capacity(cf_html.len() + 1);
        html_bytes.extend_from_slice(cf_html.as_bytes());
        html_bytes.push(0);
        set_global_bytes(html_format, &html_bytes)?;

        let wide: Vec<u16> = plain_text
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let text_bytes =
            unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
        set_global_bytes(CF_UNICODETEXT, text_bytes)?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::fs;
    use std::process::{Command, Stdio};
    use std::time::{SystemTime, UNIX_EPOCH};

    pub fn write_html_via_osascript(html_fragment: &str, plain_text: &str) -> Result<(), String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        let dir = std::env::temp_dir();
        let html_path = dir.join(format!("jiyue-clip-{pid}-{stamp}.html"));
        let text_path = dir.join(format!("jiyue-clip-{pid}-{stamp}.txt"));

        let html_doc = format!("<meta charset=\"utf-8\">{html_fragment}");
        let res = (|| -> Result<(), String> {
            fs::write(&html_path, html_doc.as_bytes()).map_err(|e| e.to_string())?;
            fs::write(&text_path, plain_text.as_bytes()).map_err(|e| e.to_string())?;

            let script = concat!(
                "on run argv\n",
                "  set htmlData to read (POSIX file (item 1 of argv)) as «class HTML»\n",
                "  set textData to read (POSIX file (item 2 of argv)) as «class utf8»\n",
                "  set the clipboard to {«class HTML»:htmlData, «class utf8»:textData}\n",
                "end run"
            );
            let status = Command::new("osascript")
                .arg("-e")
                .arg(script)
                .arg(&html_path)
                .arg(&text_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| e.to_string())?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("osascript exited with {status}"))
            }
        })();

        let _ = fs::remove_file(&html_path);
        let _ = fs::remove_file(&text_path);
        res
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod unix {
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn pipe_to_cmd(program: &str, args: &[&str], payload: &[u8]) -> Result<(), String> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(payload).map_err(|e| e.to_string())?;
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{program} exited with {status}"))
        }
    }

    pub fn write_html_via_cli(html_fragment: &str) -> Result<(), String> {
        let bytes = html_fragment.as_bytes();
        if pipe_to_cmd("wl-copy", &["--type", "text/html"], bytes).is_ok() {
            return Ok(());
        }
        pipe_to_cmd(
            "xclip",
            &["-selection", "clipboard", "-t", "text/html"],
            bytes,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_offset(header: &str, key: &str) -> usize {
        let line = header
            .lines()
            .find(|l| l.starts_with(key))
            .unwrap_or_else(|| panic!("missing header {key} in:\n{header}"));
        let val = &line[key.len()..];
        assert_eq!(val.len(), 10, "offset must be 10 zero-padded digits: {val}");
        val.parse::<usize>().expect("numeric offset")
    }

    #[test]
    fn win_cf_html_computes_exact_utf8_byte_offsets_for_cjk_and_emoji() {
        let fragment =
            "<section style=\"color:#0f766e;\"><p>你好，霁月！🚀 测试中文 UTF-8 偏移</p></section>";
        let cf = format_win_cf_html(fragment);
        let bytes = cf.as_bytes();

        let start_html = parse_offset(&cf, "StartHTML:");
        let end_html = parse_offset(&cf, "EndHTML:");
        let start_fragment = parse_offset(&cf, "StartFragment:");
        let end_fragment = parse_offset(&cf, "EndFragment:");

        assert_eq!(start_html, 105);
        assert_eq!(end_html, bytes.len());
        assert!(start_html < start_fragment);
        assert!(start_fragment < end_fragment);
        assert!(end_fragment < end_html);

        assert!(bytes[start_html..end_html].starts_with(b"<html><body>\r\n"));
        assert!(bytes[start_html..end_html].ends_with(b"</body></html>\r\n"));
        assert_eq!(&bytes[start_fragment..end_fragment], fragment.as_bytes());
        assert_eq!(
            &bytes[start_fragment - "<!--StartFragment-->".len()..start_fragment],
            b"<!--StartFragment-->"
        );
        assert_eq!(
            &bytes[end_fragment..end_fragment + "<!--EndFragment-->".len()],
            b"<!--EndFragment-->"
        );
    }

    #[test]
    fn win_cf_html_handles_empty_fragment() {
        let cf = format_win_cf_html("");
        let start_fragment = parse_offset(&cf, "StartFragment:");
        let end_fragment = parse_offset(&cf, "EndFragment:");
        assert_eq!(start_fragment, end_fragment);
        assert_eq!(parse_offset(&cf, "EndHTML:"), cf.len());
    }
}
