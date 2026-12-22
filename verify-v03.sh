#!/bin/sh
set -eux
rustc --version
cargo fmt --all --check
RUSTFLAGS="-D warnings" cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release -p syssim-cli --locked
cargo check --locked -p syssim-core -p syssim-ir --target wasm32-unknown-unknown
wasm-bindgen --version
sh studio/build.sh
ls -l studio/pkg/engine_bg.wasm studio/index.html
python3 verification/performance.py
node studio/smoke.cjs
python3 studio/browser_test.py
sim=target/release/syssim
ex=examples/flash_sale
i="$ex/flash_sale.infra"
p="$ex/order_api.prof"
o="$ex/black_friday.op"
v=verification
"$sim" hunt "$i" --profile "$p" "$o" --out-counterexample "$v/fail.op"
rc=0
"$sim" run "$i" --profile "$p" "$v/fail.op" || rc=$?
test "$rc" = 1
echo 'PASS counterexample reproduces SLA failure'
"$sim" optimize "$i" --profile "$p" "$o" --trials 16 --write-best "$v/optimized.infra"
"$sim" check "$v/optimized.infra" --profile "$p" "$o"
"$sim" run "$v/optimized.infra" --profile "$p" "$o" --json "$v/best.json"
python3 -c 'import json; a,b=[json.load(open("verification/"+f+".json")) for f in ("a","best")];assert b["pass"] and (b["cost"]["monthly_usd"]<a["cost"]["monthly_usd"] or b["p99_us"]<a["p99_us"])'
"$sim" build "$i" --target docker --out "$v"
"$sim" build "$i" --target k8s --out "$v"
"$sim" import --from-compose "$v/docker-compose.yml" --out "$v/imported.infra"
"$sim" check "$v/imported.infra"
"$sim" import --from-k8s "$v/kubernetes.yaml" --out "$v/imported-k8s.infra"
"$sim" check "$v/imported-k8s.infra"
for f in "$v/imported.infra" "$v/imported-k8s.infra";do
 grep 'edge gateway' "$f"
 grep 'cache redis' "$f"
 grep 'postgres .*replica_count: 2 pool_max: 80' "$f"
 grep 'orders service .*replicas: 4' "$f"
done
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$sim" diff "$i" "$v/optimized.infra" --profile "$p" "$o" --md "$v/pr_report.md" --json "$v/diff.json"
"$sim" diff "$i" "$v/optimized.infra" --profile "$p" "$o" --md "$tmp/replay.md" --json "$tmp/replay.json"
cmp "$v/pr_report.md" "$tmp/replay.md"
cmp "$v/diff.json" "$tmp/replay.json"
rc=0
"$sim" diff "$v/optimized.infra" "$i" --profile "$p" "$o" || rc=$?
test "$rc" = 1
echo 'PASS deterministic CI reports and reverse regression exit 1'
echo 'SysSim v0.3 gates 1-9 passed'
