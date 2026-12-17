// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimal QEMU Machine Protocol client over localhost TCP.

use pocketdroid_core::error::{PdError, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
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
}
