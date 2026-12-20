// SPDX-License-Identifier: GPL-3.0-or-later
//! Host side of the Pocketdroid Link v1 protocol: authentication, JSON-lines framing,
//! a small loopback TCP client and typed results.
//!
//! The protocol is specified in `docs/LINK_PROTOCOL.md`.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub const PROTOCOL_VERSION: u8 = 1;
pub const MAX_LINE_BYTES: usize = 1024 * 1024;
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
pub const DEFAULT_NOTIFICATION_LIMIT: u32 = 50;
pub const MAX_NOTIFICATION_LIMIT: u32 = 100;
pub const LINK_SOCKET: &str = "pocketdroid_link";
pub const LINK_PACKAGE: &str = "org.pocketdroid.link";

type HmacSha256 = Hmac<Sha256>;

/// Errors from the Link protocol, local transport or the remote app.
#[derive(Debug)]
pub enum LinkError {
    InvalidSecret(String),
    InvalidNonce(String),
    Auth,
    Protocol(String),
    LineTooLong,
    ConnectionClosed,
    Timeout,
    Remote { code: String, message: String },
    Io(io::Error),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::InvalidSecret(reason) => write!(f, "Invalid Link secret: {reason}"),
            LinkError::InvalidNonce(reason) => write!(f, "Invalid Link nonce: {reason}"),
            LinkError::Auth => write!(f, "Link authentication failed."),
            LinkError::Protocol(reason) => write!(f, "Link protocol error: {reason}"),
            LinkError::LineTooLong => write!(f, "A Link message was larger than 1 MiB."),
            LinkError::ConnectionClosed => write!(f, "The Link connection closed."),
            LinkError::Timeout => write!(f, "Link did not answer in time."),
            LinkError::Remote { code, message } => {
                if message.is_empty() {
                    write!(f, "Link app error: {code}")
                } else {
                    write!(f, "Link app error ({code}): {message}")
                }
            }
            LinkError::Io(error) => write!(f, "Link connection error: {error}"),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<io::Error> for LinkError {
    fn from(error: io::Error) -> Self {
        map_io(error)
    }
}

fn map_io(error: io::Error) -> LinkError {
    match error.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => LinkError::Timeout,
        _ => LinkError::Io(error),
    }
}

fn decode_hex_32(value: &str, what: &str) -> Result<[u8; 32], String> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(format!("{what} must be exactly 64 lowercase hex characters."));
    }
    let mut out = [0u8; 32];
    if hex::decode_to_slice(value, &mut out).is_err() {
        return Err(format!("{what} is not valid hex."));
    }
    Ok(out)
}

/// Decode the 64 lowercase hex secret into the raw 32-byte HMAC key.
pub fn decode_secret(secret_hex: &str) -> Result<[u8; 32], LinkError> {
    decode_hex_32(secret_hex, "The Link secret").map_err(LinkError::InvalidSecret)
}

/// Decode the 64 lowercase hex nonce into 32 bytes.
pub fn decode_nonce(nonce_hex: &str) -> Result<[u8; 32], LinkError> {
    decode_hex_32(nonce_hex, "The Link nonce").map_err(LinkError::InvalidNonce)
}

/// Generate a fresh 32-byte Link secret as 64 lowercase hex characters.
pub fn generate_secret_hex() -> String {
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    let mut bytes = Vec::with_capacity(32);
    bytes.extend_from_slice(first.as_bytes());
    bytes.extend_from_slice(second.as_bytes());
    hex::encode(bytes)
}

fn compute_mac(key: &[u8; 32], label: &[u8], nonce: &[u8; 32]) -> String {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts a 32-byte key");
    mac.update(label);
    mac.update(nonce);
    hex::encode(mac.finalize().into_bytes())
}

fn decode_mac(mac_hex: &str) -> Option<[u8; 32]> {
    if mac_hex.len() != 64 || !mac_hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    hex::decode_to_slice(mac_hex, &mut out).ok()?;
    Some(out)
}

fn verify_mac(key: &[u8; 32], label: &[u8], nonce: &[u8; 32], mac_hex: &str) -> bool {
    let Some(provided) = decode_mac(mac_hex) else {
        return false;
    };
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts a 32-byte key");
    mac.update(label);
    mac.update(nonce);
    mac.verify_slice(&provided).is_ok()
}

/// `HMAC-SHA256(secret, "host:" || nonce)` as lowercase hex.
pub fn host_mac(secret: &[u8; 32], nonce: &[u8; 32]) -> String {
    compute_mac(secret, b"host:", nonce)
}

/// `HMAC-SHA256(secret, "app:" || nonce)` as lowercase hex.
pub fn app_mac(secret: &[u8; 32], nonce: &[u8; 32]) -> String {
    compute_mac(secret, b"app:", nonce)
}

pub fn verify_host_mac(secret: &[u8; 32], nonce: &[u8; 32], mac_hex: &str) -> bool {
    verify_mac(secret, b"host:", nonce, mac_hex)
}

pub fn verify_app_mac(secret: &[u8; 32], nonce: &[u8; 32], mac_hex: &str) -> bool {
    verify_mac(secret, b"app:", nonce, mac_hex)
}

/// Read one newline-terminated UTF-8 JSON line, capped at [`MAX_LINE_BYTES`].
pub fn read_frame<R: BufRead>(reader: &mut R) -> Result<String, LinkError> {
    let mut out = Vec::new();
    loop {
        let consumed;
        let mut found = false;
        {
            let buf = reader.fill_buf().map_err(map_io)?;
            if buf.is_empty() {
                if out.is_empty() {
                    return Err(LinkError::ConnectionClosed);
                }
                return Err(LinkError::Protocol(
                    "Line did not end with a newline.".to_string(),
                ));
            }
            if let Some(position) = buf.iter().position(|&byte| byte == b'\n') {
                if out.len() + position > MAX_LINE_BYTES {
                    return Err(LinkError::LineTooLong);
                }
                out.extend_from_slice(&buf[..position]);
                consumed = position + 1;
                found = true;
            } else {
                if out.len() + buf.len() > MAX_LINE_BYTES {
                    return Err(LinkError::LineTooLong);
                }
                out.extend_from_slice(buf);
                consumed = buf.len();
            }
        }
        reader.consume(consumed);
        if found {
            break;
        }
    }
    if out.last() == Some(&b'\r') {
        out.pop();
    }
    String::from_utf8(out)
        .map_err(|_| LinkError::Protocol("Line is not valid UTF-8.".to_string()))
}

/// Write one compact JSON object as a newline-terminated UTF-8 line.
pub fn write_frame<W: Write>(writer: &mut W, value: &Value) -> Result<(), LinkError> {
    let mut data = serde_json::to_vec(value)
        .map_err(|error| LinkError::Protocol(format!("Could not encode JSON: {error}")))?;
    if data.len() + 1 > MAX_LINE_BYTES {
        return Err(LinkError::LineTooLong);
    }
    data.push(b'\n');
    writer.write_all(&data).map_err(map_io)?;
    writer.flush().map_err(map_io)
}

fn parse_frame(line: &str) -> Result<Value, LinkError> {
    serde_json::from_str(line)
        .map_err(|error| LinkError::Protocol(format!("Invalid JSON line: {error}")))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub protocol: u8,
    pub app: String,
    pub android: String,
    pub sdk: u32,
    pub notification_access: bool,
    pub usage_access: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub key: String,
    pub package: String,
    pub title: String,
    pub text: String,
    pub posted_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NotificationsResult {
    pub notifications: Vec<NotificationItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ForegroundResult {
    pub package: Option<String>,
}

/// Authenticated loopback client for the Link v1 protocol.
pub struct LinkClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    next_id: u64,
}

impl LinkClient {
    /// Connect to `127.0.0.1:<port>` and complete the mutual HMAC handshake.
    pub fn connect(port: u16, secret_hex: &str) -> Result<Self, LinkError> {
        Self::connect_with_timeout(port, secret_hex, DEFAULT_TIMEOUT)
    }

    /// Same as [`LinkClient::connect`] with an explicit timeout (mainly for tests).
    pub fn connect_with_timeout(
        port: u16,
        secret_hex: &str,
        timeout: Duration,
    ) -> Result<Self, LinkError> {
        let key = decode_secret(secret_hex)?;
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let stream = TcpStream::connect_timeout(&address, timeout).map_err(map_io)?;
        Self::handshake(stream, &key, timeout)
    }

    fn handshake(
        stream: TcpStream,
        key: &[u8; 32],
        timeout: Duration,
    ) -> Result<Self, LinkError> {
        stream.set_read_timeout(Some(timeout)).map_err(map_io)?;
        stream.set_write_timeout(Some(timeout)).map_err(map_io)?;
        let _ = stream.set_nodelay(true);
        let mut writer = stream.try_clone().map_err(map_io)?;
        let mut reader = BufReader::new(stream);

        let hello_line = read_frame(&mut reader)?;
        let hello = parse_frame(&hello_line)?;
        let hello_obj = hello
            .as_object()
            .ok_or_else(|| LinkError::Protocol("Hello is not a JSON object.".to_string()))?;
        if hello_obj.get("link").and_then(Value::as_u64) != Some(PROTOCOL_VERSION as u64) {
            return Err(LinkError::Protocol(
                "Unsupported Link protocol version.".to_string(),
            ));
        }
        let nonce_hex = hello_obj
            .get("nonce")
            .and_then(Value::as_str)
            .ok_or_else(|| LinkError::Protocol("Hello has no nonce.".to_string()))?;
        let nonce = decode_nonce(nonce_hex)?;
        let expected_host_mac = host_mac(key, &nonce);
        write_frame(&mut writer, &json!({"op": "auth", "mac": expected_host_mac}))?;

        let reply_line = read_frame(&mut reader)?;
        let reply = parse_frame(&reply_line)?;
        let reply_obj = reply
            .as_object()
            .ok_or_else(|| LinkError::Protocol("Auth reply is not a JSON object.".to_string()))?;
        let ok = reply_obj
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or_else(|| LinkError::Protocol("Auth reply has no ok field.".to_string()))?;
        if !ok {
            let code = reply_obj
                .get("error")
                .and_then(Value::as_object)
                .and_then(|error| error.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("auth");
            if code == "auth" {
                return Err(LinkError::Auth);
            }
            return Err(LinkError::Protocol(format!(
                "Authentication failed with code {code}."
            )));
        }
        if reply_obj.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION as u64) {
            return Err(LinkError::Protocol(
                "Unsupported Link protocol version.".to_string(),
            ));
        }
        let app_mac_hex = reply_obj
            .get("mac")
            .and_then(Value::as_str)
            .ok_or(LinkError::Auth)?;
        if !verify_app_mac(key, &nonce, app_mac_hex) {
            return Err(LinkError::Auth);
        }
        Ok(Self {
            reader,
            writer,
            next_id: 1,
        })
    }

    /// Send one request and return its `result` value.
    pub fn request(&mut self, op: &str, params: Option<Value>) -> Result<Value, LinkError> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| LinkError::Protocol("Request id overflow.".to_string()))?;
        let mut request = serde_json::Map::new();
        request.insert("id".to_string(), json!(id));
        request.insert("op".to_string(), json!(op));
        if let Some(params) = params {
            request.insert("params".to_string(), params);
        }
        write_frame(&mut self.writer, &Value::Object(request))?;

        let line = read_frame(&mut self.reader)?;
        let reply = parse_frame(&line)?;
        let reply_obj = reply
            .as_object()
            .ok_or_else(|| LinkError::Protocol("Response is not a JSON object.".to_string()))?;
        if reply_obj.get("id").and_then(Value::as_u64) != Some(id) {
            return Err(LinkError::Protocol(
                "Response has the wrong request id.".to_string(),
            ));
        }
        let ok = reply_obj
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or_else(|| LinkError::Protocol("Response has no ok field.".to_string()))?;
        if !ok {
            let error = reply_obj.get("error").and_then(Value::as_object);
            let code = error
                .and_then(|value| value.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("error")
                .to_string();
            let message = error
                .and_then(|value| value.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Err(LinkError::Remote { code, message });
        }
        reply_obj
            .get("result")
            .cloned()
            .ok_or_else(|| LinkError::Protocol("Response has no result field.".to_string()))
    }

    pub fn status(&mut self) -> Result<LinkStatus, LinkError> {
        let value = self.request("status", None)?;
        serde_json::from_value(value)
            .map_err(|error| LinkError::Protocol(format!("Invalid status result: {error}")))
    }

    pub fn notifications(
        &mut self,
        limit: Option<u32>,
    ) -> Result<NotificationsResult, LinkError> {
        let params = limit.map(|limit| json!({"limit": limit}));
        let value = self.request("notifications.list", params)?;
        serde_json::from_value(value)
            .map_err(|error| LinkError::Protocol(format!("Invalid notifications result: {error}")))
    }

    pub fn foreground(&mut self) -> Result<ForegroundResult, LinkError> {
        let value = self.request("apps.foreground", None)?;
        serde_json::from_value(value)
            .map_err(|error| LinkError::Protocol(format!("Invalid foreground result: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::TcpListener;
    use std::thread;

    const SECRET: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const NONCE: &str = "a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf";
    const HOST_MAC: &str = "0b34750eafb5aea573d862e25c9ca28e5fcb913beda81dad18d3ed29bfb75728";
    const APP_MAC: &str = "a22fa6a910f9f8d7172074f53f3ade10bddc1fde5ed22a2a659f5d97940105ee";

    #[test]
    fn hmac_matches_fixed_vectors() {
        let key = decode_secret(SECRET).unwrap();
        let nonce = decode_nonce(NONCE).unwrap();
        assert_eq!(host_mac(&key, &nonce), HOST_MAC);
        assert_eq!(app_mac(&key, &nonce), APP_MAC);
        assert!(verify_host_mac(&key, &nonce, HOST_MAC));
        assert!(verify_app_mac(&key, &nonce, APP_MAC));
        assert!(!verify_host_mac(&key, &nonce, APP_MAC));
        assert!(!verify_app_mac(&key, &nonce, HOST_MAC));
        assert!(!verify_host_mac(&key, &nonce, &"0".repeat(64)));
    }

    #[test]
    fn rejects_bad_secret_and_nonce_shapes() {
        assert!(matches!(decode_secret("abc"), Err(LinkError::InvalidSecret(_))));
        assert!(matches!(
            decode_secret(&SECRET.to_uppercase()),
            Err(LinkError::InvalidSecret(_))
        ));
        assert!(matches!(decode_nonce("xyz"), Err(LinkError::InvalidNonce(_))));
        assert_eq!(generate_secret_hex().len(), 64);
        assert!(decode_secret(&generate_secret_hex()).is_ok());
    }

    #[test]
    fn framing_limits_lines_and_reads_json() {
        let json_line = b"{\"ok\":true}\r\n";
        let mut reader = BufReader::new(Cursor::new(json_line.to_vec()));
        assert_eq!(read_frame(&mut reader).unwrap(), "{\"ok\":true}");
        assert!(matches!(read_frame(&mut reader), Err(LinkError::ConnectionClosed)));

        let mut too_long = vec![b'a'; MAX_LINE_BYTES + 1];
        too_long.push(b'\n');
        let mut reader = BufReader::new(Cursor::new(too_long));
        assert!(matches!(read_frame(&mut reader), Err(LinkError::LineTooLong)));

        let mut out = Vec::new();
        write_frame(&mut out, &json!({"a": 1})).unwrap();
        assert_eq!(out, b"{\"a\":1}\n");
    }

    fn start_server<F>(secret_hex: &str, nonce_hex: &str, mut respond: F) -> (u16, thread::JoinHandle<()>)
    where
        F: FnMut(&Value) -> Value + Send + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let secret_hex = secret_hex.to_string();
        let nonce_hex = nonce_hex.to_string();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let secret = decode_secret(&secret_hex).unwrap();
            let nonce = decode_nonce(&nonce_hex).unwrap();
            write_frame(
                &mut writer,
                &json!({"link": 1, "nonce": nonce_hex}),
            )
            .unwrap();
            let auth_line = read_frame(&mut reader).unwrap();
            let auth: Value = parse_frame(&auth_line).unwrap();
            assert_eq!(auth["op"], "auth");
            assert!(verify_host_mac(
                &secret,
                &nonce,
                auth["mac"].as_str().unwrap_or("")
            ));
            write_frame(
                &mut writer,
                &json!({"ok": true, "protocol": 1, "mac": app_mac(&secret, &nonce)}),
            )
            .unwrap();
            loop {
                match read_frame(&mut reader) {
                    Ok(line) => {
                        let request = parse_frame(&line).unwrap();
                        let reply = respond(&request);
                        write_frame(&mut writer, &reply).unwrap();
                    }
                    Err(LinkError::ConnectionClosed) => break,
                    Err(error) => panic!("server read failed: {error}"),
                }
            }
        });
        (port, handle)
    }

    #[test]
    fn handshake_and_typed_requests_work() {
        let (port, handle) = start_server(SECRET, NONCE, |request| {
            let id = request["id"].clone();
            let op = request["op"].as_str().unwrap_or("");
            match op {
                "status" => json!({
                    "id": id,
                    "ok": true,
                    "result": {
                        "protocol": 1,
                        "app": "1.0.0",
                        "android": "17",
                        "sdk": 37,
                        "notificationAccess": true,
                        "usageAccess": false
                    }
                }),
                "notifications.list" => {
                    assert_eq!(request["params"]["limit"], 3);
                    json!({
                        "id": id,
                        "ok": true,
                        "result": {
                            "notifications": [{
                                "key": "0|org.example|1|tag",
                                "package": "org.example",
                                "title": "Hello",
                                "text": "World",
                                "postedAt": 123456
                            }]
                        }
                    })
                }
                "apps.foreground" => json!({
                    "id": id,
                    "ok": true,
                    "result": {"package": "org.fdroid.fdroid"}
                }),
                _ => json!({
                    "id": id,
                    "ok": false,
                    "error": {"code": "unsupported", "message": "Unknown op."}
                }),
            }
        });
        let mut client = LinkClient::connect(port, SECRET).unwrap();
        let status = client.status().unwrap();
        assert_eq!(status.app, "1.0.0");
        assert_eq!(status.sdk, 37);
        assert!(status.notification_access);
        assert!(!status.usage_access);
        let notifications = client.notifications(Some(3)).unwrap();
        assert_eq!(notifications.notifications.len(), 1);
        assert_eq!(notifications.notifications[0].posted_at, 123456);
        let foreground = client.foreground().unwrap();
        assert_eq!(foreground.package.as_deref(), Some("org.fdroid.fdroid"));
        drop(client);
        handle.join().unwrap();
    }

    #[test]
    fn remote_errors_are_typed() {
        for code in ["no_permission", "unsupported", "bad_request"] {
            let (port, handle) = start_server(SECRET, NONCE, move |request| {
                json!({
                    "id": request["id"],
                    "ok": false,
                    "error": {"code": code, "message": "Nope"}
                })
            });
            let mut client = LinkClient::connect(port, SECRET).unwrap();
            match client.request("status", None) {
                Err(LinkError::Remote { code: got, message }) => {
                    assert_eq!(got, code);
                    assert_eq!(message, "Nope");
                }
                other => panic!("expected remote error, got {other:?}"),
            }
            drop(client);
            handle.join().unwrap();
        }
    }

    #[test]
    fn rejects_bad_app_mac_and_host_rejection() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            write_frame(&mut writer, &json!({"link": 1, "nonce": NONCE})).unwrap();
            let _ = read_frame(&mut reader).unwrap();
            write_frame(
                &mut writer,
                &json!({"ok": true, "protocol": 1, "mac": "0".repeat(64)}),
            )
            .unwrap();
        });
        assert!(matches!(
            LinkClient::connect(port, SECRET),
            Err(LinkError::Auth)
        ));
        handle.join().unwrap();

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            write_frame(&mut writer, &json!({"link": 1, "nonce": NONCE})).unwrap();
            let _ = read_frame(&mut reader).unwrap();
            write_frame(
                &mut writer,
                &json!({"ok": false, "error": {"code": "auth"}}),
            )
            .unwrap();
        });
        assert!(matches!(
            LinkClient::connect(port, SECRET),
            Err(LinkError::Auth)
        ));
        handle.join().unwrap();
    }

    #[test]
    fn rejects_bad_nonce_and_malformed_reply() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream;
            write_frame(&mut writer, &json!({"link": 1, "nonce": "not-hex"})).unwrap();
        });
        assert!(matches!(
            LinkClient::connect(port, SECRET),
            Err(LinkError::InvalidNonce(_))
        ));
        handle.join().unwrap();

        let (port, handle) = start_server(SECRET, NONCE, |request| {
            json!({"id": request["id"], "ok": true, "result": "not-an-object-for-status"})
        });
        let mut client = LinkClient::connect(port, SECRET).unwrap();
        assert!(matches!(client.status(), Err(LinkError::Protocol(_))));
        drop(client);
        handle.join().unwrap();
    }

    #[test]
    fn reports_timeout_when_app_does_not_answer() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream;
            let _ = write_frame(&mut writer, &json!({"link": 1, "nonce": NONCE}));
            thread::sleep(Duration::from_millis(400));
        });
        let result = LinkClient::connect_with_timeout(port, SECRET, Duration::from_millis(120));
        assert!(matches!(result, Err(LinkError::Timeout)));
        handle.join().unwrap();
    }
}
