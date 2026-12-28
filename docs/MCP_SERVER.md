# SysSim over stdio

Build the release CLI and replace both absolute paths below. Point the server at a dedicated directory of simulation inputs. It reads local text and returns results in memory. It never invokes a shell, fetches manifests, starts deployments or writes output files.

## Claude Code

```sh
BIN=/absolute/path/to/syssim
MODELS=/absolute/path/to/models
claude mcp add --transport stdio syssim -- "$BIN" mcp --workspace "$MODELS" --budget 20
```

## Cursor

Merge into `.cursor/mcp.json`.

```json
{"mcpServers":{
  "syssim":{"command":"/absolute/path/to/syssim","args":["mcp","--workspace","/absolute/path/to/models","--budget","20"]}
}}
```

## Gemini CLI

Merge into `~/.gemini/settings.json`.

```json
{"mcpServers":{
  "syssim":{"command":"/absolute/path/to/syssim","args":["mcp","--workspace","/absolute/path/to/models","--budget","20"]}
}}
```

## Calling the tools

Use newline-delimited JSON-RPC 2.0. Send initialize, notifications/initialized and tools/list. The server supports tools/call and ping, returns text plus structuredContent for results, and exits on EOF. Example after initialization with the repository as workspace

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"syssim_run","arguments":{"infra":"examples/finops/cluster.infra","profile":"examples/finops/app.prof","op":"examples/finops/load.op"}}}
```

| Tool | Inputs |
|---|---|
| syssim_replay | trace, base and optional candidate and profile. Reads JSONL, CSV or OTLP JSON. The result carries TRACE_REPLAY_ESTIMATE |
| syssim_run | infra, optional profile, op |
| syssim_diff | base, candidate, optional profile, op and optional policy |
| syssim_check | infra and optional base, profile, op, policy. Supply op for scenario rules |
| syssim_hunt | run arguments, budget, compound boolean for pair search |
| syssim_optimize | run arguments, budget and optional search_replicas, search_pool_max and search_max_inflight strings |
| syssim_import | path and format (compose or k8s). Returns starter file contents |

Provide self-contained files. Canonical regular-file paths must stay inside the workspace, including symlinks. Requests and inputs are limited to 1 MiB each. The operator sets an evaluation cap from 1 through 100. The work estimate also limits model and scenario size. A hunt can perform baseline and single-fault probes in addition to the search budget. These are application-level limits. For untrusted inputs use an isolated read-only mount with OS memory and CPU limits. Exclude secrets and concurrent writers. The gate exercises protocol messages directly. Client integrations remain untested.

[Protocol](https://modelcontextprotocol.io/specification/2025-06-18/server/tools) · [Claude Code](https://code.claude.com/docs/en/mcp) · [Cursor](https://cursor.com/docs/context/mcp) · [Gemini CLI](https://geminicli.com/docs/tools/mcp-server/)

Replay over MCP limits the input span to one hour and caps estimated work at two million units. The nine tools are exercised using local JSON-RPC.

## Additional tools in 2.1

The nine-tool server also supports `syssim_plan_gate` with plan_path, optional scenario_path and the CLI threshold names in snake_case, and `syssim_slo` with path or inline infra, target_availability and target_p99_ms. Use a complete blueprint. Both return results in memory under the existing workspace and simulation limits.

## v2.2 additions

The server exposes 11 tools. Pass relative model paths as baseline and remediated to syssim_dora_pack. Pass trace, base and a candidates object mapping fix names to relative paths to syssim_counterfactual. Both return structured results in memory and enforce the configured root and simulation budgets. Use the CLI for disk output.
