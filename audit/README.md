# Offline v1.2 audit

Start with syssim-v1.2-audit.md. The audit directory contains an x86-64 Linux CLI and the evidence. The source directory contains the Rust workspace and supporting fixtures. The patch applies from the root of the original v1.2 workspace.

From the extracted archive root on Linux run

    chmod +x audit/syssim
    python3 audit/replay.py

On Windows with Rust installed, build from source in PowerShell

    cd source
    cargo build --release --locked -p syssim-cli
    python ..\audit\replay.py .\target\release\syssim.exe

The script returns 0 when the **expected model failure** and the audit checks are reproduced. Its blind-test subprocess returns 1. The original loopback address is used solely to verify the committed HTTP request. No server is required. The script checks the known source hashes and replaces only derived evidence. Use Python 3.10 or newer with assertions enabled.

For a direct check on Linux, from the audit directory run

    ./syssim blind-test original/hard.infra --profile original/blind_calibrated_v12.prof original/blind.op --target-url http://127.0.0.1:41303/api/order --score-from-lock original/blind_prediction_v12.lock.json --rescore original/blind_test_v12.json --trace-timeouts events.jsonl --json rescore.json --md rescore.md

The new scoring policy also applies to live blind-test runs. Newly generated locks include the policy. The historical report under original retains the original verdict for provenance. Read rescore.json for the corrected verdict. JSONL timestamps and CSV time fields use simulated microseconds. A slot is reused across requests. Join by phase, start_us and slot for this single-attempt fixture. Trace event ordering is significant. The accounting script assumes one DB, one operation, no retries and one connection. The trace does not change the waiter algorithm.
