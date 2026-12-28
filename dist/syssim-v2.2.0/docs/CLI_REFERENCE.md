# CLI and modeling reference

Commands below are preserved from the earlier handbook. For v1.6 thresholds, installers and the new workflow see the [quickstart](../README.md).

## Does a retry change prevent recovery?

The included PR example changes `max_retries` from 0 to 4. The fix keeps four attempts after the original request and adds `retry_budget: 10%`. The rolling one-second limit permits one retry per ten primary requests. The default 100% disables the limit. A suppressed attempt ends the retry loop and increments `retries_suppressed_by_budget`.

Open PowerShell at the extracted source root and run the paired checks.

    $sim = (Resolve-Path .\dist\syssim-v1.6.0\syssim.exe).Path
    cd benchmarks\blind_test_stack
    & $sim diff base.infra candidate.infra --profile app.prof load.op --metastable --md unsafe.md --json unsafe.json
    & $sim diff base.infra fixed.infra --profile app.prof load.op --metastable --md fixed.md --json fixed.json
    & $sim hunt fixed.infra --profile app.prof load.op --metastable

On Linux use the binary in dist/syssim-v1.6.0. Set `check_metastable: 'true'` in the composite action to run the extra check alongside ordinary policy and diff checks. The CLI flag selects the recovery experiment. In Tab 2 click Metastable or press m. Tab 5 exposes the service budget in Quick-Tune.

The default schedule drives 450 RPS for 5 seconds, 1,125 RPS for 5 seconds and 450 RPS for 20 seconds. Change it with `--spike-multiplier`, `--trigger-duration` and `--recovery-window`. The final ten seconds must satisfy both upper-bound service objectives, p99 at most three times baseline, and fewer retries than primaries. Exit 1 blocks a failed candidate. Exit 2 indicates invalid input, a failed baseline or an execution error. The headline “never recovers” is scoped to the observation window.

Read the [unsafe PR](verification/metastable_pr.md), [unsafe HTTP replay](verification/live_metastable.md), [fixed PR](verification/metastable_pr_fixed.md) and [fixed HTTP replay](verification/live_metastable_fixed.md). JSON alongside each report contains per-second cohorts grouped by scheduled start. The isolated FIFO model uses the first workload and first service, host CPU lanes, bounded admission, profile CPU time and client deadline. It keeps admitted work running after the deadline. It omits downstream fan-out, service dispersion and scaling. Use a single constant workload for this experiment. HTTP replay preconnects 128 TCP sockets before the clock starts, sends no warmup requests, uses 128 client threads, includes scheduling delay in latency, treats late responses as failed and waits at least one deadline for rejections. It measures a finite-window verdict. OS scheduling and worker contention can affect delivery and percentile estimates.

From the source root on Linux start the independent Rust fixture in one terminal.

    SYSSIM_STORM=1 cargo run --release --locked -p syssim-live --bin ref_server

From benchmarks/blind_test_stack in another terminal, set URL to the printed address and run both commands with SysSim on PATH. Start a fresh fixture for each independent trial and update URL.

    syssim live candidate.infra --profile app.prof load.op --target-url "$URL/api/order" --reproduce-metastable --json unsafe-live.json --md unsafe-live.md
    syssim live fixed.infra --profile app.prof load.op --target-url "$URL/api/order" --reproduce-metastable --json fixed-live.json --md fixed-live.md

## Explore a full stack

Open PowerShell in the extracted syssim directory and try this first.

    $sim = (Resolve-Path .\dist\syssim-v1.6.0\syssim.exe).Path
    & $sim init checkout --template fullstack-go-kafka
    cd checkout
    & $sim tui cluster.infra --profile api.prof load.op --tab map

Tab 7 shows the five logical tiers. Press v to switch to machines or protocols. Select nodes with arrows or clicks. The inspector displays the configured synchronous path and cumulative model latency. These figures exclude contention, retries and dynamic cache outcomes. Host CPU estimates reflect scheduled service demand. Lag is the peak number of outstanding broker acknowledgements in the second. Use assert events.max_lag < 5000 for a scenario limit. Try polyglot-microservices or edge-ai-realtime for more templates. The offline Studio includes these presets under Topology with Route, Five layers and Machines views.

## Catalog and engine settings

    syssim catalog list --category service
    syssim catalog search vector
    syssim catalog inspect go_fiber
    syssim run cluster.infra --profile api.prof load.op --catalog custom.json

Copy an entry from crates/syssim-catalog/engines.json into a JSON array, give it a unique id and change the defaults. Pass the file on every invocation that references the new engine. The embedded profiles use family-level engineering estimates. Calibrate your model before capacity decisions. Custom engine declarations inherit the physics of the chosen node kind. The compiler retains engine metadata and translates frontend, realtime and AI nodes into service scheduling, databases into pooled storage, caches into cache operations, and brokers into partitioned queues. SSR, bundle cache misses and visit counts affect CPU estimates. AI output tokens are estimated at four bytes per token. Mesh overhead approximates a single sidecar hop.

These abstractions do not emulate individual storage engines, GPU kernels, complete consumer groups or every routing policy. Local image names beginning with local/ require an application build. Review image, networking, storage, provider settings and credentials before deployment. Terraform formatting and references are tested offline. No cloud plan or apply is performed.

## Live local HTTP comparison

Use an isolated development service. The client connects directly to loopback HTTP/1.1 on an explicit port. It runs one scenario with a single constant, ramp or spike workload. A supplied --rps switches both models to constant load. The client allows up to 32 workers, 1000 requests per second and 60 seconds. It reuses connections with Content-Length responses. It also consumes chunked responses. Other framing closes the connection. The command reports response latency, including connection setup where needed. It does not follow redirects or connect to TLS endpoints.

From the generated checkout directory, run the following against an already running development endpoint. Use --compose docker-compose.yml to start and remove a temporary local Compose project. Initial setup needs Docker and network access for images and language packages. The demonstration uses a Vite proxy, Fiber, stock Redis, one local PostgreSQL instance and a single Kafka broker with a Go consumer. Production replicas and cloud edge services only appear in the model. The example keeps the database inside its isolated demo network. Do not expose it to other networks.

    & $sim live cluster.infra --profile api.prof load.op --target-url http://127.0.0.1:5173/api/order --duration 5s --rps 20 --concurrency 4 --auto-calibrate-out calibrated.prof --json live.json --md live.md
    & $sim run cluster.infra --profile calibrated.prof load.op

Optional GET calibration issues 72 additional requests at three concurrency levels and fits a Universal Scalability Law curve. The fit is attached to the first backend service and preserves endpoint settings. Use a repeatable, read-only endpoint. Validate the resulting profile against independent traffic before extrapolating. POST supports --body-file and repeated --header options. The bundled verification/live_report.md measures a local test fixture with injected errors. It is independent of the Docker example.
## Cloud scenarios and terminal editor

Run these from the release directory. On Windows, replace syssim with .\syssim.exe.

    syssim init shop --template ecommerce
    syssim tui shop/cluster.infra --profile shop/api.prof shop/load.op
    syssim test examples/real_world --json scenarios.json
    syssim import --from-tfstate examples/real_world/sample.tfstate --out imported.infra
    syssim run imported.infra

Press 5 to open the editor. Click a line or press i to type. Use brackets to switch buffers, Ctrl+Space for snippets, Ctrl+F for formatting, Ctrl+Z/Y for history, Ctrl+S to save the active file and Esc to return to navigation. Edits recompile on idle. Save is blocked for expanded imports, changed files and in-memory presets. Start with init for writable examples. Snippets assume matching hosts, links and node names. Use t outside insert mode for themes, --no-fx to freeze packets, and Space or drag to inspect the replay ticker. Additional templates include ai-pipeline and fintech.

Terraform state supplies inventory. The importer infers a demonstration chain, which needs review against your application routes. With no operation file, run previews the first route at 100 rps for one second. The test command pairs each operation with sibling files by stem, then cluster.infra and api.prof. Supply --policy to enforce limits.

CDN hits stop the route. Shielding adds a second lookup with the same hit probability. Object storage uses the write latency when db_writes is positive. External calls use a 2% tail sample and a fixed second rate window. Throttles contribute to shed and errors. Prices are estimates. Canary replaces the preceding primary hop while retaining the common continuation. Shadow visits a separate destination asynchronously. Terraform includes example origin names, and local manifests use stand-ins for managed dependencies. Review all infrastructure before deployment.

## Create your first project

You can use the included executable directly. From the extracted syssim directory in Windows PowerShell, run

```powershell
$sim = (Resolve-Path .\dist\syssim-v1.6.0\syssim.exe).Path
& $sim init team-demo --template modular
Set-Location team-demo
& $sim check cluster.infra --profile api.prof load.op --policy policy.json
& $sim tui cluster.infra --profile api.prof load.op --watch
```

On Linux, use the following commands from the same directory.

```sh
sim="$PWD/dist/syssim-v1.6.0/syssim"
"$sim" init team-demo --template modular
cd team-demo
"$sim" check cluster.infra --profile api.prof load.op --policy policy.json
"$sim" tui cluster.infra --profile api.prof load.op --watch
```

Available templates are api, flash-sale, multi-region and modular. Flash-sale starts with the policy-compliant settings. The original Flash sale preset remains available for exploring a policy failure. Each template includes an example workflow for a trusted self-hosted GitHub runner labeled syssim with the CLI on PATH. The scaffolder checks destination files before writing. Use --force only if you intend to replace the generated files.

## Daily terminal controls

| Control | Action |
|---|---|
| Ctrl+P or : | Type a few letters to filter actions. Press Enter or click a result. |
| o | Open a file. Use arrows, Enter and Backspace to browse. Select cluster.infra first, then a custom profile or operation if needed. |
| W | Toggle watching. Each entry file and imported dependency is polled every 500 ms. Reload times use UTC. |
| x on Overview | Choose a fault, target, start and duration. Use arrows to change fields and Enter to run. Click the left arrow to decrement or the rest of the row to increment. |
| S | Write syssim_report.md and syssim_report.json in the current directory, replacing earlier reports. The first save may wait for a blast scan. |
| Mouse wheel | Scroll the pane beneath the pointer. Drag the replay line to scrub or double-click a blast cell within 400 ms to replay it. |

Try changing the replica count in services.infra while the modular demo is running. Setting replicas below min_replicas should show E011. Save a valid value to recover. Reloading disk files replaces temporary edits. Quick Chaos affects the first scenario in memory. Choose kill for a node, kill_region for a declared region or delay and loss for a link. Delay adds 50 ms and loss applies 10%. Clear Custom Faults restores the pre-injection scenario. Reports combine whole-run KPIs with the faults active at the selected second and up to five high-impact blast results.

## Team files and formatting

Use `import "hosts.infra"` before a cluster or among its declarations. Infrastructure and profile modules may contain declarations or a matching wrapper. The root wrapper supplies the project name. Operations import complete scenarios. Keep the same file extension and use forward slashes. Imports expand in source order, so declare hosts before nodes and links before routes. Repeated imports can produce duplicate declarations.

Each input file's directory anchors its own tree. E013 includes the cycle chain. E014 identifies missing files, absolute or escaping paths, invalid types and imports deeper than 16 levels. The resolver also checks canonical paths, caps the expanded source at 16 MiB and limits the number of files. The Rust API exposes FileResolver, resolve and compile_documents. The original string compiler and browser Studio still use self-contained texts. Paste a flattened source there.

Run `syssim fmt --check .` to print unified differences without writing. It exits 1 for differences, 0 for clean files and 2 for errors. `syssim fmt .` writes two-space indentation and normalized spacing while retaining comments. Formatting is a lexical operation. Run `syssim check` to validate semantics.

## VS Code and offline language server

The prebuilt client in editors/vscode invokes `syssim lsp` over standard input and output. Put syssim on PATH or set the user setting syssim.executable to an absolute executable path. With the code command available, open a trusted project using

```sh
code --extensionDevelopmentPath="/absolute/path/to/syssim/editors/vscode" "/absolute/path/to/team-demo"
```

Open cluster.infra first. The server recognizes api.prof and load.op alongside it. Open companion files with other names to supply their unsaved contents. It uses full-document synchronization, UTF-16 positions and static cost estimates excluding traffic. Use F12 for declarations, hover for details, Ctrl+Space for completions and Format Document for the shared formatter. The client is bundled for offline use. Developers rebuilding the client can run npm ci and npm run build in editors/vscode. See the client README for details.

## Global Shop and capacity

```sh
sim=./dist/syssim-v1.6.0/syssim
d=examples/multi_region
"$sim" run "$d/global_shop.infra" --profile "$d/global_shop.prof" "$d/region_failover.op" --json shop.json
"$sim" capacity "$d/global_shop.infra" --profile "$d/global_shop.prof" "$d/capacity.op" --min-rps 1000 --max-rps 4000 --steps 8 --json capacity.json --md capacity.md
"$sim" build examples/policy/production.infra --target compose --out exported
"$sim" drift examples/policy/production.infra --against-compose exported/docker-compose.yml --json drift.json --md drift.md
```

Hosts inherit the cluster region. A zone is descriptive metadata. To simulate a host failure replace `kill_region "us-east-1"` with `kill_host host_east`. Put a failover call immediately after the primary call from the same source. The simulator selects the alternate link when the primary is down or the gateway breaker opens. Existing requests can fail during the transition. This model does not copy application data between regions.

Global Shop sends 1,000 RPS initially and 2,000 RPS during the outage from seconds 20 to 40. It redirects 40,000 requests to Europe. Four requests fail at the boundary, which rounds down to zero whole basis points across 80,000 requests. Check the exact errors field. The first two seconds above target trigger a scale-up, followed by one second of startup. The third replica starts at second 23. After traffic returns to the primary, requests in transit finish and four low-load seconds bring the standby back to two replicas at second 45.

HPA uses peak worker occupancy each second. Above target it requests proportional capacity. Below 60% of target it removes one replica after the configured delay. The initial count must fall within the scaling bounds. E012 reports invalid bounds, floors and targets. The time series gives service replica counts by node ID, with zeros for other types. Counts reflect scripted outages at the start of each second. Prices use time-weighted provisioned replicas. Kubernetes and AWS use CPU utilization as a proxy. Cloud Run receives the minimum and maximum. These generated resources require deployment-specific networking and routing.

Capacity uses the first scenario and scales every workload relative to the first base rate, preserving windows and peaks. Supply SLA assertions such as `assert pool_timeouts == 0`. The sweep refines the highest passing sample to an adjacent failure within the requested range. Exactness assumes a monotonic transition. Autoscaling and stochastic workloads can create additional passing intervals. If all samples pass the result is capped at the upper bound. If none pass the maximum is null. The bottleneck uses the gateway for shed traffic and otherwise the largest accumulated modeled delay. Peak replicas is the largest service count, while the dashboard shows a total. The two-second capacity example isolates gateway saturation at 2,400 RPS. The regional scenario also asserts that scaling occurred, so low traffic can fail by design.

Drift reads exported snapshots. Add `--against-k8s kubernetes.yaml` or `--envoy envoy.yaml` as needed. Use the matching Envoy bootstrap for each deployment. The command compares normalized names and kinds, service replica and memory settings, Redis maximum memory, PostgreSQL counts and pool size, and gateway breaker settings. It returns 0 for a match, 1 for differences and 2 for errors. Heuristic image recognition, missing configuration and generated database names can affect matching. It does not contact clusters.

## Start the terminal UI
 
The terminal starts with ASCII and HA enabled. Click tabs, controls or presets, drag the replay bar, or double-click a heatmap cell to replay. Use the mouse wheel to scroll. The terminal renders printable ASCII on every platform. Resize if the dashboard is crowded. A 120x36 terminal fits all telemetry meters and the example assertions.

Extract the archive and open a terminal in the syssim directory. Install Rust with Cargo if needed. The release was tested with Rust 1.88.0 on x86-64 Linux. Fetch dependencies once while connected. With the Cargo cache populated you can build offline.

```sh
cargo fetch --locked
cargo build --release --locked --offline -p syssim-cli
./target/release/syssim tui
```

On Windows, use PowerShell in the extracted folder. With the Rust MSVC toolchain and C++ build tools installed, run the same Cargo commands followed by `.\target\release\syssim.exe tui`. For WSL use the Linux commands. Native Windows has not been tested.

The preset picker opens over Flash sale. Press Enter for the million-request example or 4 for the shorter fault lab. The production policy permits up to three retries. The original Flash sale uses four, so an SLA pass and a P004 policy failure can appear together. Choose preset 3 for the compliant case. Presets are embedded in the binary.

### A first drill

1. Press **p**, then **4**, then **2**. The grid shows single faults and their measured p99 and error rates. Press **c** and wait for the combined delay and loss result. Press **Enter** to replay it.
2. Press **5**, then **R** to restore the original buffers. Press **l** to select Orders and **-** to reduce replicas. Press **4** to compare the new cost and latency against the loaded infrastructure.
3. Press **3**, then **r**. Inspect the N-1 verification flag and the proposed changes. Press **a** to try a candidate in memory. Applying a candidate never writes to the original file.

| View | Keyboard controls |
|---|---|
| All | 1–6 switch tabs, ? opens help, p selects a preset, Esc dismisses a dialog, q or Ctrl+C quits. In the path field q types a character. |
| 1 Overview | Space toggles playback. h/l or arrows step one second, Shift+Left/Right step five, 0 resets. j/k scroll long lists. r reruns. |
| 2 Blast | Arrows or hjkl select a cell. Enter replays it. c tests up to 80 overlapping pairs, s switches between the synergy and the grid, r recomputes singles. b toggles the capacity table. |
| 3 Optimize | h toggles HA with a minimum of two replicas. m cycles the floor through 1, 2 and 3. r runs eight trials. j/k choose a recommendation. a applies and w saves after confirmation. |
| 4 Policy/Diff | j/k or Page Up/Down scroll the rules and deltas. The original infrastructure and working copy use the same active profile, operation and seed. |
| 5 Source/Tune | [ and ] switch files. j/k or Page Up/Down scroll. h/l select a node. Tab or Shift+Tab chooses a field. +/- adjust it and Enter increments or toggles. u undoes a change. R restores all three original buffers. |
| 6 Export/Ingest | [ and ] select Compose, Kubernetes, Envoy or Terraform. j/k or Page Up/Down scroll. e requests export. i opens telemetry input. |

**File handling.** Edits are held in memory. Switching presets discards them. Save an optimizer recommendation with w to `<infra>.optimized.infra` or export manifests under `./syssim-export/{docker,k8s,envoy,terraform}/`. Press y to approve writing the displayed files or n to cancel. Files are replaced individually. Quick-tune rejects invalid edits and displays the compiler diagnostic against the unchanged source. The simulator uses microseconds and bytes. Timeout increments are 1 ms, memory increments are 64 MiB, and the gateway rate changes by 100 rps.

**Telemetry.** Press i then Enter for the embedded OTLP and Prometheus sample, or type one JSON file path. To supply both, type `traces.json|metrics.json`. Press Enter to review the results, then Enter again to replace the active profile and operation. The sample needs a topology with an /order route.

**Reading the display.** The overview shows whole-run percentiles and a selected one-second bucket. Plots show the maximum per screen column, independently scaled. # marks fault windows. A star marks the modeled bottleneck. CHAOS indicates an overlapping fault, DEGRADED means at least 90% modeled load, and OOM marks a victim during that second. The overview, policy comparison and fault search use the first scenario. Optimization evaluates every scenario. The CLI run command reports all scenarios. The worker serializes compute jobs and ignores stale replies. A long search can delay a later computation while keyboard navigation remains available.

### Custom inputs and headless use

```sh
sim=./target/release/syssim
"$sim" tui examples/policy/production.infra --profile examples/flash_sale/order_api.prof examples/flash_sale/black_friday.op --policy examples/policy/production_policy.json --seed 42 --tick-ms 200 --tab policy
"$sim" tui --snapshot 120x36 --tab overview --ascii --no-color
NO_COLOR=1 "$sim" tui --snapshot 120x36 --tab blast > blast.txt
```

Choose `overview`, `blast`, `optimize`, `policy`, `source` or `export`. Supplying only an infrastructure file generates a 10-second preview on its first route at 100 rps. The default policy is embedded. The tick interval controls playback in milliseconds. `NO_COLOR` and `--no-color` disable color, and `--ascii` substitutes printable ASCII. Interactive terminals require a TTY for both input and output. Allocate one with `ssh -t` if needed. Below 60×18 a resize warning replaces the interface. Snapshots require no TTY, emit plain text with trailing spaces and support up to 65,535 cells. Blast and optimizer snapshots compute the requested results before printing.

[Overview](verification/tui_overview.txt) · [Blast](verification/tui_blast.txt) · [Optimize](verification/tui_optimize.txt) · [Policy](verification/tui_policy.txt) · [Source](verification/tui_source.txt) · [Export](verification/tui_export.txt) · [Release log](verification/v12.log)

## Browser Studio


Open [Studio](studio/index.html) directly in a current desktop browser. On Windows, extract the ZIP before opening the file. The prebuilt HTML embeds the WebAssembly engine, assets and examples. No server, account, external API or Rust installation is required to run Studio.

![Studio showing a cache outage at second 22](verification/studio.png)

## First simulation

1. Flash sale runs on startup. Replay starts two seconds into the injected cache outage. Move the slider from 19 to 22 to 25 seconds to inspect failure and recovery. Each KPI except monthly cost describes the selected second. The SLA badge describes the full scenario. Select it for individual assertions and JSON download.
2. Edit the topology, profile or operations in the left pane. Click an error message to jump to its source line. Run again with Ctrl+Enter or the Run button. The queue call is detached. The database receives writes and cache misses.
3. Open Cost & optimize, choose a trial count and inspect the proposed diffs. Apply replaces the in-memory infrastructure and reruns the scenario. Reset restores the selected example. Edited sources are local to this page and disappear on refresh.
4. Hunt faults tests single-fault counterexamples. Import reads Compose or multi-document Kubernetes YAML. Review inferred dependencies before applying. Compare accepts a candidate .infra and exports a Markdown PR report.
5. Export IaC offers Compose, Kubernetes, Envoy and Terraform. Save both Compose and Envoy in the same directory. Use a published application image and configure credentials, storage and networking before deployment.

Studio runs the same Rust compiler, simulator, pricing, search, comparison, import and emission code in a Web Worker. Native search uses Rayon. Browser trials execute sequentially inside the worker. A large search may take a while. Studio simulates or hunts the first scenario, while comparison and optimization evaluate every scenario. The CLI runs every scenario. The charts use independent vertical ranges per trace. Node utilization shows peak modeled use of the relevant worker, client, pool, queue or gateway rate limit. Memory charts sum host readings. Fault labels indicate overlap with the selected second.

## Native commands

From the workspace root in Bash or WSL with Rust 1.88 and Cargo installed, run the following.

```sh
cargo build --locked --release -p syssim-cli
sim=target/release/syssim
ex=examples/flash_sale
i="$ex/flash_sale.infra"
p="$ex/order_api.prof"
o="$ex/black_friday.op"
"$sim" check "$i" --profile "$p" "$o"
"$sim" run "$i" --profile "$p" "$o" --seed 42 --max-inflight 1048576 --json report.json --timeseries ts.json
"$sim" hunt "$i" --profile "$p" "$o" --budget 18 --out-counterexample fail.op
"$sim" optimize "$i" --profile "$p" "$o" --trials 16 --write-best optimized.infra
"$sim" diff "$i" optimized.infra --profile "$p" "$o" --md pr_report.md --json diff.json
"$sim" build "$i" --target docker --out deploy
"$sim" build "$i" --target k8s --out deploy
"$sim" import --from-compose deploy/docker-compose.yml --out imported.infra
"$sim" import --from-k8s deploy/kubernetes.yaml --out imported-k8s.infra
"$sim" fuzz "$i" --profile "$p" "$o" --trials 16
"$sim" calibrate --input examples/synthetic.csv --node orders --out fitted.prof
```

Use `"$sim" run "$i" --profile "$p" fail.op` to replay the expected SLA failure. Run exits 0 on pass, 1 on failed assertions and 2 for input or execution errors. Diff returns 1 for a failing candidate or for an increase in p99, error rate, OOM count or monthly cost. Other latency percentiles and peak host RAM are informational unless gated by SLA. A zero comparison denominator is shown as n/a.

## Language and migration

Recompile text sources when upgrading. The v0.3 serialized IR includes pricing metadata alongside StepIr plans and workload windows. Recompile older binary IR from source. The parser accepts linear route shorthand as well as ordered call blocks. Define hosts, nodes and directed links before routes. Each call uses the first matching directed link. A caller must already be reachable. Explicit plans cannot contain cycles.

```text
route /order {
  edge -> orders
  orders -> cache
  async orders -> events_queue
  on_miss orders -> db
}
```

The first step visits the entry node. Subsequent calls follow declaration order. An on_miss call uses the last cache result for that caller. On a hit it skips reads and sends any writes. A dead cache forces a miss. Async calls target queues and consume link capacity and queue depth. The originating request does not wait for acknowledgement. A retry can publish another message. The engine supports up to eight service stages per route.

* Comments support #, // and non-nesting /* ... */ blocks. Use quoted image names. Syntax errors use E000. E001–E010 report semantic failures with source locations.
* Durations use us, ms, s, m or h. Sizes use binary B, KB, MB, GB or TB. Bandwidth uses decimal Kbps, Mbps or Gbps. Percentages normalize to integer basis points. Rates range from 1 to 1,000,000 rps per source.
* Without a profile, each service uses 500 µs CPU time, 64 KiB per in-flight request, zero error leakage, 512 B input and 1 KiB output. Default operations are one cache lookup, one DB read and no writes. USL coefficients default to zero.
* [Window example](../examples/flash_sale/windows.op) combines constant, ramp, spike and Poisson sources. Windows are half-open and default to the scenario duration. A spike centers its hold interval in the window. Omitted hold uses one third of the window. The square brackets around window and hold are optional.
* `chaos at 20s kill orders count 2 for 15s` removes two replicas. Postgres removes read replicas first, then primaries. Reads use the least busy live replica and fall back to primary lanes. Omitting count disables the whole node. Concurrent kills use the largest requested count. Other faults include delay, loss, partition, leak per admission and cpu_throttle. Omitted duration leaves the fault active.
* Assertions support <, <=, ==, !=, >= and > against p50, p95, p99, error_rate, HOST.oom_kills, HOST.max_ram and NODE.max_repl_lag.

## Kernel assumptions

The engine orders 32-byte aligned events by integer microseconds and sequence. PCG64 uses an explicit seed. The request arena starts small and reuses freed IDs. Its default ceiling is 1,048,576 concurrent client requests. Exceeding the configured limit returns an error. Fixed HDR histograms track latency, and one aggregate record per virtual second is retained. Time-series memory scales with host count and run length. A safety guard limits the horizon to ten million seconds.

Host memory includes active service replicas, in-flight allocations, leaks, modeled cache keys, and 8 MiB per active Postgres instance plus 64 KiB per checked-out connection. E004 reserves service base memory and Redis capacity at compile time. Runtime OOM scoring uses RSS per mille plus service adjustment. A kill invalidates leases and permits lazy restart after one second. Swap uses 4 KiB pages, swappiness and quadratic fault amplification across a modeled 128 MiB working set. The model approximates pressure and does not predict a specific Linux kernel without calibration.

Each database instance has an independent timeline. FIFO waiters retain request IDs and expire at their deadline. A sequence check prevents old timeout events from cancelling recycled IDs. The model approximates Redis eviction with key pressure and routes at request granularity. USL fitting uses Nelder–Mead with a least-squares throughput baseline. Provide CSV or a JSON array with concurrency and rps at three or more distinct levels. Optional fields are p50_us, p99_us, ram_mb and err_rate. Merge fitted usl declarations into a profile to retain endpoint costs.

## Deployable configuration

The emitter reads infrastructure only. [Compose](verification/docker-compose.yml) mounts [Envoy](verification/envoy.yaml) from the same directory. [Kubernetes](verification/kubernetes.yaml) mounts that bootstrap from a ConfigMap. Gateways listen on 8080 and application services on 80. Set max_requests for Envoy's concurrency limit. When omitted, the emitter uses the max_rps value. Concurrency and rate limits have different semantics. Envoy outlier detection uses whole percentages, so a fractional threshold returns an emission error. The simulator's rolling breaker and Envoy's per-host ejection model differ.

Set image to a published application image implementing your routes. The default ghcr.io/syssim-app/<name>:latest is a naming convention. The example image has not been pulled or verified. UPSTREAM_TIMEOUT_MS rounds up to a whole millisecond. Configure application dependencies, persistent volumes, secrets and network controls before production deployment.

Postgres uses distinct primary and replica workloads. The primary initializes replication access on a fresh data directory. Replicas wait for the primary and run pg_basebackup with standby configuration. Use one primary for this streaming replication design. Multiple independent primaries do not provide coordinated multi-writer replication or failover. Set POSTGRES_PASSWORD for Compose. Its fallback is for local tests only. Kubernetes requires a Secret named postgres with a password key for a single cluster. Multiple clusters prefix this name with the normalized node name.


## Production controls

### Cache outage policy

Set `outage_mode: fail_closed` on a redis or cache node when the caller requires a successful cache call. The default `fail_open` permits on_miss fallback after offline_latency. Fail-closed attempts finish in error after the shorter of offline_latency and the remaining request deadline. With no configured wait they use the remaining deadline or one second for a request without a deadline. Explicit retries are separate attempts. Compose and Kubernetes carry REDIS_OUTAGE_MODE. Terraform carries syssim_outage_mode as a label or tag. These annotations preserve simulation intent and cannot configure a client library by themselves.

### Admission and circuits

~~~text
node api service on app {
  workers_per_replica: 64
  timeout: 50ms
  max_inflight: 32
  circuit_breaker {
    failure_threshold: 50%
    window: 5s
    min_requests: 20
    open_duration: 10s
    half_open_probes: 3
  }
}
~~~

Service and gateway nodes support a node-wide max_inflight limit across replicas. Rejected requests count toward shed and HTTP 503. The older max_in_flight field controls per-replica worker queuing separately. A circuit counts completed attempts in a rolling simulation-time window. It rejects downstream work while open, admits a bounded group of probes, reopens on the first failure and closes after all succeed. Late completions from a previous generation cannot close it. The circuit_open_rejects counter separates these responses from load shedding. New zero counters may be omitted for compatibility.

### Async queue model

Run examples/async_checkout. The async link enqueues work without delaying the HTTP caller. A partition is a serial consumer. The queue depth includes outstanding messages through acknowledgement. The model estimates dedicated consumer writes from the outgoing PostgreSQL link, its injected delay and the serial query rate. It does not contend for the synchronous pool. max_consumer_lag measures time from enqueue to start of processing, expiration or simulation end. A full queue or expired message adds a DLQ entry. Change partitions from 2 to 4 and tighten the DLQ assertion to zero to compare.

~~~text
assert max_queue_depth <= 128
assert max_consumer_lag <= 100ms
assert dlq_count == 0
~~~

### Import and telemetry

~~~bash
syssim import --from-k8s workloads.yaml --scaffold --out model
syssim ingest --infra model/cluster.infra --from-otel traces.json --out-prof observed.prof --out-op observed.op
syssim ingest --infra model/cluster.infra --from-prom scrape.prom --out-prof histogram.prof --out-op histogram.op
syssim diff base.infra head.infra --profile model/app.prof model/outage.op --md report.md --html report.html
~~~

The scaffold infers dependencies, maps MySQL to the SQL model, and rounds fractional CPU limits up. Check inferred routes and pool settings for each service. Use positive millisecond REDIS_TIMEOUT values. A disabled cache is bypassed in the generated route.

INGESTED_TELEMETRY profiles use the median as cpu_cost. Profile comments retain p50, p95, p99, fan-out and cache inference. OTLP exclusive span time subtracts overlapping child intervals and may include non-CPU waits. Redis calls without an observed SQL child suggest hits. Check for incomplete traces. Prometheus classic histograms use cumulative buckets and linear interpolation. The last finite bound caps overflow. Prefer CPU histograms to duration proxies. Include cache_hits_total, cache_misses_total and backend_calls_total for aggregate estimates. Use counters with the same scope. A single snapshot cannot establish arrival rate, so the generated scenario uses 1 RPS until workload data is supplied.

### Calibration

blind-test sends an unrecorded 20 RPS warmup for one second before live low-load cohorts. An empty healthy cohort stops calibration. An outage with attempts and zero successes records 10,000 error basis points and CENSORED success percentiles. See the frozen scoring spec for pass eligibility. docker-audit accepts --low-rps 40,80,120. The public procedure is in WITNESS_16.md.

## Version 1.8

See [worked examples and limits](SCALE_18.md) for run, diff, tui and optimize. Use [syssim mcp](MCP_SERVER.md) for the seven local agent tools.

## Version 2.0

See the [platform guide](PLATFORM_20.md) for replay and report, P010, split inference, write durability and transfer billing.
