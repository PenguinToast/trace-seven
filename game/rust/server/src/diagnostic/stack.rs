//! Convert compiler-owned locations and native symbols to the collector's
//! native frame grammar. Addresses, build paths, arguments and generic type
//! parameters are intentionally absent. Keep whole ASCII frames per part.
use std::{
    backtrace::Backtrace,
    fmt::{self, Write},
    panic::Location,
};

const PART_BYTES: usize = 2048;
const PARTS: usize = 8;
const INPUT_BYTES: usize = 64 * 1024;
const MAX_FRAMES: usize = 128;

struct Buffer(String);

impl Write for Buffer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if s.len() > INPUT_BYTES - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(s);
        Ok(())
    }
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 512
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
        && !name.contains("..")
        && ![
            "eyJ",
            "ghp_",
            "github_pat_",
            "sk_live_",
            "AKIA",
            "ASIA",
            "xoxb_",
            "xoxp_",
        ]
        .iter()
        .any(|prefix| name.contains(prefix))
        && !name
            .split(|c: char| !c.is_ascii_hexdigit())
            .any(|hex| hex.len() >= 24)
}

fn site(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let path = path.strip_prefix("./").unwrap_or(&path);
    if let Some(file) = path.strip_prefix("src/") {
        // A crate-local compiler path has no workspace package prefix.
        let name = path.replace('/', ".");
        return (file.ends_with(".rs") && safe(&name)).then_some(name);
    }
    let (root, file) = path.rsplit_once("/src/")?;
    let package = root.rsplit('/').next()?;
    if !matches!(
        package,
        "server"
            | "rules"
            | "ai"
            | "view"
            | "visibility"
            | "network"
            | "assets"
            | "archive"
            | "live"
            | "database"
            | "command"
            | "entropy"
            | "catalog"
            | "cards"
            | "formats"
            | "heist"
    ) {
        return None;
    }
    let name = format!("{}.src.{}", package, file.replace('/', "."));
    (file.ends_with(".rs") && safe(&name)).then_some(name)
}

fn function(line: &str, file: Option<&str>) -> Option<String> {
    let (index, raw) = line.trim().split_once(": ")?;
    index.parse::<usize>().ok()?;
    let raw = raw.strip_prefix('<').unwrap_or(raw);
    let raw = raw.split(['<', ' ', '{']).next()?.trim_end_matches(':');
    if raw.starts_with("trace7_server::diagnostic::") {
        return None;
    }
    // Some DWARF symbolizers return a bare method name or closure without
    // the crate path. Require an independently recognized source location
    // before accepting such a frame. Never expose the original path.
    let name = if raw.starts_with("trace7_") {
        raw.replace("::", ".")
    } else {
        let source = site(file?)?;
        if source.contains(".diagnostic.") {
            return None;
        }
        if !raw.is_empty() && raw.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            format!("{source}.{raw}")
        } else {
            source
        }
    };
    safe(&name).then_some(name)
}

fn location(line: &str) -> Option<(&str, u32, u32)> {
    let path = line.trim().strip_prefix("at ")?;
    let (path, column) = path.rsplit_once(':')?;
    let (file, line) = path.rsplit_once(':')?;
    file.ends_with(".rs")
        .then_some((file, line.parse().ok()?, column.parse().ok()?))
}

#[derive(Default)]
struct Stack {
    parts: Vec<String>,
    incomplete: bool,
}

impl Stack {
    fn push(&mut self, name: &str, coordinates: Option<(u32, u32)>) {
        let line = match coordinates {
            Some((line, column)) if line < 100_000_000 && column < 100_000_000 => {
                format!("    at {name} (native:{line}:{column})")
            }
            _ => format!("    at {name} (native)"),
        };
        if let Some(part) = self.parts.last_mut()
            && part.len() + line.len() < PART_BYTES
        {
            part.push('\n');
            part.push_str(&line);
        } else if self.parts.len() < PARTS {
            self.parts.push(line);
        } else {
            self.incomplete = true;
        }
    }

    fn parse(&mut self, trace: &str) {
        let mut lines = trace.lines().peekable();
        let mut frames = 0;
        while let Some(line) = lines.next() {
            if line.trim().is_empty() {
                continue;
            }
            frames += 1;
            if frames > MAX_FRAMES {
                self.incomplete = true;
                break;
            }
            let source = lines
                .next_if(|s| s.trim_start().starts_with("at "))
                .and_then(location);
            if let Some(name) = function(line, source.map(|(file, _, _)| file)) {
                self.push(&name, source.map(|(_, line, column)| (line, column)));
            } else {
                // Runtime and vendor symbols can contain paths and generics.
                self.incomplete = true;
            }
        }
    }
}

pub(super) fn capture(location: Option<&Location<'_>>, unwind: bool) -> (Vec<String>, bool) {
    let mut stack = Stack::default();
    if let Some(loc) = location
        && let Some(name) = site(loc.file())
    {
        stack.push(&name, Some((loc.line(), loc.column())));
    }
    if unwind {
        let mut data = Buffer(String::new());
        if write!(data, "{}", Backtrace::force_capture()).is_err() {
            stack.incomplete = true;
        }
        stack.parse(&data.0);
    }
    let incomplete = !unwind || stack.incomplete || stack.parts.is_empty();
    (stack.parts, incomplete)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_frames_strip_paths_generics_and_runtime_text() {
        let mut captured = Stack::default();
        captured.parse("    0: trace7_server::native::peer::serve::{{closure}}\n             at /Users/private/project/server/src/native/peer.rs:46:3\n    1: trace7_server::native::prepare::<PrivateType>\n    2: std::panicking::panic_any\n    3: trace7_server::AKIAsecret\n    4: trace7_server::mail?token=SECRET\n    5: trace7_rules::xxx4556666655544444333322222222");
        assert!(captured.incomplete);
        assert_eq!(
            captured.parts,
            [
                "    at trace7_server.native.peer.serve (native:46:3)\n    at trace7_server.native.prepare (native)"
            ]
        );
        assert_eq!(
            site("/private/build/game/rust/server/src/native/commands.rs").unwrap(),
            "server.src.native.commands.rs"
        );
        assert!(site("/Users/private/.cargo/registry/src/dev.rs").is_none());
        assert_eq!(
            site(r"C:\private\game\rust\visibility\src\lib.rs").as_deref(),
            Some("visibility.src.lib.rs")
        );
        assert_eq!(site("src/dispatch.rs").as_deref(), Some("src.dispatch.rs"));
    }

    #[test]
    fn bare_dwarf_names_require_a_first_party_source_file() {
        let mut captured = Stack::default();
        captured.parse(concat!(
            "   0: dispatch\n             at ./server/src/native/commands.rs:40:12\n",
            "   1: handle<PrivateType>\n             at /private/build/rules/src/turns.rs:7:21\n",
            "   2: {closure#1}\n             at ./server/src/main.rs:66:11\n",
            "   3: handler\n             at /dev/source/vendor/src/handle.rs:6:18\n",
            "   4: capture\n             at ./server/src/diagnostic/stack.rs:12:19\n",
            "   5: unqualified\n",
        ));
        assert_eq!(
            captured.parts,
            [concat!(
                "    at server.src.native.commands.rs.dispatch (native:40:12)\n",
                "    at rules.src.turns.rs.handle (native:7:21)\n",
                "    at server.src.main.rs (native:66:11)",
            )]
        );
    }

    #[test]
    fn a_deep_stack_keeps_only_whole_frames_inside_the_collector_budget() {
        let mut trace = Stack::default();
        let deep = format!("trace7_server.{}", "m".repeat(300));
        for _ in 0..128 {
            trace.push(&deep, Some((125, 9)));
        }
        assert_eq!(trace.parts.len(), PARTS);
        assert!(trace.incomplete);
        for part in trace.parts {
            assert!(part.len() <= PART_BYTES);
            assert!(
                part.lines()
                    .all(|line| line == format!("    at {deep} (native:125:9)"))
            );
        }
    }
}
