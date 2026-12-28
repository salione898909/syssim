# SysSim 2.1 field guide

The examples are synthetic estimates. A passing benchmark confirms that a modeled failure happened as expected. It does not establish production accuracy.

## Try the lab

Open `studio/index.html` from disk. Choose **Chaos lab** and select a workload. The fault buttons switch to their relevant workload. Flash traffic and Redis loss can run together. Reset clears that workload’s faults and overrides. The orange point is your configuration. Green points minimize latency and cost among the sampled configurations. Check the error rate too, since a fast rejection can look efficient. Hover to inspect a point. **Copy Share Link** saves the preset, controls and faults in the fragment. With different file locations, copy the part starting at #lab= to the end of the other local URL.

## Run locally

Use the executable in the distribution or build with `cargo build --locked --release -p syssim-cli` and add target/release to PATH.

```sh
syssim bench-pack --json out/scores.json --md out/scores.md
syssim run examples/blueprints/04_autonomous_agent_workflow.syssim --json agent.json
syssim slo examples/blueprints/01_ecommerce_flash_sale.syssim --target-availability 0.999 --target-p99-ms 250 --window-days 30 --prometheus-out out/alerts.yaml --grafana-out out/dashboard.json --json out/slo.json
syssim plan-gate --plan examples/plan-regression.json --fail-on-monthly-cost-delta-usd 100 --fail-on-p99-regression-pct 15 --fail-on-policy-severity error --sarif out/report.sarif --junit out/report.xml --pr-comment out/review.md --json out/gate.json
```

The last example deliberately returns 2. A pass returns 0 and invalid inputs return 1. A blueprint joins cluster, profile and scenario documents in that order. In the scorecard JSON, comparisons hold workload and seed fixed while changing the breaker, isolation strategy, GPU placement or replication mode. The healthy agent comparison removes faults.

## Agent accounting

Declare services and databases before the workflow. Use the workflow as a single route root. Each task enters the service once, releases its worker and performs serial reasoning turns. Listed tools run in order with independent call probabilities. Tool retries start a new turn with a larger context. The nominal turn count is avg_steps. Additional loops can follow the last nominal turn. The pinned seed controls choices. A linear context increase makes cumulative input tokens quadratic in turns. No inference provider is contacted.

Set llm_cluster to hosted or the name of an earlier GPU node. A linked cluster runs its real batching model. Its capacity charge is already included in GPU costs. Per-token prices default to zero there unless supplied as an extra charge. Cached pricing applies to the configured GPU prefix share. Hosted prices are USD per million tokens. The workflow checks step, token and dollar ceilings before billing a turn. A wall timeout can interrupt a billed turn. A separate simulator safety stop returns an error at 10,000 turns per task or five million total turns if more work is needed. P011 identifies incomplete controls. Monthly agent spend extrapolates the submitted load over 30 days. Existing infrastructure pricing retains its 730-hour convention. The multiplier compares mean task spend with a same-seed run without chaos. A zero-cost baseline has no defined ratio.

## Terraform projection and CI

Use a local Terraform 1.x JSON format plan. Keep raw plans private. The projection is a single synthetic request path with an optional workload file for /request, or a complete single-scenario blueprint. It aggregates supported compute counts, takes the smallest DB pool, puts caches and queues on the path and bills NAT or CDN traffic on ingress. The default is 400 RPS for four seconds. Use tags.pool_max for an explicit pool size. Missing sizes use one compute unit and 16 connections. GPU families p4, p5 and g5/g6 use A100, H100 and L40S estimates respectively. A full blueprint keeps its own topology and overlays first non-HPA service replicas, first DB pool and first billing link. Inspect ignored addresses, capacity defaults and the before/after cost breakdown. Unknown provider values, multi-service routing and individual resource causality need operator review. SARIF identifies likely changed resources in plan.json. Pass the file at that path for matching annotations. The policy compares new violations, including a 25% cost change check. The none setting disables policy blocking while regression rules stay active.

After publication, use the root action in a Linux job after producing plan.json.

```yaml
- uses: salione898909/syssim@v2.1.0
  with:
    plan: plan.json
    p99: '15'
    cost: '500'
```

Grant pull-requests write for the sticky review and security-events write for scanning. For read-only jobs set both comment and upload to 'false'. Avoid privileged jobs on untrusted checkouts. CI replaces the Homebrew and Windows digests with the hosted archives' actual SHA-256 values. The distribution's portable Windows manifest matches the local cross-build archive. No public package registration is implied.

## SLO assumptions

The bad-request ratio includes failed requests and successful requests strictly slower than the threshold. The headline uses the highest burn across baseline and fault cases. Each case is a constant-rate projection, with null exhaustion at zero burn. The baseline removes chaos events while preserving traffic windows. Alerts use the classic http_request_duration_seconds histogram with service and status labels. Set service to the cluster name, expose a bucket matching the latency threshold in seconds and select the Prometheus data source in Grafana. The dashboard’s simulated p99 and fault exposure are snapshot values. Monitor live budget and burn on the other two panels. The alert windows are fixed at 1h/5m, 6h/30m, 1d/2h and 3d/6h. Review routing and runbook annotations before deploying.
