# Enterprise simulations in 2.2

Run from the repository root with the release CLI on PATH.

```sh
e=examples/enterprise
syssim run "$e/gateway.syssim" --json traffic.json
syssim check "$e/spot.syssim"
syssim dora-pack --baseline "$e/spot.syssim" --remediated "$e/protected.syssim" --out-dir evidence
(cd evidence && sha256sum -c EVIDENCE_SHA256SUMS.txt)
syssim counterfactual --trace examples/incident_replay/incident.jsonl --base "$e/checkout-1.syssim" --candidate small="$e/checkout-3.syssim" --candidate medium="$e/checkout-12.syssim" --candidate large="$e/checkout-24.syssim" --markdown-out review.md --json-out review.json
```

The Spot check intentionally exits 2 for P013. Compare the protected model with the same reclamation wave. A disruption budget limits voluntary drain. Forced reclaim still removes unprotected capacity. Reduce notice below provisioning plus drain to see the remaining interruption. Spot savings depend on the modeled mix and exclude unrelated charges such as egress.

In the gateway example, batch calls compete with chat for primary token and request budgets. Compare interactive_reserve_pct of 70 and 0. Set semantic_cache_hit_rate to 0.6 to model avoided calls. Set overload_529_prob on the primary to exercise overload routing. P012 checks provider redundancy, limits and retry safety. Monthly figures extrapolate simulated usage and prices.

## Interpreting evidence

Use an empty directory. The control removes declared faults, the surge triples load and the fault trial repeats the declared events. Additional cases depend on topology. Keep the same seed, workload, endpoint order and faults for each pair. RTO takes the maximum of observed failure-to-next-success intervals and modeled database and Spot blackouts. An unresolved final failure fails the trial. RPO counts modeled lost writes. Defaults are 5000 ms, zero writes and 10 error basis points. A verified result requires a baseline finding, a changed model, passing retests and no remaining policy findings. Open findings return exit 1. Archive the manifest digest independently to detect replacement. This simulation supplies evidence for review and cannot establish legal compliance.

Replay uses the same trace and seed for all candidates. Ranking minimizes errors then monthly cost, with ties broken by name. Burn counts failures and successes slower than 250 ms against a 0.1% budget. Cost per thousand prevented errors scales monthly cost delta by 1000 divided by errors avoided in this trace. Undefined ratios appear as null. These are model estimates without independent live validation.
