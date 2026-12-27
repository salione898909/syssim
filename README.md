> **Early Access** · v1.6.1 candidate. Three scored Docker trials failed. Kutt attempt 1 crashed before outage traffic.

# SysSim

SysSim is a deterministic microsecond discrete-event simulator for cache-outage overload, DB connection pool saturation, and retry-storm metastability. Every accuracy claim is backed by SHA-256 pre-locked, publicly witnessed blind tests—passes and misses are published identically.

## 60-second quickstart

Before publication use the Linux or Windows executable in `dist/syssim-v1.6.1` or build with `cargo build --locked --release -p syssim-cli`. Add its directory to PATH. Once published, choose one installer from the release. Review downloaded scripts before execution.

```bash
base=https://github.com/salione898909/syssim/releases/download/v1.6.1
curl -fsSL "$base/install.sh" | SYSSIM_VERSION=v1.6.1 bash
export PATH="$HOME/.local/bin:$PATH"
# Homebrew alternative with the release-generated formula
curl -fsSLO "$base/syssim.rb"
brew install --formula ./syssim.rb
```

```powershell
$env:SYSSIM_VERSION = 'v1.6.1'
irm https://github.com/salione898909/syssim/releases/download/v1.6.1/install.ps1 | iex
```

```sh
syssim init --preset go-redis-pg
cd syssim
syssim doctor
syssim diff stack.infra candidate.infra --prof traffic.prof --op outage.op --html review.html
syssim check candidate.infra --prof traffic.prof --op outage.op --max-error-bps 100 --max-ok-p99-ms 50 --require-recovery --max-doomed-db-pct 10 --json
syssim tui stack.infra --profile traffic.prof outage.op
```

## Validation

| Public witness | Official result | Outage error, predicted vs median | Delta | Success p99, predicted vs median | Delta |
|---|---|---|---:|---|---:|
| [#1 FIFO, v1.4.1](https://github.com/salione898909/syssim/issues/1) | **FAIL** | 74.44% vs 62.185% | +12.255 pp | 49.695 vs 49.999 ms | -0.304 ms |
| [#2 Random, v1.5.1](https://github.com/salione898909/syssim/issues/2) | **FAIL** | 54.51% vs 58.915% | -4.405 pp | 48.191 vs 32.679 ms | +15.512 ms |
| [#3 Kutt attempt 1](https://github.com/salione898909/syssim/issues/3) | **CRASHED** before outage traffic, Git index.lock | — | — | — | — |
| [#4 Go C, v1.6.0](https://github.com/salione898909/syssim/issues/4) | **FAIL** | 53.61% vs 14.86% | +38.750 pp | 47.263 vs 17.959 ms | +29.304 ms |

See the [evidence and retrospective analyses](docs/ACCURACY_REPORT.md) and [witness procedure](docs/WITNESS_16.md). The historical trials changed several inputs. Their difference cannot establish a causal effect of queue discipline.

In #2 the error gate passed and the success tail failed. In #4 all three pool connections shared one SQL execution lane. Version 1.6.1 lets concurrent backends use storage-host cores. A retrospective replay predicts zero outage errors, missing the observed 14.86%. The original failure stands. Fresh Kutt and Go D trials are pending.

**Bring an independent incident.** Read [protocol v1.1](docs/EXTERNAL_SCORING_PROTOCOL.md) and the [external ledger](docs/EXTERNAL_TRIALS_LEDGER.md). Share only consented, sanitized inputs. The scorer requires a qualifying latency comparison for PASS.

## Model your service

Choose `node-pg-redis`, `py-sqlalchemy-redis`, `java-hikari-redis`, `go-redis-pg` or `minimal`. Alternatively run `syssim init --from-compose docker-compose.yml`. This generates a three-tier approximation. Match every marked assumption to your service. Set healthy service time and workload in the profile and scenario. Confirm deadlines, queue policy, SQL throughput and retry budget before trusting a comparison. The example changes both pool size and SQL throughput.

The standalone diff uses one scenario, its SLA assertions and a sampled capacity search from 1 through four times base load (bounded at 1M RPS). A leading >= indicates a ceiling. Recovery is a screening rule over the last two complete active seconds after the last fault, requiring at most 1% errors and 50 ms p99 in each. Too little evidence fails a recovery requirement. Use the dedicated `--metastable` experiment for controlled spike and recovery analysis. Success p99 uses nearest rank. Missing successes fail an explicit tail limit.

For CI, copy [the workflow](.github/workflows/syssim-pr-gate.example.yml). Check exits 0 for passing requested thresholds, 1 for a violation, 2 for invalid input. Use `--github-comment` to emit Markdown. The workflow writes the step summary. The offline HTML file includes model changes and CLI paths, so inspect it before sharing.

| Models | Outside current scope |
|---|---|
| Small and medium DB pools, FIFO, Random and LIFO waiters | Complex tenant-specific SQL locks |
| Acquire and request deadlines, wasted slot time, optional discard cost | Garbage collection and hypervisor scheduling |
| Retry budgets, overload and recovery | Cold-cache warmup curves and driver-specific reconnect loops |

The source archive includes offline Studio, the VS Code extension, earlier evidence and verification scripts. Run `python3 verify_v161.py` with the prerequisites in the [CI workflow](.github/workflows/ci.yml).

See the [CLI and modeling reference](docs/CLI_REFERENCE.md) for additional examples, terminal controls, the language server and simulation assumptions.
