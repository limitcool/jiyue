//! One-time LAN QR remote unlock session.
//!
//! When the user switches to the "手机扫码" tab on the lock screen, this module starts a tiny
//! single-use `std::net::TcpListener` on an ephemeral port with a fresh 128-bit token and a
//! 120-second expiry. Scanning the QR code on the same LAN opens a minimal confirmation page;
//! tapping "确认解锁" consumes the token and signals the desktop lock screen to unlock.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use qrcode::{Color, QrCode};

pub const SESSION_TTL: Duration = Duration::from_secs(120);

/// Active LAN QR unlock session owned by `LockState`. Dropping it shuts the listener down.
pub struct RemoteUnlockSession {
    pub url: String,
    pub qr_size: usize,
    /// Row-major `qr_size * qr_size` dark module flags.
    pub qr_modules: Vec<bool>,
    pub expires_at: Instant,
    unlocked: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for RemoteUnlockSession {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl RemoteUnlockSession {
    pub fn start() -> Result<Self, String> {
        let lan_ip = detect_lan_ip().ok_or_else(|| crate::t!("sec-err-no-lan-ip"))?;
        let listener =
            TcpListener::bind("0.0.0.0:0").map_err(|e| format!("LAN listener bind failed: {e}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("LAN listener nonblocking failed: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("LAN listener local_addr failed: {e}"))?
            .port();

        let token = jiyue_core::enc::random_token_url(16).map_err(|e| e.to_string())?;

        let url = format!("http://{lan_ip}:{port}/unlock?t={token}");
        let code = QrCode::new(url.as_bytes()).map_err(|e| format!("QR encode failed: {e}"))?;
        let qr_size = code.width();
        let qr_modules: Vec<bool> = code
            .to_colors()
            .into_iter()
            .map(|c| c == Color::Dark)
            .collect();

        let unlocked = Arc::new(AtomicBool::new(false));
        let cancelled = Arc::new(AtomicBool::new(false));
        let expires_at = Instant::now() + SESSION_TTL;

        let th_unlocked = Arc::clone(&unlocked);
        let th_cancelled = Arc::clone(&cancelled);
        let th_token = token.clone();
        thread::Builder::new()
            .name("jiyue-remote-unlock".into())
            .spawn(move || {
                serve_loop(
                    listener,
                    &th_token,
                    port,
                    &lan_ip.to_string(),
                    expires_at,
                    &th_unlocked,
                    &th_cancelled,
                );
            })
            .map_err(|e| format!("LAN unlock thread failed: {e}"))?;

        Ok(Self {
            url,
            qr_size,
            qr_modules,
            expires_at,
            unlocked,
            cancelled,
        })
    }

    pub fn is_unlocked(&self) -> bool {
        self.unlocked.load(Ordering::SeqCst)
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    pub fn remaining_secs(&self) -> u64 {
        self.expires_at
            .saturating_duration_since(Instant::now())
            .as_secs()
    }
}

fn detect_lan_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    // No packet is sent on UDP connect; the OS simply selects the outbound LAN interface.
    let _ = sock.connect("1.1.1.1:80");
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_unspecified() || ip.is_loopback() {
        None
    } else {
        Some(ip)
    }
}

fn serve_loop(
    listener: TcpListener,
    token: &str,
    port: u16,
    lan_ip: &str,
    expires_at: Instant,
    unlocked: &AtomicBool,
    cancelled: &AtomicBool,
) {
    while !cancelled.load(Ordering::SeqCst) && !unlocked.load(Ordering::SeqCst) {
        if Instant::now() >= expires_at {
            break;
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                if handle_request(&mut stream, token, port, lan_ip) {
                    unlocked.store(true, Ordering::SeqCst);
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(150));
            }
        }
    }
}

fn is_allowed_host(host: &str, lan_ip: &str, port: u16) -> bool {
    let expected_lan = format!("{lan_ip}:{port}");
    let expected_lo = format!("127.0.0.1:{port}");
    let expected_lh = format!("localhost:{port}");
    host.eq_ignore_ascii_case(&expected_lan)
        || host.eq_ignore_ascii_case(&expected_lo)
        || host.eq_ignore_ascii_case(&expected_lh)
}

fn css_hex(c: u32) -> String {
    format!("#{:06x}", c >> 8)
}

fn css_rgba(c: u32) -> String {
    let r = (c >> 24) & 0xff;
    let g = (c >> 16) & 0xff;
    let b = (c >> 8) & 0xff;
    let a = (c & 0xff) as f32 / 255.0;
    format!("rgba({r},{g},{b},{a:.2})")
}

fn css_rgba_alpha(c: u32, a: f32) -> String {
    let r = (c >> 24) & 0xff;
    let g = (c >> 16) & 0xff;
    let b = (c >> 8) & 0xff;
    format!("rgba({r},{g},{b},{a:.2})")
}

fn remote_page_css() -> &'static str {
    static CSS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CSS.get_or_init(|| {
        use crate::theme::theme_tokens::{INK, PAPER};
        let ac_line_a = 0x47 as f32 / 255.0;
        let vars = format!(
            ":root{{\
--bg-l:{};--card-l:{};--border-l:{};--tx-l:{};--tx2-l:{};\
--ac-l:{};--ac-soft-l:{};--ac-line-l:{};--ac-on-l:{};\
--ok-l:{};--ok-soft-l:{};--err-l:{};--err-soft-l:{};\
--bg-d:{};--card-d:{};--border-d:{};--tx-d:{};--tx2-d:{};\
--ac-d:{};--ac-soft-d:{};--ac-line-d:{};--ac-on-d:{};\
--ok-d:{};--ok-soft-d:{};--err-d:{};--err-soft-d:{};\
--bg:var(--bg-l);--card:var(--card-l);--border:var(--border-l);--tx:var(--tx-l);--tx2:var(--tx2-l);\
--ac:var(--ac-l);--ac-soft:var(--ac-soft-l);--ac-line:var(--ac-line-l);--ac-on:var(--ac-on-l);\
--ok:var(--ok-l);--ok-soft:var(--ok-soft-l);--err:var(--err-l);--err-soft:var(--err-soft-l);\
color-scheme:light dark;accent-color:var(--ac)}}",
            css_hex(PAPER.surface),
            css_hex(PAPER.elevated),
            css_rgba(PAPER.border_default),
            css_hex(PAPER.fg_primary),
            css_hex(PAPER.fg_secondary),
            css_hex(PAPER.accent_default),
            css_rgba(PAPER.accent_soft),
            css_rgba_alpha(PAPER.accent_default, ac_line_a),
            css_hex(PAPER.accent_on_accent),
            css_hex(PAPER.status_ok),
            css_rgba(PAPER.status_ok_soft),
            css_hex(PAPER.status_danger),
            css_rgba(PAPER.status_danger_soft),
            css_hex(INK.surface),
            css_hex(INK.elevated),
            css_rgba(INK.border_default),
            css_hex(INK.fg_primary),
            css_hex(INK.fg_secondary),
            css_hex(INK.accent_default),
            css_rgba(INK.accent_soft),
            css_rgba_alpha(INK.accent_default, ac_line_a),
            css_hex(INK.accent_on_accent),
            css_hex(INK.status_ok),
            css_rgba(INK.status_ok_soft),
            css_hex(INK.status_danger),
            css_rgba(INK.status_danger_soft),
        );
        format!(
            "{vars}\
@media(prefers-color-scheme:dark){{:root{{\
--bg:var(--bg-d);--card:var(--card-d);--border:var(--border-d);--tx:var(--tx-d);--tx2:var(--tx2-d);\
--ac:var(--ac-d);--ac-soft:var(--ac-soft-d);--ac-line:var(--ac-line-d);--ac-on:var(--ac-on-d);\
--ok:var(--ok-d);--ok-soft:var(--ok-soft-d);--err:var(--err-d);--err-soft:var(--err-soft-d)}}}}\
@supports(color:light-dark(white,black)){{:root{{\
--bg:light-dark(var(--bg-l),var(--bg-d));--card:light-dark(var(--card-l),var(--card-d));\
--border:light-dark(var(--border-l),var(--border-d));--tx:light-dark(var(--tx-l),var(--tx-d));\
--tx2:light-dark(var(--tx2-l),var(--tx2-d));--ac:light-dark(var(--ac-l),var(--ac-d));\
--ac-soft:light-dark(var(--ac-soft-l),var(--ac-soft-d));--ac-line:light-dark(var(--ac-line-l),var(--ac-line-d));\
--ac-on:light-dark(var(--ac-on-l),var(--ac-on-d));--ok:light-dark(var(--ok-l),var(--ok-d));\
--ok-soft:light-dark(var(--ok-soft-l),var(--ok-soft-d));--err:light-dark(var(--err-l),var(--err-d));\
--err-soft:light-dark(var(--err-soft-l),var(--err-soft-d))}}}}\
*{{box-sizing:border-box}}\
body{{margin:0;min-block-size:100svh;display:grid;place-items:center;\
padding:max(1.25rem,env(safe-area-inset-top)) max(1.25rem,env(safe-area-inset-right)) \
max(1.25rem,env(safe-area-inset-bottom)) max(1.25rem,env(safe-area-inset-left));\
background:var(--bg);color:var(--tx);font-family:system-ui,-apple-system,'PingFang SC','Segoe UI',sans-serif;\
font-size:1rem;line-height:1.55;overflow-wrap:break-word}}\
.card{{inline-size:min(100%,23rem);padding:1.75rem 1.5rem;border-radius:1.125rem;\
background:var(--card);border:1px solid var(--border);\
box-shadow:0 12px 32px rgba(0,0,0,.09);text-align:center}}\
.badge{{display:inline-flex;align-items:center;justify-content:center;inline-size:3.25rem;block-size:3.25rem;\
border-radius:0.875rem;margin-block-end:1rem;border:1px solid var(--ac-line);background:var(--ac-soft);color:var(--ac)}}\
.badge.ok{{background:var(--ok-soft);border-color:var(--ok);color:var(--ok)}}\
.badge.err{{background:var(--err-soft);border-color:var(--err);color:var(--err)}}\
.pill{{display:inline-flex;align-items:center;gap:0.375rem;padding:0.25rem 0.65rem;border-radius:999px;\
font-size:0.75rem;font-weight:600;background:var(--ac-soft);color:var(--ac);margin-block-end:0.75rem}}\
h1{{margin:0 0 0.5rem;font-size:1.35rem;font-weight:650;line-height:1.3;text-wrap:balance}}\
p{{margin:0 0 1.5rem;font-size:0.9rem;color:var(--tx2);text-wrap:pretty}}\
button{{inline-size:100%;min-block-size:3rem;padding:0.75rem 1rem;border:0;border-radius:0.75rem;\
background:var(--ac);color:var(--ac-on);font:600 1rem/1.2 inherit;cursor:pointer;\
transition:transform .12s ease,opacity .15s ease}}\
button:active{{transform:scale(.985)}}button:disabled{{opacity:.65;cursor:wait}}\
.foot{{margin-block-start:1rem;margin-block-end:0;font-size:0.78rem;color:var(--tx2)}}"
        )
    })
}

const SHIELD_SVG: &str = "<svg width='26' height='26' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 3a12 12 0 0 0 8.5 3a12 12 0 0 1 -8.5 15a12 12 0 0 1 -8.5 -15a12 12 0 0 0 8.5 -3'/></svg>";
const CHECK_SVG: &str = "<svg width='26' height='26' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M5 12l5 5l10 -10'/></svg>";
const ALERT_SVG: &str = "<svg width='26' height='26' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 9v4'/><path d='M10.363 3.591l-8.106 13.534a1.914 1.914 0 0 0 1.636 2.871h16.214a1.914 1.914 0 0 0 1.636 -2.87l-8.106 -13.536a1.914 1.914 0 0 0 -3.274 0z'/><path d='M12 16h.01'/></svg>";

fn render_remote_page(title: &str, inner_html: &str) -> String {
    format!(
        "<!doctype html><html lang='zh-CN'><head>\
<meta charset='utf-8'>\
<meta name='viewport' content='width=device-width,initial-scale=1,viewport-fit=cover'>\
<meta name='color-scheme' content='light dark'>\
<title>{title}</title><style>{css}</style></head>\
<body><main class='card'>{inner_html}</main></body></html>",
        css = remote_page_css()
    )
}

fn handle_request(stream: &mut TcpStream, token: &str, port: u16, lan_ip: &str) -> bool {
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return false,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let Some(first) = req.lines().next() else {
        return false;
    };
    // Guard against DNS rebinding: Host header must match the local listener.
    let host_ok = req
        .lines()
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case("host").then(|| v.trim())
        })
        .is_some_and(|h| is_allowed_host(h, lan_ip, port));
    if !host_ok {
        let html = render_remote_page(
            "Jiyue Unlock",
            &format!(
                "<div class='badge err'>{ALERT_SVG}</div><h1>403 Forbidden</h1><p>Host header rejected.</p>"
            ),
        );
        respond(stream, "403 Forbidden", &html);
        return false;
    }
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let provided = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("t="))
        .unwrap_or("");
    let body_token = req
        .split("\r\n\r\n")
        .nth(1)
        .and_then(|body| body.split('&').find_map(|kv| kv.strip_prefix("t=")))
        .unwrap_or("");
    let ok_token = constant_eq(provided, token) || constant_eq(body_token, token);

    if path != "/unlock" || !ok_token {
        let heading = "链接无效或已过期"; // i18n-allow-cjk: standalone phone confirmation HTML
        let sub = "请回到电脑端刷新二维码后重新扫描 / Link invalid or expired"; // i18n-allow-cjk: standalone phone confirmation HTML
        let html = render_remote_page(
            "Jiyue Unlock",
            &format!("<div class='badge err'>{ALERT_SVG}</div><h1>{heading}</h1><p>{sub}</p>"),
        );
        respond(stream, "403 Forbidden", &html);
        return false;
    }

    if method == "POST" {
        let heading = "已发送解锁确认"; // i18n-allow-cjk: standalone phone confirmation HTML
        let sub = "电脑端霁月正在解锁，可以关闭此页面。/ Desktop Jiyue is unlocking."; // i18n-allow-cjk: standalone phone confirmation HTML
        let html = render_remote_page(
            "Jiyue Unlocked",
            &format!("<div class='badge ok'>{CHECK_SVG}</div><h1>{heading}</h1><p>{sub}</p>"),
        );
        respond(stream, "200 OK", &html);
        return true;
    }

    let pill = "局域网一次性确认 · LAN One-Time"; // i18n-allow-cjk: standalone phone confirmation HTML
    let heading = "确认解锁桌面端霁月？"; // i18n-allow-cjk: standalone phone confirmation HTML
    let sub = "仅限当前局域网内单次生效，确认后令牌立即作废。"; // i18n-allow-cjk: standalone phone confirmation HTML
    let btn_text = "确认解锁 / Unlock"; // i18n-allow-cjk: standalone phone confirmation HTML
    let foot = "如非本人操作，直接关闭此页面即可"; // i18n-allow-cjk: standalone phone confirmation HTML
    let html = render_remote_page(
        "Jiyue Unlock",
        &format!(
            "<div class='badge'>{SHIELD_SVG}</div>\
<div class='pill'>{pill}</div>\
<h1>{heading}</h1><p>{sub}</p>\
<form method='POST' action='/unlock?t={token}' onsubmit=\"var b=this.querySelector('button');if(b){{b.disabled=true;}}\">\
<input type='hidden' name='t' value='{token}'>\
<button type='submit'>{btn_text}</button>\
</form><p class='foot'>{foot}</p>"
        ),
    );
    respond(stream, "200 OK", &html);
    false
}

fn constant_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        d |= x ^ y;
    }
    d == 0
}

fn respond(stream: &mut TcpStream, status: &str, html: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_req(addr: &str, method: &str, path: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(addr).expect("connect to LAN unlock listener");
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .expect("timeout");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(req.as_bytes()).expect("write req");
        let mut resp = String::new();
        stream.read_to_string(&mut resp).expect("read resp");
        resp
    }

    #[test]
    fn remote_unlock_http_end_to_end_single_use() {
        let sess = RemoteUnlockSession::start().expect("start session");
        assert!(!sess.is_unlocked());
        assert!(!sess.is_expired());
        assert_eq!(sess.qr_modules.len(), sess.qr_size * sess.qr_size);

        let url = sess.url.strip_prefix("http://").expect("http url");
        let (addr, path_q) = url.split_once('/').expect("addr/path");
        let path_q = format!("/{path_q}");
        let token = path_q.split("t=").nth(1).expect("token");

        // Wrong token rejected with 403
        let r_bad = http_req(addr, "GET", "/unlock?t=wrong-token", "");
        assert!(r_bad.starts_with("HTTP/1.1 403"), "{r_bad}");
        assert!(!sess.is_unlocked());

        // DNS-rebinding Host header rejected with 403
        assert!(!is_allowed_host("evil.example:80", "192.168.1.5", 80));
        assert!(is_allowed_host("192.168.1.5:80", "192.168.1.5", 80));
        assert!(is_allowed_host("127.0.0.1:80", "192.168.1.5", 80));

        // Valid GET returns confirmation HTML form without unlocking
        let r_get = http_req(addr, "GET", &path_q, "");
        assert!(r_get.starts_with("HTTP/1.1 200"), "{r_get}");
        assert!(r_get.contains("method='POST'"), "{r_get}");
        assert!(!sess.is_unlocked());

        // Valid POST confirms unlock and flips atomic flag
        let r_post = http_req(addr, "POST", &path_q, &format!("t={token}"));
        assert!(r_post.starts_with("HTTP/1.1 200"), "{r_post}");

        let mut ok = false;
        for _ in 0..30 {
            if sess.is_unlocked() {
                ok = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(ok, "session should be marked unlocked after valid POST");
    }

    #[test]
    fn remote_css_tracks_ssot_theme_tokens() {
        let css = remote_page_css();
        assert!(css.contains("#faf8f3"), "missing PAPER.surface: {css}");
        assert!(
            css.contains("#1b7566"),
            "missing PAPER.accent_default: {css}"
        );
        assert!(css.contains("#0f141e"), "missing INK.surface: {css}");
        assert!(css.contains("#5aa9ff"), "missing INK.accent_default: {css}");
    }
}
