//! Interpretation of the kernel's serial test protocol (see
//! `kernel/src/testing.rs`). Pure logic, unit-tested on the host; the I/O
//! and the clock are handled by the caller.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Still running.
    Running,
    /// `KVX-TEST DONE` seen.
    Passed,
    /// `KVX-TEST FAIL ...` seen, while running test `current` (if any).
    Failed {
        current: Option<String>,
        message: String,
    },
    /// Per-test deadline exceeded.
    TestTimeout { test: String },
    /// Global deadline exceeded.
    GlobalTimeout { current: Option<String> },
}

pub struct Monitor {
    per_test: Duration,
    global_deadline: Instant,
    current: Option<(String, Instant)>,
    pub passed: usize,
    pub expected: Option<usize>,
    verdict: Verdict,
}

impl Monitor {
    pub fn new(now: Instant, per_test: Duration, global: Duration) -> Self {
        Self {
            per_test,
            global_deadline: now + global,
            current: None,
            passed: 0,
            expected: None,
            verdict: Verdict::Running,
        }
    }

    pub fn verdict(&self) -> &Verdict {
        &self.verdict
    }

    /// Feed one line of serial output received at `now`.
    pub fn line(&mut self, line: &str, now: Instant) {
        if self.verdict != Verdict::Running {
            return;
        }
        // Firmware (OVMF) and Limine may prefix lines with ANSI escape
        // sequences on the serial port, so the marker can be mid-line.
        let line = line.trim_end();
        let Some(pos) = line.find("KVX-TEST ") else {
            return;
        };
        let rest = &line[pos + "KVX-TEST ".len()..];
        let (kind, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        match kind {
            "BEGIN" => self.expected = arg.parse().ok(),
            "START" => self.current = Some((arg.to_string(), now)),
            "PASS" => {
                self.current = None;
                self.passed += 1;
            }
            "DONE" => self.verdict = Verdict::Passed,
            "FAIL" => {
                self.verdict = Verdict::Failed {
                    current: self.current.take().map(|(n, _)| n),
                    message: arg.to_string(),
                }
            }
            _ => {}
        }
    }

    /// Check deadlines at `now`.
    pub fn tick(&mut self, now: Instant) {
        if self.verdict != Verdict::Running {
            return;
        }
        if let Some((name, started)) = &self.current
            && now.duration_since(*started) > self.per_test
        {
            self.verdict = Verdict::TestTimeout { test: name.clone() };
            return;
        }
        if now > self.global_deadline {
            self.verdict = Verdict::GlobalTimeout {
                current: self.current.as_ref().map(|(n, _)| n.clone()),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(t0: Instant) -> Monitor {
        Monitor::new(t0, Duration::from_secs(5), Duration::from_secs(60))
    }

    #[test]
    fn full_pass() {
        let t0 = Instant::now();
        let mut m = mon(t0);
        for l in [
            "noise",
            "KVX-TEST BEGIN 1",
            "KVX-TEST START a::b",
            "KVX-TEST PASS a::b",
        ] {
            m.line(l, t0);
        }
        assert_eq!(m.verdict(), &Verdict::Running);
        m.line("KVX-TEST DONE\r", t0);
        assert_eq!(m.verdict(), &Verdict::Passed);
        assert_eq!((m.passed, m.expected), (1, Some(1)));
    }

    #[test]
    fn failure_names_running_test() {
        let t0 = Instant::now();
        let mut m = mon(t0);
        m.line("KVX-TEST START x", t0);
        m.line("KVX-TEST FAIL panicked at boom", t0);
        assert_eq!(
            m.verdict(),
            &Verdict::Failed {
                current: Some("x".into()),
                message: "panicked at boom".into()
            }
        );
    }

    #[test]
    fn hung_test_is_named() {
        let t0 = Instant::now();
        let mut m = mon(t0);
        m.line("KVX-TEST START slow", t0);
        m.tick(t0 + Duration::from_secs(4));
        assert_eq!(m.verdict(), &Verdict::Running);
        m.tick(t0 + Duration::from_secs(6));
        assert_eq!(
            m.verdict(),
            &Verdict::TestTimeout {
                test: "slow".into()
            }
        );
    }

    #[test]
    fn marker_after_escape_sequence() {
        let t0 = Instant::now();
        let mut m = mon(t0);
        m.line("\x1b[02;01HKVX-TEST DONE", t0);
        assert_eq!(m.verdict(), &Verdict::Passed);
    }

    #[test]
    fn global_timeout_outside_tests() {
        let t0 = Instant::now();
        let mut m = mon(t0);
        m.tick(t0 + Duration::from_secs(61));
        assert_eq!(m.verdict(), &Verdict::GlobalTimeout { current: None });
    }
}
