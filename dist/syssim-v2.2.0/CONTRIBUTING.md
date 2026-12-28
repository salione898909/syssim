# Contributing to SysSim

Start with a focused regression test. From the workspace root run

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 scripts/audit151.py --check
```

For the complete Linux release audit run either `python3 verify_v15.py` or `python3 scripts/audit151.py`. Both execute gates 1 through 64, write verification/v151.log and create the source ZIP one directory above the workspace. Use an isolated checkout. The suite rebuilds generated outputs and runs timed loopback tests. A working Docker daemon also enables a local retrospective. Keep the host idle for benchmarks. See .github/workflows/ci.yml for toolchain setup. Preload Rust dependencies with cargo fetch --locked and Go modules with go -C benchmarks/blind_test_stack/go_api mod download. Use Python 3.11 or newer.

Keep the terminal printable ASCII (`non_ascii == 0`), preserve key-press filtering and derive its title from the crate version. Test seeded simulation changes with repeated runs and old fixtures. Preserve waiter expiry and slot accounting.

Never relax docs/SCORING_SPEC_V14_1.md, delete witness logs or change docker-evidence/. Keep public commitments and every attempt, including failures, aborts and withdrawals. Label reused measurements retrospective and publish both fresh locks before scoring either experiment. Do not commit partner secrets, production data or unapproved identifiers. Use SECURITY.md for private reports.
