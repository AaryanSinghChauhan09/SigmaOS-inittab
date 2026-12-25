# SigmaOS-inittab

SysV inittab parser and runlevel action dispatcher: 14 action keywords, per-action runlevel rules, boot+runlevel action plans.

## Status & Architecture
- **Maturity:** `Beta`
- **Provides:** `inittab-parser`, `runlevel-planner`, `init-actions`
- **Depends On:** None declared
- **Test Evidence:** 19 tests green; CLI e2e verified (demo plans, parse/plan/default on file)
- **Source Modules:** `src/inittab.rs`, `src/lib.rs`, `src/main.rs`

## Verification
```sh
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```
