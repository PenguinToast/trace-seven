//! Diagnostics are a one-way projection. No exception, request text, panic
//! payload, local path or database detail is serializable by this module.
mod stack;

use serde_json::json;
use std::{
    fmt,
    io::{self, Write},
    panic::{self, Location},
    sync::Mutex,
    time::{Duration, Instant},
};
use trace7_database::native::SetupError;

#[derive(Clone, Copy)]
pub(crate) enum Fault {
    Database,
    Internal,
    #[cfg(feature = "native-metrics")]
    Http,
    #[cfg(feature = "native-metrics")]
    Opponent,
    Startup,
    Panic,
}

#[derive(Debug)]
pub(crate) struct Diagnostic {
    kind: &'static str,
    message: &'static str,
    stack: Vec<String>,
    incomplete: bool,
}

// A collector outage or a hot failing endpoint must not force a symbol
// lookup per attempt. Keep the call site even when the budget is exhausted.
// Panic reports reserve their own allowance and never wait for another task.
#[derive(Default)]
struct Budget {
    window: Option<Instant>,
    captured: usize,
}

impl Budget {
    fn take(&mut self, now: Instant, limit: usize) -> bool {
        if self
            .window
            .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(5))
        {
            self.window = Some(now);
            self.captured = 0;
        }
        if self.captured >= limit {
            return false;
        }
        self.captured += 1;
        true
    }
}

fn permit(budget: &Mutex<Budget>, count: usize) -> bool {
    budget
        .try_lock()
        .is_ok_and(|mut b| b.take(Instant::now(), count))
}

#[cfg(feature = "native-metrics")]
impl Diagnostic {
    pub(crate) fn kind(&self) -> &'static str {
        self.kind
    }

    pub(crate) fn message(&self) -> &'static str {
        self.message
    }

    pub(crate) fn stack(&self) -> &[String] {
        &self.stack
    }

    pub(crate) fn incomplete(&self) -> bool {
        self.incomplete
    }

    #[cfg(test)]
    pub(crate) fn fixture(stack: Vec<String>) -> Self {
        Self {
            stack,
            incomplete: false,
            ..Self::at(Fault::Internal, None, false)
        }
    }

    #[track_caller]
    pub(crate) fn capture(fault: Fault) -> Self {
        Self::capture_at(fault, Location::caller())
    }

    pub(crate) fn capture_at(fault: Fault, site: &Location<'_>) -> Self {
        static BUDGET: Mutex<Budget> = Mutex::new(Budget {
            window: None,
            captured: 0,
        });
        Self::at(fault, Some(site), permit(&BUDGET, 12))
    }
}

impl Diagnostic {
    fn at(fault: Fault, site: Option<&Location<'_>>, unwind: bool) -> Self {
        // The collector accepts only these exception classes. Arbitrary
        // Display and Debug implementations never enter this vocabulary.
        let (kind, message) = match fault {
            Fault::Database => ("DatabaseError", "Database operation failed"),
            Fault::Internal => ("Error", "Command execution failed"),
            #[cfg(feature = "native-metrics")]
            Fault::Http => ("SystemError", "HTTP request failed"),
            #[cfg(feature = "native-metrics")]
            Fault::Opponent => ("Error", "Opponent turn failed"),
            Fault::Panic => ("Error", "Rust task panicked"),
            Fault::Startup => ("SystemError", "Game server could not continue"),
        };
        let (stack, incomplete) = stack::capture(site, unwind);
        Self {
            kind,
            message,
            stack,
            incomplete,
        }
    }

    fn log(&self, setup: Option<&io::Error>) {
        let mut event = json!({
            "level": "error",
            "exception.type": self.kind,
            "exception.message": setup.map_or_else(|| self.message.to_string(), reason),
        });
        if self.incomplete {
            event["stack_incomplete"] = 1.into();
        }
        for (i, part) in self.stack.iter().enumerate() {
            let key = if i == 0 {
                "exception.stacktrace".to_string()
            } else {
                format!("exception.stacktrace.{}", i + 1)
            };
            event[key] = json!(part);
        }
        // In particular a closed stderr must not panic inside the panic hook.
        let _ = writeln!(io::stderr().lock(), "{event}");
    }
}

/// Untraced commands still need a safe local signal during an outage. Bound
/// both stderr volume and stack walks separately from the OTLP budget.
#[track_caller]
pub(crate) fn untraced(fault: Fault) {
    static LOCAL: Mutex<Budget> = Mutex::new(Budget {
        window: None,
        captured: 0,
    });
    if permit(&LOCAL, 4) {
        Diagnostic::at(fault, Some(Location::caller()), true).log(None);
    }
}

pub(crate) fn install() {
    // The default hook prints the payload, which can contain a private
    // position or an entire query. Replace it before starting worker threads.
    panic::set_hook(Box::new(|info| {
        static PANICS: Mutex<Budget> = Mutex::new(Budget {
            window: None,
            captured: 0,
        });
        if permit(&PANICS, 4) {
            Diagnostic::at(Fault::Panic, info.location(), true).log(None);
        }
    }));
}

#[derive(Debug)]
struct Configuration {
    hint: &'static str,
    site: &'static Location<'static>,
}

impl fmt::Display for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.hint)
    }
}

impl std::error::Error for Configuration {}

/// Static setup guidance may reach the operator. Ordinary I/O errors may
/// wrap socket addresses, query text, private keys or a Tokio panic payload.
#[track_caller]
pub(crate) fn configuration(hint: &'static str) -> io::Error {
    io::Error::other(Configuration {
        hint,
        site: Location::caller(),
    })
}

pub(crate) fn database_setup(error: SetupError) -> io::Error {
    io::Error::other(error)
}

fn reason(err: &io::Error) -> String {
    if let Some(cause) = err.get_ref() {
        if let Some(known) = cause.downcast_ref::<Configuration>() {
            return known.to_string();
        }
        if let Some(known) = cause.downcast_ref::<SetupError>() {
            return known.to_string();
        }
    }
    format!("Game service failed ({})", err.kind())
}

#[track_caller]
pub(crate) fn fatal(err: &io::Error) {
    let site = err
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<Configuration>())
        .map_or(Location::caller(), |config| config.site);
    Diagnostic::at(Fault::Startup, Some(site), true).log(Some(err));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_reports_keep_a_code_location_without_the_payload() {
        // Installing a hook changes the entire process. Run the real hook
        // in a child to avoid muting diagnostics from other tests.
        const CHILD: &str = "TRACE7_TEST_PANIC_REPORT";
        if std::env::var_os(CHILD).is_some() {
            install();
            assert!(panic::catch_unwind(|| panic!("private panic token")).is_err());
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "diagnostic::tests::panic_reports_keep_a_code_location_without_the_payload",
            ])
            .env(CHILD, "1")
            .env("RUST_BACKTRACE", "full")
            .output()
            .unwrap();
        assert!(output.status.success());
        let record: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(record["exception.message"], "Rust task panicked");
        assert!(
            record["exception.stacktrace"]
                .as_str()
                .unwrap()
                .contains("diagnostic.rs (native:")
        );
        let text = record.to_string();
        assert!(!text.contains("private panic token"));
        assert!(!text.contains('/'));
    }

    #[test]
    fn operational_errors_are_actionable_but_never_forward_library_text() {
        let private = io::Error::other("Failed postgres://service:password@localhost token=SECRET");
        assert!(!reason(&private).contains("password"));
        assert!(!reason(&private).contains("SECRET"));
        assert_eq!(
            reason(&configuration("Missing choice signing key")),
            "Missing choice signing key"
        );
    }

    #[test]
    fn a_burst_does_not_starve_future_reports() {
        let mut quota = Budget::default();
        let now = Instant::now();
        assert!(quota.take(now, 1));
        assert!(!quota.take(now, 1));
        assert!(quota.take(now + Duration::from_secs(5), 1));
        let minimal = Diagnostic::at(Fault::Panic, Some(Location::caller()), false);
        assert!(minimal.incomplete);
        assert!(minimal.stack[0].contains("diagnostic.rs (native:"));
    }
}
