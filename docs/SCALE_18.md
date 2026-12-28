# SysSim 1.8 model guide

**Confidence: ESTIMATE** for these synthetic examples. No live GPU, Kubernetes or cell deployment was measured. Generic hardware calibration does not establish token timing accuracy. Use measured inputs and retain a separate holdout for validation. Run from the bundle or source root with syssim on PATH.

## Gateway to GPU

```sh
d=examples/ai_rag_gateway
syssim run "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" --json rag.json
syssim tui "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" --snapshot 145x40 --ascii
```

The edge and API route Redis misses through Postgres to the GPU. Compare with a copy of load.op after removing the /long workload and kill event to separate the quiet case. The database approximates retrieval time. There is no vector index model. Use endpoint calls such as `call llm_serve { prompt_tokens: 1500 output_tokens: 300 }`. The optional prompt_tokens_max and output_tokens_max provide seeded uniform upper bounds.

Each device group is one model replica with pooled memory and bandwidth. GB and KB use the language's binary memory units. The scheduler reserves the whole sequence in 16-token pages against total device memory minus weights. Admission is FIFO. Oversized prompts and sequences cannot be admitted. A queued request can hit its deadline. Continuous batching refills vacancies on iteration boundaries. Static batching waits for the longest sequence. Each iteration includes prefill time at the configured aggregate rate, then a weight and active KV read at aggregate effective bandwidth. Interconnect, detailed kernels, speculative decoding and prefix reuse are outside this approximation.

TTFT includes upstream waiting. TPOT measures subsequent token intervals including competing prefills. Percentiles use histograms, so expect some quantization. Inspect errors and KV rejects alongside latency since requests with no token contribute no TTFT sample. Use `assert ttft_p99 <= 500ms` and `assert tpot_p99 <= 40ms` to apply stricter objectives. USD per million output tokens amortizes estimated cost over simulated output.

Hardware references for [H100](https://www.nvidia.com/en-us/data-center/h100/), [A100](https://www.nvidia.com/en-us/data-center/a100/) and [L40S](https://www.nvidia.com/en-us/data-center/l40s/) use dense tensor peaks and rounded bandwidth. No native FP8 is assumed for A100. [Runpod](https://www.runpod.io/pricing) hourly examples are illustrative, with 730 hours per month. Check prices for your region and reservation terms.

## Autoscaling

```sh
d=examples/hpa_lag
syssim run "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op"
```

This scenario intentionally fails. The 100 to 500 RPS step begins at 30 s. The controller starts four pods at 75 s and three at 90 s. The first group serves at 120 s. Raising replicas and min to six covers the burst at higher idle cost. The timeline gives microseconds, node ID, ready count and warming count. Warming pods incur cost immediately. The demand proxy uses offered workload and CPU service time, with a service lane per ready replica. It approximates utilization without a live metrics server. Removing sync_period selects the original controller. P009 detects CPU HPA and automatic CPU VPA because changing CPU requests also changes the HPA utilization ratio. Use recommendation mode or an independent HPA signal.

## FinOps

```sh
d=examples/finops
syssim optimize "$d/cluster.infra" --profile "$d/app.prof" "$d/load.op" \
  --budget 60 --search-replicas 1..16 --search-pool-max 1..32 \
  --search-max-inflight 32,64,128,256 --json pareto.json --md pareto.md \
  --html pareto.html --out-best best.infra
syssim run best.infra --profile "$d/app.prof" "$d/load.op"
```

The bounded search walks combinations without replacement using a seeded coprime stride. It targets the first ordinary service and database. Use self-contained inputs. The frontier is exact among evaluated valid combinations. Unsampled combinations can improve it. All scenario assertions must pass to qualify for cheapest passing. The latency objective switches to TTFT on GPU topologies. A fast failed point may shed most traffic, so check error rate and verdict.

## Cell isolation

```sh
d=examples/cell_saas
for layout in shared strict shuffle; do
  syssim run "$d/$layout.infra" --profile "$d/app.prof" "$d/load.op" --json "$layout.json"
done
```

Compare each against quiet.op. The aggregate SLO intentionally fails during the noisy burst. One cell pool models dedicated serial lanes. A seeded permutation balances primary assignments, then each tenant chooses the earliest available lane among its fixed choices. Additional requests arrive together with the noisy tenant's ordinary requests. A tenant counts as impacted if its p99 breaks the latency ceiling or errors exceed 1%. The two cohort percentiles pool request latencies within each group. Added capacity cost compares the replicated node with one copy. Results depend on tenant count, seed, burst shape and SLA. For example, changing to 16 tenants increased the unaffected shuffle p99 to 2542 us in development. The 100-tenant example illustrates one workload, with no general isolation guarantee.
