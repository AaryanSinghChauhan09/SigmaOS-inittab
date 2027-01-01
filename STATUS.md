# SigmaOS-inittab — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-inittab` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** SysV inittab parser and runlevel action dispatcher
- **Working State**: Working — CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 19 tests green (sample parse 12 entries, boot+runlevel plan ordering, respawn flag, malformed/unknown-action/bad-runlevels/dup-id/dup-singleton/sysinit-runlevel rejection, empty-runlevel + 0/6 exception, no-default, colon-preserving process); e2e: `demo` prints correct boot→runlevel2→runlevel0 plans, `parse`/`plan`/`default` verified on synthetic file.
- **Next Milestone**: `utmp` runlevel tracking, respawn supervision loop (with backoff), askfirst console prompt, powerfail event wiring
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

`inittab.rs` (14 `Action` variants with per-action runlevel rules; `Entry`; `Inittab` with by_id/for_runlevel/default_runlevel; `parse()` with line-numbered `InittabError`; `plan()` → `PlanStep::Boot`/`Runlevel` with `respawns()`) · CLI `parse`/`plan`/`default`/`demo`.

## 3. Architecture

Single mechanism-only module over the fleet `ComponentLifecycle` scaffold; pure parsing/planning, no unsafe, no process execution.

## 4. Honest limits & scope split

Planning layer only — execution belongs to an init runtime. `SigmaOS-runlevel` (planned "runlevel state machine") is subsumed by this component's plan/transition model; consolidate on publish.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** utmp tracking, respawn supervision, askfirst prompt, powerfail wiring
- **Test evidence:** 19 tests green; CLI e2e verified (demo plans, parse/plan/default on file)
- Declared next milestone: utmp tracking, respawn supervision, askfirst prompt, powerfail wiring
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
