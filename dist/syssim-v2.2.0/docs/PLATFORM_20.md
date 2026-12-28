# SysSim 2.0 platform guide

Early Access. These are deterministic experiments on models. No new public witness, production incident, live GPU benchmark or live database promotion is claimed. Reproduce from the source or distribution root with the release CLI on PATH. An intentional SLO failure returns 1 and invalid inputs return 2.

## 1. Can a long prompt stall interactive decoding?

```sh
d=examples/ai_pd_disagg
for model in aggregated disagg_rdma disagg_tcp; do
  syssim run "$d/$model.infra" --profile "$d/app.prof" "$d/load.op" --json "$model.json"
done
```

Each configuration pays for six H100s. The mixed stream uses 512 and 8192 prompt tokens and a 16384-token batch limit. A limit of exactly 8192 can force a full-length prompt to wait for a batch boundary in aggregated mode, hiding interference at the expense of queueing. In this example the aggregated TPOT p99 is about 301 ms. With two prefill and four decode GPUs on RDMA it is about 15 ms. A different length mix can reverse the ranking.

- Aggregated remains the default. With pd_mode set to disaggregated, set prefill_gpus and decode_gpus in place of gpu_count. Weights must fit each pool. Prefill rate is per prefill GPU in split mode and the configured aggregate rate otherwise.
- The prefix hit rate is a fixed fraction of each prompt. Prefill and transfer use the uncached fraction. Decode reserves full 16-token pages including cached tokens. The saved-token counter rounds down per prompt. This approximates reuse without tracking prefix identity, eviction or physical page sharing.
- Prefill and the interconnect have separate FIFO availability clocks. Each transfer pays serialization at 50,000, 3,125 or 900,000 bytes per microsecond plus 15, 250 or 5 microseconds for rdma_400g, tcp_25g or nvlink. The p99 includes waiting for the wire. Decode admits ready jobs at iteration boundaries. Utilization is modeled busy time divided by the observation interval, capped at 100%. Use one device group per study for per-pool interpretation. Reserved prefill work is not reclaimed on cancellation.

## 2. What happens to acknowledged writes?

```sh
d=examples/db_failover_rpo
syssim check "$d/async.infra"
syssim run "$d/async.infra" --profile "$d/app.prof" "$d/load.op" --json async.json
syssim run "$d/sync_quorum.infra" --profile "$d/app.prof" "$d/load.op" --json quorum.json
```

The first two commands intentionally reject the design and fail the RPO assertion. P010 requires sync_quorum for critical writes. Clear critical_writes only after explicitly accepting the loss risk.

The profile sends writes at 300 RPS with a one-second rise to 500 RPS before the crash. The standby can replay 400 writes per second. Asynchronous commits enter a FIFO queue at SQL completion. Only committed, unapplied writes are lost at the crash. With synchronous replication the client waits for the modeled standby acknowledgment. Optional replication_delay adds propagation time. The lag metric is replay time outstanding in microseconds. This single representative standby models neither individual quorum members nor split brain.

The primary fails at 5 s. Primary requests during the four-second election fail. Old in-flight connections become invalid. The first pool's worth of new acquisitions after promotion pay a handshake while holding a slot. The example deliberately sets 110 ms handshakes against a 100 ms client deadline to expose 12 reconnect errors. The sync design protects RPO but incurs additional timeouts. A passing RPO assertion by itself says nothing about availability. Add an error-rate SLO for a rollout decision. Legacy db_writes remains supported. write_ratio selects a write deterministically per request and otherwise uses the configured read count.

## 3. Which network charges are avoidable?

```sh
d=examples/network_finops
syssim run "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" --json cost.json
syssim optimize "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" --budget 40 --json options.json --out-best best.infra
```

Link billing opts the model into explicit accounting. Untagged links then have no transfer charge. This replaces the legacy egress estimate to avoid double billing. Without tags the previous egress calculation remains in force. Set request_bytes and response_bytes to raw byte counts or language byte units. Transfer projections use decimal GB over 30 days. Provisioned compute and GPU fees keep the existing 730-hour convention.

| Tier | USD per GB |
|---|---:|
| same_az | 0 |
| cross_az | 0.01 per direction |
| cross_region | 0.02 |
| nat_gateway | 0.045 |
| internet_egress | 0.09 |
| cdn_egress | 0.008 |

These are scenario assumptions, with no provider-specific allowances. A billed hop counts the request and modeled response once per dispatch, including retries. A 1 GB request plus a 1 GB response costs $0.02 across AZs. The volume is summed across hops. DB links additionally charge the configured WAL bytes per submitted write per replica. Modeled responses may exceed actual bytes on errors. CDN pricing is an assumed delivery route. Use modeled cache hits to suppress origin calls. There is no automatic discovery of routes or CDN eligibility.

Declare billing_alternative on each link where another tier is feasible. Search samples those binary choices alongside replica, connection and admission limits. A change in tier assumes unchanged link performance. Model latency and topology changes separately. Recheck policies on the winning source. The least-cost SLO-passing design can still fail redundancy requirements.

## 4. Replay recorded incidents

```sh
d=examples/incident_replay
syssim replay --trace "$d/incident.jsonl" --base "$d/before.infra" --candidate "$d/after.infra" --profile "$d/app.prof" --json counterfactual.json --md counterfactual.md --html counterfactual.html
```

The bundled 40 arrivals were recorded by capture.py from a generated HTTP burst on loopback. They are a real timing capture of a controlled workload. No production export was supplied. The two designs compare two concurrent workers with 24. Error avoidance is a simulated counterfactual. The TRACE_REPLAY_ESTIMATE badge does not mean the service model has been calibrated.

Use ordered JSONL with timestamp_us and endpoint plus optional prompt_tokens, output_tokens, response_bytes and tenant_id. Simple two-column CSV uses timestamp_ms,endpoint. OTLP JSON uses resourceSpans and HTTP server entry spans, sorted by start time and truncated to microseconds. Both designs run the same sequence including simultaneous arrivals. The first event is time zero. The interval ends one microsecond after the final arrival, with a minimum one-second denominator. Short bursts can yield extreme monthly projections. CLI limits are one million arrivals and a one-day span. Keep client inputs self-contained. See [MCP](MCP_SERVER.md) for agent access.

## 5. Review readiness offline

```sh
d=examples/network_finops
syssim report "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" --policy examples/policy/production_policy.json --budget 40 --html readiness.html --json readiness.json
```

The example returns No-Go (exit 1). P007 detects a p99 increase between the fault-free control and the supplied fault. Without that policy the example passes its explicit SLOs. Go requires both runs for every scenario to pass, no enabled policy violations and a runnable hunt. A blocked hunt is identified in JSON. The bounded hunt probes the first scenario. Its hypothetical counterexamples are advisory. The same budget limits each search separately. The Pareto frontier is exact only among evaluated candidates. Preserve the inputs and the resulting JSON with the review.
