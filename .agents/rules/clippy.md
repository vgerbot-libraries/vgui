---
name: clippy
description: Rust changes MUST pass Clippy with warnings denied. Run Clippy after the final edit and before committing or pushing; fix reported warnings in code rather than suppressing them without justification. Applies to all Rust targets and tests.
globs:
  - "**/*.rs"
  - "**/Cargo.toml"
paths:
  - "crates/**"
  - "examples/**"
  - "tests/**"
  - "benches/**"
  - "Cargo.toml"
trigger: auto
tags: [rust, clippy, lint, verification, ci]
---

# Rule: Clippy Verification

CI runs Clippy with all targets and warnings denied. Every Rust change MUST
satisfy the same lint standard before it is reported complete.

## Mandatory verification

After the final Rust edit, run Clippy for each affected package, including its
tests and other targets:

```bash
cargo +nightly clippy -p <package> --all-targets -- -D warnings
```

For workspace-wide changes, shared crates, dependency or lint configuration
changes, and before committing or pushing, run the CI command:

```bash
cargo +nightly clippy --workspace --all-targets -- -D warnings
```

A successful `cargo check`, `cargo build`, or `cargo test` does NOT substitute
for Clippy. Formatting is checked separately with:

```bash
cargo fmt --all -- --check
```

## Resolving findings

- Fix the underlying design or code issue: simplify argument count with a
  cohesive parameter type, extract complex types into aliases, use the
  suggested iterator method, and remove unnecessary code.
- Update all callers and affected tests as part of the fix.
- Do not silence a finding with `#[allow(...)]` unless the lint is a false
  positive or satisfying it would conflict with a required API or invariant.
  In that case, narrow the allowance to the smallest scope and document the
  concrete reason.
- Re-run Clippy after every subsequent edit. The final state MUST produce no
  Clippy errors under `-D warnings`; do not claim completion while the check
  is failing.
