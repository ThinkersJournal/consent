// SPDX-License-Identifier: MIT OR Apache-2.0
//! A display-only desktop notification: the surface that shows the prompt
//! text to a person whose approval is a touch on a key with no screen
//! (docs/LINUX-PORT-DESIGN.md section 3). It returns only whether the text
//! was accepted for display, never an answer.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

/// Shows a text to the person. `Err` says why it could not be shown, and the
/// caller must then not ask.
pub trait Notifier: Send + Sync {
    fn show(&self, title: &str, body: &str, stays: Duration) -> Result<(), String>;
}

/// `notify-send` on the person's session bus.
pub struct DesktopNotifier {
    /// The program, then any arguments that go before its own.
    command: Vec<PathBuf>,
    /// The session bus socket.
    bus: PathBuf,
    /// The longest `command` may take.
    limit: Duration,
}

impl DesktopNotifier {
    /// The system one. Neither path comes from the environment, which the
    /// process asking for approval controls.
    pub fn system() -> Self {
        Self {
            command: vec![PathBuf::from("/usr/bin/notify-send")],
            bus: session_bus(),
            limit: Duration::from_secs(10),
        }
    }
}

/// `/run/user/<uid>/bus`; empty where there is no such thing.
fn session_bus() -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(m) = std::fs::metadata("/proc/self") {
            return PathBuf::from(format!("/run/user/{}/bus", m.uid()));
        }
    }
    PathBuf::new()
}

/// Notification servers may read the body as markup, and part of it is the
/// requester's own words.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

impl Notifier for DesktopNotifier {
    fn show(&self, title: &str, body: &str, stays: Duration) -> Result<(), String> {
        if !self.bus.exists() {
            return Err(format!(
                "no desktop session (no session bus at '{}')",
                self.bus.display()
            ));
        }
        let (program, before) = self
            .command
            .split_first()
            .ok_or("no notification program")?;
        let name = program.display().to_string();
        let mut c = Command::new(program);
        c.args(before)
            .arg("--app-name=user-request")
            .arg("--urgency=critical")
            .arg(format!("--expire-time={}", stays.as_millis()))
            .args(["--", title, &escape(body)])
            .env_clear()
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", self.bus.display()),
            );
        // `output` gives the child no input. A program that hangs is left
        // behind, never waited for
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(c.output());
        });
        match rx.recv_timeout(self.limit) {
            Err(_) => Err(format!("{name} did not finish in {:?}", self.limit)),
            Ok(Err(e)) => Err(format!("{name}: {e}")),
            Ok(Ok(o)) if o.status.success() => Ok(()),
            Ok(Ok(o)) => Err(format!(
                "{name} failed ({}): {}",
                o.status,
                String::from_utf8_lossy(&o.stderr).trim()
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_in_the_text_is_shown_as_text() {
        assert_eq!(
            escape("a <b>&amp; <a href=\"x\">y</a>"),
            "a &lt;b&gt;&amp;amp; &lt;a href=\"x\"&gt;y&lt;/a&gt;"
        );
    }

    #[test]
    fn the_system_notifier_takes_nothing_from_the_environment() {
        let n = DesktopNotifier::system();
        assert_eq!(n.command, [PathBuf::from("/usr/bin/notify-send")]);
        if cfg!(target_os = "linux") {
            let b = n.bus.to_string_lossy().into_owned();
            assert!(b.starts_with("/run/user/") && b.ends_with("/bus"), "{b}");
        }
    }

    #[cfg(unix)]
    mod with_a_program {
        use super::*;

        /// A stand-in for notify-send, run by `/bin/sh` so that no test
        /// executes a file another thread may still hold open for writing.
        fn stand_in(body: &str) -> (DesktopNotifier, tempfile::TempDir) {
            let d = tempfile::tempdir().unwrap();
            let script = d.path().join("notify.sh");
            std::fs::write(&script, body).unwrap();
            let bus = d.path().join("bus");
            std::fs::write(&bus, "").unwrap();
            let n = DesktopNotifier {
                command: vec![PathBuf::from("/bin/sh"), script],
                bus,
                limit: Duration::from_secs(5),
            };
            (n, d)
        }

        #[test]
        fn the_text_is_sent_on_the_given_bus() {
            let (n, d) = stand_in(
                "out=\"$(dirname \"$0\")/seen\"\n\
                 printf '%s\\n' \"$@\" \"$DBUS_SESSION_BUS_ADDRESS\" \"${HOME-unset}\" > \"$out\"\n",
            );
            n.show("title", "Who: <x>", Duration::from_secs(120))
                .unwrap();
            let seen = std::fs::read_to_string(d.path().join("seen")).unwrap();
            let want = format!(
                "--app-name=user-request\n--urgency=critical\n--expire-time=120000\n--\n\
                 title\nWho: &lt;x&gt;\nunix:path={}\nunset\n",
                n.bus.display()
            );
            assert_eq!(seen, want);
        }

        #[test]
        fn no_session_bus_means_it_cannot_be_shown() {
            let (mut n, d) = stand_in("exit 0\n");
            n.bus = d.path().join("absent");
            let e = n.show("t", "b", Duration::from_secs(1)).unwrap_err();
            assert!(e.contains("no desktop session"), "{e}");
        }

        #[test]
        fn a_missing_program_means_it_cannot_be_shown() {
            let (mut n, d) = stand_in("exit 0\n");
            n.command = vec![d.path().join("no-such-program")];
            let e = n.show("t", "b", Duration::from_secs(1)).unwrap_err();
            assert!(e.contains("no-such-program"), "{e}");
        }

        #[test]
        fn a_failing_program_means_it_was_not_shown() {
            let (n, _d) = stand_in("echo 'nobody listens' >&2; exit 1\n");
            let e = n.show("t", "b", Duration::from_secs(1)).unwrap_err();
            assert!(e.contains("nobody listens"), "{e}");
        }

        #[test]
        fn a_program_that_hangs_means_it_was_not_shown() {
            let (mut n, _d) = stand_in("sleep 5\n");
            n.limit = Duration::from_millis(200);
            let e = n.show("t", "b", Duration::from_secs(1)).unwrap_err();
            assert!(e.contains("did not finish"), "{e}");
        }
    }
}
