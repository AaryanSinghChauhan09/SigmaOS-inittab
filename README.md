# SigmaOS-inittab

SysV `inittab(5)` parser and runlevel action dispatcher for SigmaOS.

- **Category:** System Services
- **Engine:** inittab
- **Tier:** 2
- **Language:** Rust
- **Provides:** inittab parser, runlevel planner

## What it does

- **Full inittab parser** — `id:runlevels:action:process` records,
  `#` comments, blank lines, `process` fields retaining embedded `:`;
  legacy `~~`/`si`/`initdefault` default-runlevel markers.
- **14 action keywords** — `sysinit`, `boot`/`bootwait`, `once`,
  `wait`, `respawn`, `askfirst`, `ctrlaltdel`, `powerokwait`,
  `powerwait`, `powerfail`, `off`, `on` — with per-action runlevel
  field rules (sysinit/ctrlaltdel forbid runlevels; once/wait/
  respawn/etc. require them).
- **Validation** — id charset/length, runlevel alphabet `0-6Ss`,
  duplicate ids, singleton actions (sysinit/ctrlaltdel/powerokwait
  appear at most once), malformed lines — all fail-fast with typed
  `InittabError` carrying line numbers.
- **`plan(runlevel)`** — ordered `PlanStep`s: boot-phase actions
  (`sysinit`, `boot`) first, then runlevel-matching entries in file
  order; `respawns()` flag for keep-alive semantics; runlevels 0/6
  allowed empty (shutdown paths), others error `EmptyRunlevel`.
- **Indexes** — `by_id` lookup, `for_runlevel` filter, `default_runlevel`.

## CLI

```sh
sigmaos-inittab parse /etc/inittab
sigmaos-inittab plan /etc/inittab 2
sigmaos-inittab default /etc/inittab
sigmaos-inittab demo
```

## Honest limits

Parse/plan layer only — **no process spawning, no signals, no tty
handling**. This produces the ordered action plan; an init/runtime
component executes it.

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers
