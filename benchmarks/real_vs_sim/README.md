# Live validation

Build from the workspace root with `cargo build --locked --release`. Run `python3 benchmarks/real_vs_sim/compare.py` with a working Docker daemon, Compose v2 with --wait support, and access to container images and Python packages. The script builds the API, starts Nginx, Gunicorn, Redis and Postgres, then runs k6 inside the Compose network. It uses an isolated project name and tears down that project and its volumes on exit. The database password is for this local network only.

After warmup, six closed-loop samples at 1, 2, 3, 4, 6 and 8 virtual users fit the USL up through the 4 and 8 user levels. Additional concurrency levels identify baseline, alpha and beta. Independent open-loop training runs at 100 and 200 requests/s supply latency estimates. The harness estimates CPU time from median latency after deducting modeled network, Redis and DB costs. It approximates the remaining tail with uniform ingress jitter. The simulated 500 requests/s prediction is written before measuring the live 5× case. Each measurement lasts 20 seconds.

The script rejects dropped iterations and HTTP errors. It writes training.json, fit.prof, work.infra, work.prof, holdout.op, sim.json and validation.json in this directory. The last file records the measured holdout and the absolute relative p99 error. A score below 0.90 or error at or above 0.15 fails the gate. A failed run may leave partial output. Run in a clean copy to avoid mixing measurements.

**Pending** — The build environment denied access to the Docker socket before the database image could be pulled. No real R² or p99 error is reported. The fixture in examples/synthetic.csv is exclusively for checking the calibration implementation.
