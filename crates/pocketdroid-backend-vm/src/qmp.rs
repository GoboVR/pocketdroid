// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimal QEMU Machine Protocol client over localhost TCP.

use pocketdroid_core::error::{PdError, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

pub struct Qmp {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Qmp {
    pub fn connect(port: u16) -> Result<Qmp> {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| {
            PdError::new(
                "vm_error",
                "Pocketdroid could not talk to the running Android machine.",
            )
            .with_fix("Stop the instance with `pocketdroid stop <name>` and start it again.")
            .with_details(e.to_string())
        })?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let reader = BufReader::new(stream.try_clone()?);
        let mut qmp = Qmp { stream, reader };
        // Greeting line: {"QMP": {...}}
        let greeting = qmp.read_json_line()?;
        if greeting.get("QMP").is_none() {
            return Err(PdError::new("vm_error", "Unexpected answer from the Android machine."));
        }
        qmp.execute("qmp_capabilities", None)?;
        Ok(qmp)
    }

    fn read_json_line(&mut self) -> Result<Value> {
        let mut line = String::new();
        loop {
            line.clear();
            let n = self.reader.read_line(&mut line)?;
            if n == 0 {
                return Err(PdError::new(
                    "vm_error",
                    "The Android machine closed its control connection.",
                ));
            }
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            return serde_json::from_str(t).map_err(|e| {
                PdError::new("vm_error", "Unexpected answer from the Android machine.")
                    .with_details(e.to_string())
            });
        }
    }

    /// Send a command and wait for its `return` (or `error`), skipping async events.
    pub fn execute(&mut self, cmd: &str, args: Option<Value>) -> Result<Value> {
        let msg = match args {
            Some(a) => json!({"execute": cmd, "arguments": a}),
            None => json!({"execute": cmd}),
        };
        let mut text = serde_json::to_string(&msg).unwrap_or_default();
        text.push('\n');
        self.stream.write_all(text.as_bytes())?;
        self.stream.flush()?;
        for _ in 0..64 {
            let v = self.read_json_line()?;
            if let Some(err) = v.get("error") {
                return Err(PdError::new(
                    "vm_error",
                    format!("The Android machine refused the command: {cmd}"),
                )
                .with_details(err.to_string()));
            }
            if let Some(ret) = v.get("return") {
                return Ok(ret.clone());
            }
            // otherwise it is an event (e.g. SHUTDOWN) — keep reading
        }
        Err(PdError::new("vm_error", "No answer from the Android machine."))
    }

    pub fn stop_vm(&mut self) -> Result<()> {
        self.execute("stop", None).map(|_| ())
    }
    pub fn cont_vm(&mut self) -> Result<()> {
        self.execute("cont", None).map(|_| ())
    }
    pub fn powerdown(&mut self) -> Result<()> {
        self.execute("system_powerdown", None).map(|_| ())
    }
    pub fn quit(&mut self) -> Result<()> {
        self.execute("quit", None).map(|_| ())
    }
    /// QEMU run state: `running`, `paused`, `shutdown`, ...
    pub fn query_status(&mut self) -> Result<String> {
        let v = self.execute("query-status", None)?;
        Ok(v.get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("unknown")
            .to_string())
    }

    /// Save the current Android screen as a PPM (P6) image.
    pub fn screendump_ppm(&mut self, path: &Path) -> Result<()> {
        self.screendump_ppm_device(path, None)
    }

    /// Save the screen of one display device (for example `gpu0`) as a PPM (P6) image.
    /// `None` uses the default display.
    pub fn screendump_ppm_device(&mut self, path: &Path, device: Option<&str>) -> Result<()> {
        let mut args = json!({
            "filename": path.to_string_lossy(),
            "format": "ppm"
        });
        if let Some(d) = device {
            args["device"] = json!(d);
        }
        self.execute("screendump", Some(args)).map(|_| ())
    }

    fn send_events(&mut self, events: Value) -> Result<()> {
        self.execute("input-send-event", Some(json!({ "events": events })))
            .map(|_| ())
    }

    /// Move the virtual pointer to a screen pixel (the guest screen is `width` x `height`).
    pub fn move_abs(&mut self, x: u32, y: u32, width: u32, height: u32) -> Result<()> {
        let ax = (x as u64 * 32767 / width.max(1) as u64) as i64;
        let ay = (y as u64 * 32767 / height.max(1) as u64) as i64;
        self.send_events(json!([
            {"type": "abs", "data": {"axis": "x", "value": ax}},
            {"type": "abs", "data": {"axis": "y", "value": ay}}
        ]))
    }

    fn button(&mut self, button: &str, down: bool) -> Result<()> {
        self.send_events(json!([
            {"type": "btn", "data": {"down": down, "button": button}}
        ]))
    }

    /// Tap a screen pixel with the left mouse button.
    pub fn click_abs(&mut self, x: u32, y: u32, width: u32, height: u32) -> Result<()> {
        self.move_abs(x, y, width, height)?;
        std::thread::sleep(Duration::from_millis(180));
        self.button("left", true)?;
        std::thread::sleep(Duration::from_millis(100));
        self.button("left", false)
    }

    /// Drag the pointer from one screen pixel to another (for swipes and scrolling).
    pub fn drag_abs(
        &mut self,
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
        width: u32,
        height: u32,
        steps: u32,
    ) -> Result<()> {
        let steps = steps.max(1);
        self.move_abs(x1, y1, width, height)?;
        std::thread::sleep(Duration::from_millis(180));
        self.button("left", true)?;
        std::thread::sleep(Duration::from_millis(120));
        for i in 1..=steps {
            let x = x1 as i64 + (x2 as i64 - x1 as i64) * i as i64 / steps as i64;
            let y = y1 as i64 + (y2 as i64 - y1 as i64) * i as i64 / steps as i64;
            self.move_abs(x.max(0) as u32, y.max(0) as u32, width, height)?;
            std::thread::sleep(Duration::from_millis(30));
        }
        self.button("left", false)
    }

    /// Drag without a fling: move slowly, hold at the end, then release. The list moves by
    /// about the finger distance, so repeated drags reach the same place every time.
    pub fn slow_drag_abs(
        &mut self,
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
        width: u32,
        height: u32,
    ) -> Result<()> {
        let steps = 20u32;
        self.move_abs(x1, y1, width, height)?;
        std::thread::sleep(Duration::from_millis(200));
        self.button("left", true)?;
        std::thread::sleep(Duration::from_millis(150));
        for i in 1..=steps {
            let x = x1 as i64 + (x2 as i64 - x1 as i64) * i as i64 / steps as i64;
            let y = y1 as i64 + (y2 as i64 - y1 as i64) * i as i64 / steps as i64;
            self.move_abs(x.max(0) as u32, y.max(0) as u32, width, height)?;
            std::thread::sleep(Duration::from_millis(40));
        }
        std::thread::sleep(Duration::from_millis(350));
        self.button("left", false)
    }

    /// Send mouse wheel ticks at a screen pixel (positive = down).
    pub fn scroll_abs(&mut self, x: u32, y: u32, width: u32, height: u32, ticks: i32) -> Result<()> {
        self.move_abs(x, y, width, height)?;
        std::thread::sleep(Duration::from_millis(180));
        let button = if ticks > 0 { "wheel-down" } else { "wheel-up" };
        for _ in 0..ticks.abs() {
            self.button(button, true)?;
            self.button(button, false)?;
            std::thread::sleep(Duration::from_millis(80));
        }
        Ok(())
    }

    /// Press and release one key by QEMU qcode name (for example `power` or `ret`).
    pub fn send_key(&mut self, qcode: &str) -> Result<()> {
        self.send_keys(&[qcode])
    }

    /// Press and release a key combination at the same time (for example `["shift", "w"]`).
    pub fn send_keys(&mut self, qcodes: &[&str]) -> Result<()> {
        let keys: Vec<Value> = qcodes
            .iter()
            .map(|k| json!({"type": "qcode", "data": k}))
            .collect();
        let args = json!({"keys": keys});
        self.execute("send-key", Some(args)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn talks_to_a_mock_qmp_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut w = stream;
            w.write_all(b"{\"QMP\":{\"version\":{}}}\n").unwrap();
            let mut line = String::new();
            // qmp_capabilities
            reader.read_line(&mut line).unwrap();
            assert!(line.contains("qmp_capabilities"));
            w.write_all(b"{\"return\":{}}\n").unwrap();
            // event then stop reply
            line.clear();
            reader.read_line(&mut line).unwrap();
            w.write_all(b"{\"event\":\"STOP\"}\n{\"return\":{}}\n").unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            w.write_all(b"{\"return\":{}}\n").unwrap();
        });
        let mut qmp = Qmp::connect(port).unwrap();
        qmp.stop_vm().unwrap();
        qmp.cont_vm().unwrap();
        server.join().unwrap();
    }

    #[test]
    fn sends_screendump_and_input_events() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut w = stream;
            w.write_all(b"{\"QMP\":{\"version\":{}}}\n").unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap(); // qmp_capabilities
            w.write_all(b"{\"return\":{}}\n").unwrap();
            let mut seen = Vec::new();
            for _ in 0..4 {
                line.clear();
                reader.read_line(&mut line).unwrap();
                seen.push(line.clone());
                w.write_all(b"{\"return\":{}}\n").unwrap();
            }
            seen
        });
        let mut qmp = Qmp::connect(port).unwrap();
        qmp.screendump_ppm(Path::new("screen.ppm")).unwrap();
        qmp.move_abs(640, 400, 1280, 800).unwrap();
        qmp.button("left", true).unwrap();
        qmp.send_key("power").unwrap();
        let seen = server.join().unwrap();
        assert!(seen[0].contains("screendump") && seen[0].contains("ppm"));
        assert!(seen[1].contains("abs") && seen[1].contains("16383"));
        assert!(seen[2].contains("btn") && seen[2].contains("left"));
        assert!(seen[3].contains("send-key") && seen[3].contains("power"));
    }
}
