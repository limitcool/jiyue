//! Cross-platform single-instance IPC over loopback TCP + authenticated lock file.
//!
//! When a primary instance is running, secondary invocations (such as clicking a `.md` file in
//! Explorer or invoking a `jiyue://` URI) forward their `args` and `cwd` to the running window
//! instead of spawning a second competing window on the same vault.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(250);
const IO_TIMEOUT: Duration = Duration::from_millis(600);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstancePayload {
    pub args: Vec<String>,
    pub cwd: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LockFile {
    port: u16,
    token: String,
    pid: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct WireMessage {
    token: String,
    args: Vec<String>,
    cwd: String,
}

pub struct InstanceGuard {
    lock_path: PathBuf,
    token: String,
    pid: u32,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        remove_lock_for_pid(&self.lock_path, self.pid, Some(&self.token));
    }
}

/// Removes `lock_path` when its JSON payload matches `pid` (and `token` if provided).
pub fn remove_lock_for_pid(lock_path: &Path, pid: u32, token: Option<&str>) {
    if let Ok(raw) = fs::read_to_string(lock_path)
        && let Ok(lock) = serde_json::from_str::<LockFile>(&raw)
        && lock.pid == pid
        && token.is_none_or(|expected| lock.token == expected)
    {
        let _ = fs::remove_file(lock_path);
    }
}

pub fn default_lock_path() -> PathBuf {
    jiyue_core::platform::cache_dir().join("instance.lock")
}

/// Attempts to forward `payload` to an already-running primary instance.
/// Returns `true` only when the running instance authenticated the token and acknowledged `OK`.
pub fn try_forward(lock_path: &Path, payload: &InstancePayload) -> bool {
    let Ok(raw) = fs::read_to_string(lock_path) else {
        return false;
    };
    let Ok(lock) = serde_json::from_str::<LockFile>(&raw) else {
        return false;
    };
    let addr: SocketAddr = ([127, 0, 0, 1], lock.port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    let msg = WireMessage {
        token: lock.token,
        args: payload.args.clone(),
        cwd: payload.cwd.clone(),
    };
    let Ok(mut line) = serde_json::to_string(&msg) else {
        return false;
    };
    line.push('\n');
    if stream.write_all(line.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }

    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut resp).is_ok() && resp.trim() == "OK"
}

impl InstanceGuard {
    /// Starts the loopback IPC listener and atomically publishes `lock_path`.
    pub fn start(lock_path: PathBuf) -> Option<(Self, Receiver<InstancePayload>)> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        let port = listener.local_addr().ok()?.port();
        let token = generate_token();
        let pid = std::process::id();

        if let Some(parent) = lock_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let lock = LockFile {
            port,
            token: token.clone(),
            pid,
        };
        let body = serde_json::to_string(&lock).ok()?;
        let tmp = lock_path.with_extension("lock.tmp");
        fs::write(&tmp, body.as_bytes()).ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        if fs::rename(&tmp, &lock_path).is_err() {
            let _ = fs::remove_file(&tmp);
            return None;
        }

        let (tx, rx) = mpsc::channel();
        let expected_token = token.clone();
        if std::thread::Builder::new()
            .name("jiyue-ipc".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    let Ok(mut stream) = incoming else {
                        continue;
                    };
                    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
                    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
                    let mut line = String::new();
                    let read_ok = {
                        let mut reader = BufReader::new(&stream);
                        reader.read_line(&mut line).is_ok()
                    };
                    if !read_ok {
                        continue;
                    }
                    let Ok(msg) = serde_json::from_str::<WireMessage>(line.trim()) else {
                        continue;
                    };
                    if !constant_time_eq(&msg.token, &expected_token) {
                        let _ = stream.write_all(b"ERR\n");
                        continue;
                    }
                    let _ = stream.write_all(b"OK\n");
                    let _ = stream.flush();
                    if tx
                        .send(InstancePayload {
                            args: msg.args,
                            cwd: msg.cwd,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .is_err()
        {
            let _ = fs::remove_file(&lock_path);
            return None;
        }

        Some((
            Self {
                lock_path,
                token,
                pid,
            },
            rx,
        ))
    }
}

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seed = format!("{nanos}-{pid}-{:p}", &pid as *const u32);
    // Mix with blake3 from workspace via simple FNV/std if unavailable, or stack-address entropy.
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for (i, b) in seed.bytes().enumerate() {
        h1 ^= u64::from(b).wrapping_add(i as u64);
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= u64::from(b).rotate_left((i % 7) as u32);
        h2 = h2.wrapping_mul(0x9e3779b97f4a7c15);
    }
    format!("{h1:016x}{h2:016x}")
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_lock(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("jiyue-ipc-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("instance.lock")
    }

    #[test]
    fn forward_delivers_payload_and_rejects_wrong_token() {
        let lock = temp_lock("ok");
        let (guard, rx) = InstanceGuard::start(lock.clone()).expect("start guard");

        let payload = InstancePayload {
            args: vec!["jiyue://daily".into()],
            cwd: "D:\\vault".into(),
        };
        assert!(try_forward(&lock, &payload));
        let received = rx.recv_timeout(Duration::from_secs(1)).expect("receive");
        assert_eq!(received, payload);

        // Wrong token lock fails forwarding
        let parsed: LockFile = serde_json::from_str(&fs::read_to_string(&lock).unwrap()).unwrap();
        let bad_lock = lock.with_extension("bad");
        fs::write(
            &bad_lock,
            serde_json::to_string(&LockFile {
                port: parsed.port,
                token: "wrong-token".into(),
                pid: parsed.pid,
            })
            .unwrap(),
        )
        .unwrap();
        assert!(!try_forward(&bad_lock, &payload));

        drop(guard);
        assert!(!lock.exists(), "drop cleans up own lock file");
        let _ = fs::remove_dir_all(lock.parent().unwrap());
    }

    #[test]
    fn stale_lock_file_returns_false_and_allows_takeover() {
        let lock = temp_lock("stale");
        fs::write(&lock, r#"{"port":9,"token":"dead","pid":999999}"#).unwrap();
        let payload = InstancePayload {
            args: vec![],
            cwd: String::new(),
        };
        assert!(!try_forward(&lock, &payload));
        let (_guard, _rx) = InstanceGuard::start(lock.clone()).expect("takeover");
        assert!(try_forward(&lock, &payload));
        let _ = fs::remove_dir_all(lock.parent().unwrap());
    }
}
