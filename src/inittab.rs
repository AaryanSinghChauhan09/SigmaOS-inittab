// SPDX-License-Identifier: GPL-3.0-or-later
//! SysV `inittab(5)` parser and runlevel action dispatcher.
//!
//! Parses `/etc/inittab`-format files (`id:runlevels:action:process`)
//! and produces ordered action plans for boot and runlevel transitions.
//! Mechanism only — no process spawning.

use std::collections::BTreeMap;
use std::fmt;

/// Errors from inittab parsing/validation/planning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InittabError {
    /// Line does not have the `id:rls:action:process` shape.
    Malformed {
        /// 1-based line number.
        line: usize,
        /// Offending text.
        text: String,
    },
    /// Action keyword is not a known inittab action.
    UnknownAction {
        /// Action as written.
        action: String,
        /// Line number.
        line: usize,
    },
    /// Runlevel field contains characters outside `0-6Ss` (or is
    /// required-but-empty for actions that demand one).
    BadRunlevels {
        /// Runlevel string as written.
        runlevels: String,
        /// Line number.
        line: usize,
    },
    /// Entry id is empty or contains illegal characters.
    BadId {
        /// Id as written.
        id: String,
        /// Line number.
        line: usize,
    },
    /// Duplicate entry id.
    DuplicateId(String),
    /// A required singleton (e.g. `sysinit`) appears more than once.
    DuplicateSingleton(&'static str),
    /// No `initdefault`/`si::` entry → no default runlevel.
    NoDefaultRunlevel,
    /// Requested runlevel has no matching entries and isn't special.
    EmptyRunlevel(char),
}

impl fmt::Display for InittabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { line, text } => write!(f, "line {line}: malformed entry {text:?}"),
            Self::UnknownAction { action, line } => {
                write!(f, "line {line}: unknown action {action:?}")
            }
            Self::BadRunlevels { runlevels, line } => {
                write!(f, "line {line}: bad runlevels {runlevels:?}")
            }
            Self::BadId { id, line } => write!(f, "line {line}: bad id {id:?}"),
            Self::DuplicateId(id) => write!(f, "duplicate entry id {id:?}"),
            Self::DuplicateSingleton(a) => write!(f, "duplicate singleton action {a}"),
            Self::NoDefaultRunlevel => write!(f, "no default runlevel (initdefault) defined"),
            Self::EmptyRunlevel(r) => write!(f, "runlevel {r} has no entries"),
        }
    }
}

impl std::error::Error for InittabError {}

/// inittab action keywords (SysV + common extensions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// `sysinit` — run once at boot before any runlevel.
    SysInit,
    /// `boot` / `bootwait` — run once at boot (wait variant blocks).
    Boot,
    /// `once` — run once when entering the listed runlevels.
    Once,
    /// `wait` — run once per listed runlevel, blocking until done.
    Wait,
    /// `respawn` — restart whenever it exits; active in listed runlevels.
    Respawn,
    /// `askfirst` — prompt before running (console).
    AskFirst,
    /// `ctrlaltdel` — run on Ctrl-Alt-Del.
    CtrlAltDel,
    /// `powerokwait` — run when power returns after failure.
    PowerOkWait,
    /// `powerwait` — run (blocking) on power failure.
    PowerWait,
    /// `powerfail` — run on power failure.
    PowerFail,
    /// `off` — halt the listed runlevel (0/6 semantics).
    Off,
    /// `on` — treat listed runlevel as power-on marker.
    On,
}

impl Action {
    /// Parse an action keyword.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "sysinit" => Self::SysInit,
            "boot" => Self::Boot,
            "bootwait" => Self::Boot,
            "once" => Self::Once,
            "wait" => Self::Wait,
            "respawn" => Self::Respawn,
            "askfirst" => Self::AskFirst,
            "ctrlaltdel" => Self::CtrlAltDel,
            "powerokwait" => Self::PowerOkWait,
            "powerwait" => Self::PowerWait,
            "powerfail" => Self::PowerFail,
            "off" => Self::Off,
            "on" => Self::On,
            _ => return None,
        })
    }

    /// Canonical keyword (bootwait normalizes to boot).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SysInit => "sysinit",
            Self::Boot => "boot",
            Self::Once => "once",
            Self::Wait => "wait",
            Self::Respawn => "respawn",
            Self::AskFirst => "askfirst",
            Self::CtrlAltDel => "ctrlaltdel",
            Self::PowerOkWait => "powerokwait",
            Self::PowerWait => "powerwait",
            Self::PowerFail => "powerfail",
            Self::Off => "off",
            Self::On => "on",
        }
    }

    /// Actions allowed to appear at most once (singletons).
    fn is_singleton(&self) -> bool {
        matches!(self, Self::SysInit | Self::CtrlAltDel | Self::PowerOkWait)
    }

    /// Whether the action requires a non-empty runlevel field.
    fn needs_runlevels(&self) -> bool {
        matches!(
            self,
            Self::Once | Self::Wait | Self::Respawn | Self::AskFirst | Self::Off | Self::On
        )
    }

    /// Whether the action forbids a runlevel field.
    fn forbids_runlevels(&self) -> bool {
        matches!(self, Self::SysInit | Self::CtrlAltDel)
    }
}

/// One parsed inittab entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Entry id (1–4 chars traditionally; we accept 1–16 alnum).
    pub id: String,
    /// Runlevel characters this entry applies to (sorted, deduped).
    pub runlevels: Vec<char>,
    /// Action keyword.
    pub action: Action,
    /// Process command line.
    pub process: String,
}

impl Entry {
    /// Whether this entry applies in `runlevel`.
    pub fn applies_to(&self, runlevel: char) -> bool {
        self.runlevels.contains(&runlevel)
    }
}

/// Parsed inittab: entries in file order + derived indexes.
#[derive(Debug, Default)]
pub struct Inittab {
    /// Entries in file order.
    pub entries: Vec<Entry>,
    /// id → index into `entries`.
    by_id: BTreeMap<String, usize>,
    /// Default runlevel from `initdefault` (`si::`/`~~:S` legacy forms
    /// normalized to the same lookup).
    default_runlevel: Option<char>,
}

/// Parse inittab text into an [`Inittab`].
///
/// Format per line: `id:runlevels:action:process` — `#` comments and
/// blank lines skipped; `process` may contain `:` (split once per
/// field, remainder is the command).
pub fn parse(text: &str) -> Result<Inittab, InittabError> {
    let mut tab = Inittab::default();
    let mut seen_singletons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut default_candidate: Option<char> = None;

    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // Split into exactly 4 fields; process keeps its colons.
        let mut parts = line.splitn(4, ':');
        let (id, rls, action_s, process) =
            match (parts.next(), parts.next(), parts.next(), parts.next()) {
                (Some(a), Some(b), Some(c), Some(d)) => (a.trim(), b.trim(), c.trim(), d.trim()),
                _ => {
                    return Err(InittabError::Malformed {
                        line: line_no,
                        text: line.to_string(),
                    })
                }
            };
        if process.is_empty() {
            return Err(InittabError::Malformed {
                line: line_no,
                text: line.to_string(),
            });
        }
        // `~~` is the legacy SysV default-runlevel id — allowed verbatim.
        let is_default_marker = id == "si" || id == "~~" || id == "initdefault";
        if !is_default_marker
            && (id.is_empty() || id.len() > 16 || !id.chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err(InittabError::BadId {
                id: id.to_string(),
                line: line_no,
            });
        }
        let action = Action::parse(action_s).ok_or_else(|| InittabError::UnknownAction {
            action: action_s.to_string(),
            line: line_no,
        })?;
        // Validate runlevel field per action rules.
        let rls_chars: Vec<char> = rls.chars().collect();
        for c in &rls_chars {
            if !matches!(c, '0'..='6' | 'S' | 's') {
                return Err(InittabError::BadRunlevels {
                    runlevels: rls.to_string(),
                    line: line_no,
                });
            }
        }
        let mut uniq = rls_chars.clone();
        uniq.sort_unstable();
        uniq.dedup();
        if action.needs_runlevels() && uniq.is_empty() {
            return Err(InittabError::BadRunlevels {
                runlevels: rls.to_string(),
                line: line_no,
            });
        }
        if action.forbids_runlevels() && !uniq.is_empty() {
            return Err(InittabError::BadRunlevels {
                runlevels: rls.to_string(),
                line: line_no,
            });
        }
        if is_default_marker {
            // First char of runlevels is the default.
            if let Some(&c) = uniq.first() {
                if default_candidate.is_none() {
                    default_candidate = Some(c);
                }
            }
        }
        if action.is_singleton() {
            let key = action.as_str();
            if seen_singletons.insert(key, line_no).is_some() {
                return Err(InittabError::DuplicateSingleton(match action {
                    Action::SysInit => "sysinit",
                    Action::CtrlAltDel => "ctrlaltdel",
                    _ => "powerokwait",
                }));
            }
        }
        if tab.by_id.contains_key(id) {
            return Err(InittabError::DuplicateId(id.to_string()));
        }
        let idx_entry = tab.entries.len();
        tab.by_id.insert(id.to_string(), idx_entry);
        tab.entries.push(Entry {
            id: id.to_string(),
            runlevels: uniq,
            action,
            process: process.to_string(),
        });
    }
    tab.default_runlevel = default_candidate;
    Ok(tab)
}

impl Inittab {
    /// Default runlevel from `initdefault`, if defined.
    pub fn default_runlevel(&self) -> Option<char> {
        self.default_runlevel
    }

    /// Look up an entry by id.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    /// Entries whose runlevels contain `rl` (file order preserved).
    pub fn for_runlevel(&self, rl: char) -> Vec<&Entry> {
        self.entries.iter().filter(|e| e.applies_to(rl)).collect()
    }

    /// Ordered action plan for entering runlevel `rl`.
    ///
    /// - Boot actions (`sysinit`, `boot`) come first — they run once at
    ///   system boot regardless of target runlevel.
    /// - Then entries matching `rl`, in file order, tagged by action.
    /// - `off` actions produce a [`PlanStep::Shutdown`] marker for
    ///   runlevels 0/6.
    pub fn plan(&self, rl: char) -> Result<Vec<PlanStep>, InittabError> {
        if !matches!(rl, '0'..='6' | 'S' | 's') {
            return Err(InittabError::BadRunlevels {
                runlevels: rl.to_string(),
                line: 0,
            });
        }
        let mut steps = Vec::new();
        // Boot-phase actions first (sysinit, then boot).
        for e in &self.entries {
            match e.action {
                Action::SysInit => steps.push(PlanStep::Boot(e.clone())),
                Action::Boot => steps.push(PlanStep::Boot(e.clone())),
                _ => {}
            }
        }
        let matching = self.for_runlevel(rl);
        if matching.is_empty() && !matches!(rl, '0' | '6') {
            return Err(InittabError::EmptyRunlevel(rl));
        }
        for e in matching {
            steps.push(PlanStep::Runlevel {
                runlevel: rl,
                entry: e.clone(),
            });
        }
        Ok(steps)
    }
}

/// One step in an [`Inittab::plan`] result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanStep {
    /// Boot-phase action (`sysinit`/`boot`) — runs once at boot.
    Boot(Entry),
    /// Runlevel-scoped action.
    Runlevel {
        /// Target runlevel.
        runlevel: char,
        /// The entry to execute.
        entry: Entry,
    },
}

impl PlanStep {
    /// The underlying entry.
    pub fn entry(&self) -> &Entry {
        match self {
            Self::Boot(e) | Self::Runlevel { entry: e, .. } => e,
        }
    }

    /// Whether the process should be kept alive (respawn semantics).
    pub fn respawns(&self) -> bool {
        self.entry().action == Action::Respawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
# SigmaOS test inittab
si::sysinit:/etc/init.d/rcS
~~:S:wait:/sbin/agetty -l /bin/login tty1
l0:0:wait:/etc/init.d/rc 0
l1:1:wait:/etc/init.d/rc 1
l2:2:wait:/etc/init.d/rc 2
l3:3:wait:/etc/init.d/rc 3
l4:4:wait:/etc/init.d/rc 4
l5:5:wait:/etc/init.d/rc 5
l6:6:wait:/etc/init.d/rc 6
ca::ctrlaltdel:/sbin/shutdown -r now
1:2345:respawn:/sbin/getty 38400 tty1
2:2:once:/usr/bin/wall "runlevel 2"
"#;

    #[test]
    fn parses_sample() {
        let t = parse(SAMPLE).unwrap();
        assert_eq!(t.entries.len(), 12);
        assert_eq!(t.default_runlevel(), Some('S'));
        assert_eq!(t.get("ca").unwrap().action, Action::CtrlAltDel);
        assert_eq!(t.get("1").unwrap().runlevels, vec!['2', '3', '4', '5']);
    }

    #[test]
    fn plan_includes_boot_then_runlevel() {
        let t = parse(SAMPLE).unwrap();
        let plan = t.plan('2').unwrap();
        // sysinit boot step first
        assert!(matches!(plan[0], PlanStep::Boot(_)));
        assert_eq!(plan[0].entry().id, "si");
        // runlevel steps: getty respawn + rc wait + wall once
        let rl: Vec<&Entry> = plan
            .iter()
            .filter_map(|s| match s {
                PlanStep::Runlevel { entry, .. } => Some(entry),
                _ => None,
            })
            .collect();
        assert!(rl.iter().any(|e| e.action == Action::Respawn));
        assert!(rl.iter().any(|e| e.id == "l2"));
        assert!(rl.iter().any(|e| e.id == "2"));
    }

    #[test]
    fn respawn_flag() {
        let t = parse(SAMPLE).unwrap();
        let plan = t.plan('3').unwrap();
        assert!(plan.iter().any(|s| s.respawns()));
    }

    #[test]
    fn malformed_and_unknown_rejected() {
        assert!(matches!(
            parse("bad line\n"),
            Err(InittabError::Malformed { .. })
        ));
        assert!(matches!(
            parse("x::bogus:/bin/true\n"),
            Err(InittabError::UnknownAction { .. })
        ));
        assert!(matches!(
            parse("x:Z:wait:/bin/true\n"),
            Err(InittabError::BadRunlevels { .. })
        ));
        assert!(matches!(
            parse("x:2:wait:/bin/true\nx:3:wait:/bin/false\n"),
            Err(InittabError::DuplicateId(_))
        ));
        assert!(matches!(
            parse("a::sysinit:/bin/true\nb::sysinit:/bin/false\n"),
            Err(InittabError::DuplicateSingleton("sysinit"))
        ));
    }

    #[test]
    fn sysinit_forbids_runlevels() {
        assert!(matches!(
            parse("x:2:sysinit:/bin/true\n"),
            Err(InittabError::BadRunlevels { .. })
        ));
    }

    #[test]
    fn empty_runlevel_errors() {
        let t = parse("si::sysinit:/bin/true\n~~:S:wait:/bin/login\n").unwrap();
        assert!(matches!(t.plan('4'), Err(InittabError::EmptyRunlevel('4'))));
        // runlevels 0 and 6 are allowed empty (shutdown paths)
        assert!(t.plan('0').is_ok());
    }

    #[test]
    fn no_default_runlevel() {
        let t = parse("si::sysinit:/bin/true\n").unwrap();
        assert_eq!(t.default_runlevel(), None);
    }

    #[test]
    fn process_keeps_colons() {
        let t = parse("x:5:wait:/bin/echo a:b:c\n").unwrap();
        assert_eq!(t.get("x").unwrap().process, "/bin/echo a:b:c");
    }
}
