#!/bin/sh
# From workspace root, run sh verify.sh >verification/v02.log 2>&1
set -eux
export RUSTFLAGS="-D warnings"
rustc --version
cargo fmt --all --check
cargo check --workspace --locked
cargo check -p syssim-core --target wasm32-unknown-unknown --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
python3 verify.py
sim=target/release/syssim
ex=examples/flash_sale
"$sim" fuzz "$ex/flash_sale.infra" --profile "$ex/order_api.prof" "$ex/black_friday.op" --trials 4
"$sim" build "$ex/flash_sale.infra" --out verification --target docker
"$sim" build "$ex/flash_sale.infra" --out verification --target k8s
docker compose -f verification/docker-compose.yml config -q
envoy --mode validate -c "$PWD/verification/envoy.yaml"
kubeconform -strict -summary verification/kubernetes.yaml
sh -n crates/syssim-emit/src/primary.sh
sh -n crates/syssim-emit/src/replica.sh
"$sim" check benchmarks/real_vs_sim/bench.infra
docker compose -f benchmarks/real_vs_sim/compose.yaml --profile bench config -q
k6 inspect -e CLIENTS=4 benchmarks/real_vs_sim/load.js >/dev/null
k6 inspect -e RATE=500 benchmarks/real_vs_sim/load.js >/dev/null
python3 benchmarks/real_vs_sim/smoke.py
if docker info >/dev/null; then
    python3 benchmarks/real_vs_sim/compare.py
else
    echo "Gate 8 harness checks passed. Live Docker run unavailable. Empirical R² and holdout accuracy remain unverified."
fi
