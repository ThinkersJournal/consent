// SPDX-License-Identifier: MIT OR Apache-2.0
//! Every access attempt, as JSON lines. ⚠️ NEVER the value. CireSnave on the
//! auditor's kill-log, same spirit: the record is what makes it reviewable.

use std::io::Write;
use std::path::Path;

use jiff::Timestamp;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub at: Timestamp,
    pub event: String, // granted | used | denied | timed-out | unavailable | refused | not-allowed | allow-changed | allow-refused
    pub secret: String,
    pub role: String,
    pub session_id: String,
    pub claude_pid: u32,
    pub command: String,
    pub reason: String,
}

pub fn append(path: &Path, e: &Event) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    writeln!(
        f,
        "{}",
        serde_json::to_string(e).map_err(|err| err.to_string())?
    )
    .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 24:5
    #[test]
    fn append_writes_one_json_line_per_event() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.jsonl");
        let e = Event {
            at: Timestamp::UNIX_EPOCH,
            event: "denied".into(),
            secret: "FOO".into(),
            role: "pm".into(),
            session_id: "s".into(),
            claude_pid: 1,
            command: "c".into(),
            reason: "r".into(),
        };
        append(&path, &e).unwrap();
        append(&path, &e).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text
            .lines()
            .all(|l| l == serde_json::to_string(&e).unwrap()));
    }
}
