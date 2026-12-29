//! A client of a server that runs as another process.

use std::error::Error;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread::JoinHandle;

use serde_json::{Value, json};

pub type Tried<T> = Result<T, Box<dyn Error>>;

/// What a request of 2026 says of its client.
pub fn meta(revision: &str, capabilities: &Value) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": revision,
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": capabilities,
    })
}

/// A server that runs.
pub struct Client {
    server: Child,
    out: BufReader<ChildStdout>,
    /// Reads the log while the server runs, which would stop at a full pipe.
    log: JoinHandle<std::io::Result<String>>,
    id: u64,
    /// Sent with each request, by clients of 2026.
    pub meta: Option<Value>,
    /// What the user answers when the server asks.
    pub choice: Value,
    /// The notifications that came before the answers.
    pub notes: Vec<Value>,
}

impl Client {
    pub fn start(file: &Path, scopes: &[&str]) -> Tried<Self> {
        let mut server = Command::new(std::env::current_exe()?)
            .arg("serve")
            .arg(file)
            .args(scopes)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = BufReader::new(server.stdout.take().ok_or("no pipe")?);
        let mut error = server.stderr.take().ok_or("no pipe")?;
        let log = std::thread::spawn(move || {
            let mut log = String::new();
            error.read_to_string(&mut log).map(|_| log)
        });
        Ok(Self {
            server,
            out,
            log,
            id: 0,
            meta: None,
            choice: Value::Null,
            notes: Vec::new(),
        })
    }

    /// A client of `revision` that can put forms to its user.
    pub fn of(revision: &str, file: &Path, scopes: &[&str]) -> Tried<Self> {
        let mut client = Self::start(file, scopes)?;
        let capabilities = json!({"elicitation": {"form": {}}});
        if revision >= "2026" {
            client.meta = Some(meta(revision, &capabilities));
        } else {
            client.open(revision, &capabilities)?;
        }
        Ok(client)
    }

    pub fn send(&mut self, message: &Value) -> Tried<()> {
        let input = self.server.stdin.as_mut().ok_or("no pipe")?;
        writeln!(input, "{message}")?;
        Ok(())
    }

    /// Sends a request, and returns its identifier.
    pub fn request(&mut self, method: &str, params: &Value) -> Tried<u64> {
        self.id += 1;
        let mut params = params.clone();
        for (key, value) in self.meta.iter().filter_map(Value::as_object).flatten() {
            params["_meta"][key] = value.clone();
        }
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        self.send(&request)?;
        Ok(self.id)
    }

    /// The next message of the server.
    pub fn next(&mut self) -> Tried<Value> {
        let mut line = String::new();
        self.out.read_line(&mut line)?;
        let message: Value = serde_json::from_str(&line)?;
        assert_eq!(message["jsonrpc"], "2.0");
        Ok(message)
    }

    /// The answer to a request: a result, or an error.
    pub fn ask(&mut self, method: &str, params: &Value) -> Tried<Value> {
        let id = self.request(method, params)?;
        loop {
            let message = self.next()?;
            if message.get("method").is_none() {
                assert_eq!(message["id"], id);
                return Ok(message);
            }
            if let Some(asked) = message.get("id") {
                let answer = json!({"jsonrpc": "2.0", "id": asked, "result": self.choice});
                self.send(&answer)?;
            }
            self.notes.push(message);
        }
    }

    /// The result of a request, which must have one.
    pub fn get(&mut self, method: &str, params: &Value) -> Tried<Value> {
        let mut answer = self.ask(method, params)?;
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        Ok(answer["result"].take())
    }

    /// The code and the message of the error that a request gets.
    pub fn refusal(&mut self, method: &str, params: &Value) -> Tried<(i64, String)> {
        let answer = self.ask(method, params)?;
        let error = &answer["error"];
        let code = error["code"].as_i64().ok_or_else(|| answer.to_string())?;
        Ok((
            code,
            error["message"].as_str().unwrap_or_default().to_string(),
        ))
    }

    /// Opens a session as clients of 2025 do, and returns its revision.
    pub fn hello(&mut self, revision: &str) -> Tried<String> {
        self.open(revision, &json!({}))
    }

    fn open(&mut self, revision: &str, capabilities: &Value) -> Tried<String> {
        let hello = json!({
            "protocolVersion": revision,
            "capabilities": capabilities,
            "clientInfo": {"name": "test", "version": "1"},
        });
        let hello = self.get("initialize", &hello)?;
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        let revision = hello["protocolVersion"].as_str();
        Ok(revision.unwrap_or_default().to_string())
    }

    /// Ends a session that may still say something.
    pub fn stop(mut self) -> Tried<()> {
        drop(self.server.stdin.take());
        self.out.read_to_string(&mut String::new())?;
        assert!(self.server.wait()?.success());
        Ok(())
    }

    /// Ends the session, and returns the log.
    pub fn end(mut self) -> Tried<String> {
        drop(self.server.stdin.take());
        let mut rest = String::new();
        self.out.read_to_string(&mut rest)?;
        assert_eq!(rest, "");
        let log = self.log.join().map_err(|_| "no log")??;
        assert!(self.server.wait()?.success(), "{log}");
        Ok(log)
    }
}
