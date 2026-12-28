mod adoption;
mod diagnosis;
mod drift;
mod enterprise;
mod launch;
mod mcp;
mod platform;
mod project;
mod suite;
use clap::Parser;
use rayon::prelude::*;
use std::{fs, process::ExitCode};
use syssim_hunt::comparison;
use syssim_hunt::policy;
use syssim_ir::*;
#[derive(clap::Subcommand)]
enum Catalog {
    List {
        #[arg(long)]
        category: Option<String>,
    },
    Search {
        query: String,
    },
    Inspect {
        id: String,
    },
}
#[derive(Parser)]
#[command(
    version,
    about = "Compile infrastructure and simulate workloads with a deterministic microsecond clock"
)]
enum Cli {
    DoraPack(enterprise::Dora),
    Counterfactual(enterprise::Counterfactual),
    PlanGate(adoption::PlanGate),
    Slo(adoption::Slo),
    BenchPack(adoption::Bench),
    /// Replay a timestamped JSONL, CSV or OTLP incident.
    Replay(platform::Replay),
    /// Build a self-contained architecture readiness review.
    Report(platform::Review),
    /// Serve read-only JSON-RPC over standard input and output.
    Mcp {
        #[arg(long, default_value = ".")]
        workspace: std::path::PathBuf,
        #[arg(long, default_value_t = 50)]
        budget: usize,
    },
    /// Run the Docker harness from a SysSim source tree.
    DockerAudit {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    ExplainDrift(diagnosis::Args),
    ExternalTest {
        #[command(subcommand)]
        cmd: syssim_live::external::Command,
    },
    BlindTest(syssim_live::blind::Options),
    Live(syssim_live::Live),
    Catalog {
        #[command(subcommand)]
        cmd: Catalog,
    },
    Test {
        dir: std::path::PathBuf,
        #[arg(long)]
        policy: Option<String>,
        #[arg(long)]
        json: Option<String>,
    },
    /// Create a complete starter project.
    Doctor {
        #[arg(default_value = ".")]
        path: std::path::PathBuf,
    },
    Init {
        dir: Option<std::path::PathBuf>,
        #[arg(long,conflicts_with="from_compose",value_parser=["go-redis-pg","node-pg-redis","py-sqlalchemy-redis","java-hikari-redis","minimal"])]
        preset: Option<String>,
        #[arg(long)]
        from_compose: Option<std::path::PathBuf>,
        #[arg(long, value_enum, default_value = "api")]
        template: project::Template,
        #[arg(long)]
        force: bool,
    },
    /// Format source files recursively or print differences.
    Fmt {
        #[arg(long)]
        check: bool,
        #[arg(required = true)]
        paths: Vec<std::path::PathBuf>,
    },
    /// Start the offline language server on standard input and output.
    Lsp,
    /// Sweep base RPS and refine the highest passing point.
    Capacity {
        infra: String,
        #[arg(long)]
        profile: Option<String>,
        op: String,
        #[arg(long, default_value_t = 1000)]
        min_rps: u32,
        #[arg(long, default_value_t = 100000)]
        max_rps: u32,
        #[arg(long, default_value_t = 8)]
        steps: usize,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        md: Option<String>,
    },
    /// Compare exported manifests with the declared infrastructure.
    Drift {
        infra: String,
        #[arg(long)]
        against_compose: Option<String>,
        #[arg(long)]
        against_k8s: Option<String>,
        #[arg(long)]
        envoy: Option<String>,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        md: Option<String>,
    },
    /// Open the interactive terminal workspace or print a deterministic snapshot.
    Tui(syssim_tui::Options),
    /// Derive workload and profile from offline JSON exports.
    Ingest {
        #[arg(long)]
        infra: String,
        #[arg(long)]
        from_otel: Option<String>,
        #[arg(long)]
        from_prom: Option<String>,
        #[arg(long)]
        out_prof: String,
        #[arg(long)]
        out_op: String,
    },
    /// Import Docker Compose or multi-document Kubernetes YAML.
    Import {
        #[arg(long)]
        envoy: Option<String>,
        #[arg(
            long,
            conflicts_with = "from_k8s",
            required_unless_present_any = ["from_k8s","from_tfstate"]
        )]
        from_compose: Option<String>,
        #[arg(long,conflicts_with_all=["from_k8s","from_compose"])]
        from_tfstate: Option<String>,
        #[arg(long)]
        from_k8s: Option<String>,
        #[arg(long)]
        scaffold: bool,
        #[arg(long)]
        out: String,
    },
    /// Search single-fault thresholds and write a replay.
    Hunt {
        #[command(flatten)]
        recovery: syssim_live::recovery::Options,
        #[arg(long)]
        md: Option<String>,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        matrix: Option<String>,
        #[arg(long)]
        compound: bool,
        infra: String,
        #[arg(long)]
        profile: Option<String>,
        op: String,
        #[arg(long, default_value_t = 18)]
        budget: usize,
        #[arg(long)]
        out_counterexample: Option<String>,
    },
    /// Compute an SLA-constrained Pareto frontier.
    Optimize {
        #[arg(long)]
        budget: Option<usize>,
        #[arg(long)]
        search_replicas: Option<String>,
        #[arg(long)]
        search_pool_max: Option<String>,
        #[arg(long)]
        search_max_inflight: Option<String>,
        #[arg(long)]
        md: Option<String>,
        #[arg(long)]
        html: Option<String>,
        #[arg(long)]
        out_best: Option<String>,
        #[arg(long)]
        min_replicas: Option<u32>,
        #[arg(long)]
        ha_n_minus_1: bool,
        #[arg(long)]
        json: Option<String>,
        infra: String,
        #[arg(long)]
        profile: Option<String>,
        op: String,
        #[arg(long, default_value_t = 16)]
        trials: usize,
        #[arg(long)]
        write_best: Option<String>,
    },
    /// Compare two architectures under identical scenario seeds.
    Diff {
        #[command(flatten)]
        recovery: syssim_live::recovery::Options,
        #[arg(long)]
        policy: Option<String>,
        base: String,
        candidate: String,
        #[arg(long, visible_alias = "prof")]
        profile: Option<String>,
        op: Option<String>,
        #[arg(long = "op", conflicts_with = "op")]
        scenario: Option<String>,
        #[arg(long)]
        html: Option<String>,
        #[arg(long)]
        md: Option<String>,
        #[arg(long)]
        json: Option<String>,
    },
    /// Emit Docker Compose, Kubernetes YAML, or Terraform HCL from infrastructure
    Build {
        infra: String,
        #[arg(long)]
        target: String,
        #[arg(long, default_value = ".")]
        out: std::path::PathBuf,
    },
    /// Fit USL parameters from CSV or JSON throughput samples.
    Calibrate {
        #[arg(long)]
        input: String,
        #[arg(long)]
        node: String,
        #[arg(long)]
        out: String,
    },
    /// Check references, units, bounds and routing.
    Check {
        #[command(flatten)]
        gates: launch::Gates,
        #[arg(long = "op", conflicts_with = "op")]
        scenario: Option<String>,
        #[arg(long)]
        policy: Option<String>,
        infra: String,
        #[arg(long, visible_alias = "prof")]
        profile: Option<String>,
        op: Option<String>,
    },
    /// Run all scenarios and evaluate SLA assertions.
    #[command(visible_alias = "sim")]
    Run {
        infra: String,
        #[arg(long)]
        profile: Option<String>,
        op: Option<String>,
        #[arg(long)]
        seed: Option<u64>,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        timeseries: Option<String>,
        #[arg(long,default_value_t=syssim_core::DEFAULT_MAX_INFLIGHT)]
        max_inflight: usize,
    },
    /// Search fault subsets across seeds in parallel.
    Fuzz {
        infra: String,
        #[arg(long)]
        profile: Option<String>,
        op: String,
        #[arg(long, default_value_t = 16)]
        trials: usize,
    },
}
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;
fn load(i: String, p: Option<String>, o: Option<String>) -> ResultOf<SysSimIr> {
    if i.ends_with(".syssim") && p.is_none() && o.is_none() {
        return Ok(syssim_lang::blueprint(&syssim_ir::read_text(i)?)?);
    }
    let read = |x: &String| syssim_lang::open(std::path::Path::new(x));
    Ok(syssim_lang::compile_documents(
        &read(&i)?,
        p.as_ref().map(read).transpose()?.as_ref(),
        o.as_ref().map(read).transpose()?.as_ref(),
    )?)
}
fn manifest(path: String, k: bool, envoy: Option<String>) -> ResultOf<String> {
    let path = std::path::PathBuf::from(path);
    let data = syssim_ir::read_text(&path)?;
    let dir = path
        .canonicalize()?
        .parent()
        .ok_or("invalid manifest path")?
        .to_owned();
    let config = if let Some(f) = envoy {
        Some(syssim_ir::read_text(f)?)
    } else if k {
        None
    } else {
        let mount = (!k).then(|| syssim_import::envoy::mounted(&data)).flatten();
        mount
            .into_iter()
            .chain(["envoy.yaml".into(), "envoy.yml".into()])
            .filter_map(|x| dir.join(x).canonicalize().ok())
            .find(|p| p.starts_with(&dir) && p.is_file())
            .map(syssim_ir::read_text)
            .transpose()?
    };
    Ok(syssim_import::convert_with_envoy(
        &data,
        k,
        config.as_deref(),
    )?)
}
fn reports(json: Option<String>, md: Option<String>, data: String, table: String) -> ResultOf<()> {
    println!("{table}");
    if let Some(f) = json {
        fs::write(f, data)?
    }
    if let Some(f) = md {
        fs::write(f, table)?
    }
    Ok(())
}
fn execute() -> ResultOf<bool> {
    let mut args = std::env::args_os().collect::<Vec<_>>();
    if let Some(i) = args.iter().position(|s| s == "--catalog") {
        args.remove(i);
        if i >= args.len() {
            return Err("missing catalog file".into());
        }
        syssim_catalog::register(&fs::read_to_string(args.remove(i))?)?;
    }
    match Cli::parse_from(args) {
        Cli::DoraPack(a) => return a.execute(),
        Cli::Counterfactual(a) => return a.execute(),
        Cli::PlanGate(a) => return a.execute(),
        Cli::Slo(a) => return a.execute(),
        Cli::BenchPack(a) => return a.execute(),
        Cli::Replay(a) => return a.execute(),
        Cli::Report(a) => return a.execute(),
        Cli::Mcp { workspace, budget } => return mcp::serve(&workspace, budget),
        Cli::ExplainDrift(a) => return diagnosis::explain(a),
        Cli::ExternalTest { cmd } => {
            return Ok(syssim_live::external::run(cmd).unwrap_or_else(|e| {
                eprintln!(
                    "INVALID {e} (n = 1 external incident; not a multi-trial statistical bound)"
                );
                false
            }))
        }
        Cli::DockerAudit { args } => {
            let exe = std::env::current_exe()?;
            let script = exe
                .ancestors()
                .skip(1)
                .map(|p| p.join("benchmarks/blind_test_stack/run_docker_blind_test.py"))
                .find(|p| p.is_file())
                .ok_or("Run docker-audit with the binary inside the SysSim source tree")?;
            let status =
                std::process::Command::new(if cfg!(windows) { "python" } else { "python3" })
                    .arg(script)
                    .args(args)
                    .env("SYSSIM_BIN", exe)
                    .status()?;
            std::process::exit(status.code().unwrap_or(2))
        }
        Cli::BlindTest(args) => {
            let ir = load(
                args.infra.clone(),
                Some(args.profile.clone()),
                Some(args.op.clone()),
            )?;
            return syssim_live::blind::run(ir, args);
        }
        Cli::Live(args) => {
            let ir = load(
                args.infra.clone(),
                args.profile.clone(),
                Some(args.op.clone()),
            )?;
            if args.recovery.metastable {
                return syssim_live::recovery::live(&ir, args);
            }
            syssim_live::run(ir, args)?
        }
        Cli::Catalog { cmd } => match cmd {
            Catalog::Inspect { id } => {
                if let Some(g) = syssim_catalog::gpu(&id) {
                    println!(
                        "{}",
                        serde_json::json!({"hardware":g,"monthly_usd":g.usd_hour*730.,"confidence":"ESTIMATE"})
                    );
                    return Ok(true);
                }
                let e = syssim_catalog::get(&id).ok_or_else(|| {
                    format!(
                        "E016 unknown engine. Did you mean {}?",
                        syssim_catalog::suggest(&id)
                    )
                })?;
                println!("{}\n{}", serde_json::to_string_pretty(e)?, e.snippet())
            }
            cmd => {
                for g in syssim_catalog::GPUS {
                    if matches!(&cmd,Catalog::List{category} if category.as_deref().is_none_or(|s|s=="gpu"))
                    {
                        println!(
                            "{} | gpu | {} GB | {} GB/s | USD {}/h",
                            g.id, g.memory_gb, g.bandwidth_gbs, g.usd_hour
                        )
                    }
                }
                for e in syssim_catalog::all() {
                    let line = format!(
                        "{} | {} | {} | {} us | {}",
                        e.id, e.category, e.family, e.base_latency_us, e.default_image
                    );
                    if match &cmd {
                        Catalog::List { category } => {
                            category.as_ref().is_none_or(|c| c == &e.category)
                        }
                        Catalog::Search { query } => {
                            line.to_lowercase().contains(&query.to_lowercase())
                        }
                        _ => false,
                    } {
                        println!("{line}")
                    }
                }
            }
        },
        Cli::Doctor { path } => return launch::doctor(path),
        Cli::Init {
            dir,
            preset,
            from_compose,
            template,
            force,
        } => {
            if preset.is_some() || from_compose.is_some() {
                launch::init(
                    dir.unwrap_or_else(|| "syssim".into()),
                    preset.as_deref().unwrap_or("minimal"),
                    from_compose,
                )?
            } else {
                project::init(
                    dir.ok_or("provide DIR, --preset or --from-compose")?,
                    template,
                    force,
                )?
            }
        }
        Cli::Fmt { paths, check } => return project::fmt(paths, check),
        Cli::Lsp => syssim_lsp::serve(std::io::stdin().lock(), std::io::stdout().lock())?,
        Cli::Capacity {
            infra,
            profile,
            op,
            min_rps,
            max_rps,
            steps,
            json,
            md,
        } => {
            let i = load(infra, profile, Some(op))?;
            println!("Confidence: {}", i.confidence());
            let curve = syssim_hunt::capacity::run(&i, min_rps, max_rps, steps)?;
            reports(
                json,
                md,
                serde_json::to_string_pretty(&curve)?,
                curve.markdown(),
            )?;
        }
        Cli::Drift {
            infra,
            against_compose,
            against_k8s,
            envoy,
            json,
            md,
        } => {
            if against_compose.is_none() && against_k8s.is_none() {
                return Err("provide --against-compose or --against-k8s".into());
            }
            let ir = load(infra, None, None)?;
            let mut rows = vec![];
            for (k, path) in [(false, against_compose), (true, against_k8s)] {
                if let Some(p) = path {
                    drift::compare(&ir, k, p, envoy.clone(), &mut rows)?
                }
            }
            reports(
                json,
                md,
                serde_json::to_string_pretty(&serde_json::json!({"changes":rows}))?,
                drift::markdown(&rows),
            )?;
            return Ok(rows.is_empty());
        }
        Cli::Tui(options) => syssim_tui::launch(options)?,
        Cli::Ingest {
            infra,
            from_otel,
            from_prom,
            out_prof,
            out_op,
        } => {
            let read = |p: Option<String>| {
                p.map(syssim_ir::read_text)
                    .transpose()
                    .map(Option::unwrap_or_default)
            };
            let o = syssim_ingest::ingest(
                &syssim_lang::open(std::path::Path::new(&infra))?.text,
                &read(from_otel)?,
                &read(from_prom)?,
            )?;
            println!("{} spans, {:?} workload", o.spans, o.shape);
            fs::write(out_prof, o.profile)?;
            fs::write(out_op, o.operation)?;
        }
        Cli::Test { dir, policy, json } => return suite::test(dir, policy, json),
        Cli::Import {
            scaffold,
            from_tfstate,
            envoy,
            from_compose,
            from_k8s,
            out,
        } => {
            let src = if let Some(file) = from_tfstate {
                suite::import(&fs::read_to_string(file)?)?
            } else {
                let k = from_k8s.is_some();
                manifest(from_compose.or(from_k8s).ok_or("missing input")?, k, envoy)?
            };
            if scaffold {
                let ir = syssim_lang::compile(("infra", &src), None, None)?;
                let path = &ir.endpoints.first().ok_or("missing route")?.path;
                let fault = ir
                    .nodes
                    .iter()
                    .find(|n| matches!(n.kind, NodeKindIr::Redis { .. }))
                    .map_or(String::new(), |n| {
                        format!("chaos at 3s kill {} for 4s", n.name)
                    });
                let prof=format!("profile app {{ endpoint {path} {{ cpu_cost: 1ms redis_ops: 1 db_reads: 1 }} }}\n");
                let op = format!(
                    "scenario outage {{ duration: 10s workload {path} constant 100rps {fault} }}\n"
                );
                syssim_lang::compile(("infra", &src), Some(("prof", &prof)), Some(("op", &op)))?;
                fs::create_dir(&out)?;
                let dir = std::path::Path::new(&out);
                for (file,data) in [("cluster.infra",src.as_str()),("app.prof",&prof),("outage.op",&op),("README.md","# Imported model\n\nRun syssim run cluster.infra --profile app.prof outage.op here. Roles and routes are inferred from images, ports and references. Limits and environment settings are declared values. Fractional CPUs round up. CPU time, cache hits, operations and load are estimates. Nothing was measured. Run syssim ingest --infra cluster.infra --from-otel traces.json --out-prof measured.prof --out-op measured.op and validate against an independent holdout.\n")]{fs::write(dir.join(file),data)?}
            } else {
                fs::write(&out, src)?;
            }
            println!("Checked and wrote {out}");
        }
        Cli::Hunt {
            recovery,
            md,
            json,
            matrix,
            compound,
            infra,
            profile,
            op,
            budget,
            out_counterexample,
        } => {
            let i = load(infra, profile, Some(op))?;
            if recovery.metastable {
                return recovery.check(&i, None, md, json);
            }
            if compound || matrix.is_some() {
                let m = syssim_hunt::matrix::matrix(&i, if compound { budget } else { 0 })?;
                println!("{} cells, {} compound pairs", m.cells.len(), m.pairs_tested);
                if let Some(p) = matrix {
                    fs::write(p, serde_json::to_vec_pretty(&m)?)?
                }
                if let Some(c) = m.synergy {
                    println!("Synergy {} · {}", c.node, c.fault);
                    if let Some(p) = out_counterexample {
                        fs::write(p, c.replay_op)?
                    }
                } else if compound {
                    println!("No synergy in budget");
                    return Ok(false);
                }
                return Ok(true);
            }
            let hits = syssim_hunt::hunt(&i, budget)?;
            for f in &hits {
                println!(
                    "{} · seed {} · {}",
                    f.fault,
                    f.seed,
                    if f.adjacent_pass {
                        "adjacent lower value passes"
                    } else {
                        "upper bound only"
                    }
                )
            }
            if let Some(f) = hits.first() {
                if let Some(path) = out_counterexample {
                    fs::write(path, &f.scenario)?
                }
            } else {
                println!("No counterexample in budget");
                return Ok(false);
            }
        }
        Cli::Optimize {
            budget,
            search_replicas,
            search_pool_max,
            search_max_inflight,
            md,
            html,
            out_best,
            min_replicas,
            ha_n_minus_1,
            json,
            infra,
            profile,
            op,
            trials,
            write_best,
        } => {
            let src = syssim_lang::open(std::path::Path::new(&infra))?.text;
            let i = load(infra, profile, Some(op))?;
            let axes = [
                search_replicas.as_deref(),
                search_pool_max.as_deref(),
                search_max_inflight.as_deref(),
            ];
            let explicit = axes.iter().any(Option::is_some)
                || budget.is_some()
                || html.is_some()
                || md.is_some()
                || out_best.is_some();
            let legacy = ha_n_minus_1
                || min_replicas.is_some()
                || write_best.is_some()
                || std::env::args().any(|a| a == "--trials" || a.starts_with("--trials="));
            if explicit && legacy {
                return Err("Use search flags or legacy HA trials separately".into());
            }
            if !legacy {
                let r = syssim_hunt::pareto::search(&i, &src, budget.unwrap_or(50), axes)?;
                let report = r.markdown();
                print!("{report}");
                if let Some(p) = json {
                    fs::write(p, serde_json::to_vec_pretty(&r)?)?
                }
                if let Some(p) = md {
                    fs::write(p, report)?
                }
                if let Some(p) = html {
                    fs::write(p, r.html())?
                }
                if let (Some(p), Some(best)) = (out_best, &r.best) {
                    fs::write(p, best)?
                }
                return Ok(r.best.is_some());
            }
            let result = syssim_hunt::optimize_safe(
                &i,
                &src,
                trials,
                min_replicas.unwrap_or(1),
                ha_n_minus_1,
            )?;
            println!("ha_n_minus_1_verified: {}", result.ha_n_minus_1_verified);
            if let Some(p) = json {
                fs::write(p, serde_json::to_vec_pretty(&result)?)?
            }
            println!(
                "{} candidates, {} Pareto points",
                result.evaluated,
                result.frontier.len()
            );
            for p in &result.recommendations {
                println!(
                    "{} ${:.2}/mo · p99 {} us · {} bps\n{}",
                    p.label, p.monthly_usd, p.p99_us, p.error_rate_bps, p.diff
                )
            }
            if let Some(best) = result.recommendations.first() {
                if let Some(path) = write_best {
                    fs::write(path, &best.infra)?
                }
            } else {
                println!("No passing candidate");
                return Ok(false);
            }
        }
        Cli::Diff {
            scenario,
            html,
            recovery,
            policy,
            base,
            candidate,
            profile,
            op,
            md,
            json,
        } => {
            let modern = html.is_some()
                || scenario.is_some()
                || op.is_none()
                || (policy.is_none() && !recovery.metastable && md.is_none() && json.is_none());
            let sibling = |name: &str| {
                std::path::Path::new(&base)
                    .with_file_name(name)
                    .to_string_lossy()
                    .into_owned()
            };
            let profile = profile.or_else(|| {
                (op.is_none() && std::path::Path::new(&sibling("traffic.prof")).exists())
                    .then(|| sibling("traffic.prof"))
            });
            let op = op.or(scenario).unwrap_or_else(|| sibling("outage.op"));
            let a = load(base.clone(), profile.clone(), Some(op.clone()))?;
            if modern
                && !a.nodes.iter().any(|n| {
                    n.policy.gpu.is_some() || n.policy.cells.is_some() || n.policy.hpa.is_some()
                })
                && !recovery.metastable
                && policy.is_none()
                && md.is_none()
                && json.is_none()
            {
                let b = load(candidate.clone(), profile, Some(op))?;
                return launch::diff(&a, &b, &base, &candidate, html);
            }

            let b = load(candidate, profile, Some(op))?;
            if recovery.metastable {
                return recovery.check(&b, Some(&a), md, json);
            }
            let policy = policy::Policy::read(policy)?;
            println!("Confidence: {}", b.confidence());
            let mut errors = policy.nodes(&b);
            let mut pass = true;
            let mut report = format!(
                "**Model confidence** [{}] — {}\n\n",
                b.badge(),
                b.confidence()
            );
            let mut rows = vec![];
            for (sa, sb) in a.scenarios.iter().zip(&b.scenarios) {
                let x = syssim_core::run(&a, sa, sa.seed)?;
                let y = syssim_core::run(&b, sb, sa.seed)?;
                let (ok, m, r) = comparison::compare_with_limits(&sa.name, &x, &y, policy.limits());
                errors.extend(policy.check(&sb.name, y.cost.monthly_usd, Some(&y), Some(&x)));
                pass &= ok;
                report += &m;
                rows.push(r)
            }
            if !errors.is_empty() {
                report += "## Policy failure\n";
                for e in &errors {
                    report += &format!("- {e}\n")
                }
                for r in &mut rows {
                    r["policy_violations"] = serde_json::json!(errors)
                }
            }
            report += if pass && errors.is_empty() {
                "\n**Policy PASS**\n"
            } else {
                "\n**Policy FAIL**\n"
            };
            if let Some(file) = html {
                let escaped = report
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let mut page=String::from("<!doctype html><meta charset=utf-8><title>SysSim PR gate</title><style>body{font:16px system-ui;max-width:980px;margin:3em auto}table{width:100%;border-collapse:collapse}td{padding:.45em;border-bottom:1px solid #abc}tr:first-child{background:#def}</style><h1>SysSim PR gate</h1>");
                let mut table = false;
                for line in escaped.lines() {
                    if line.contains('|') {
                        if !table {
                            page += "<table>";
                            table = true
                        }
                        if !line.contains("---") {
                            page += &format!(
                                "<tr><td>{}</td></tr>",
                                line.trim_matches('|').replace('|', "</td><td>")
                            );
                        }
                    } else {
                        if table {
                            page += "</table>";
                            table = false
                        }
                        page += &format!("<div>{line}</div>");
                    }
                }
                fs::write(file, page)?;
            }
            print!("{report}");
            if let Some(path) = md {
                fs::write(path, report)?
            }
            if let Some(path) = json {
                fs::write(
                    path,
                    if rows.len() == 1 {
                        serde_json::to_vec_pretty(&rows[0])?
                    } else {
                        serde_json::to_vec_pretty(&rows)?
                    },
                )?
            }
            if !errors.is_empty() {
                return Err(errors.join("\n").into());
            }
            return Ok(pass);
        }
        Cli::Build { infra, target, out } => {
            let i = load(infra, None, None)?;
            if target == "terraform" {
                let files = syssim_emit::terraform::render(&i)?;
                fs::create_dir_all(&out)?;
                for (name, body) in files {
                    fs::write(out.join(name), body)?
                }
                return Ok(true);
            }
            let target = if target == "compose" {
                "docker".into()
            } else {
                target
            };
            let (file, yml) = syssim_emit::render(&i, &target)?;
            fs::create_dir_all(&out)?;
            for (config, text) in syssim_emit::configs(&i)? {
                fs::write(out.join(config), text)?;
            }
            fs::write(out.join(file), yml)?;
            println!("{}", out.join(file).display())
        }
        Cli::Calibrate { input, node, out } => {
            let f = syssim_cal::fit(&syssim_cal::parse(&syssim_ir::read_text(input)?)?)?;
            println!("R² {:.8} baseline {:.4}", f.r_squared, f.baseline);
            fs::write(out, f.profile(&node))?
        }
        Cli::Check {
            scenario,
            gates,
            policy,
            infra,
            profile,
            op,
        } => {
            let guard = scenario.is_some() || gates.active();
            let i = load(infra, profile, op.or(scenario))?;
            if let Some(error) = policy::Policy::default().nodes(&i).into_iter().find(|e| {
                e.starts_with("P009")
                    || e.starts_with("P010")
                    || e.starts_with("P011")
                    || e.starts_with("P012")
                    || e.starts_with("P013")
            }) {
                return Err(error.into());
            }
            if guard {
                if policy.is_some() {
                    return Err("Run legacy --policy separately".into());
                }
                return gates.check(&i);
            }
            if policy.is_some() {
                let p = policy::Policy::read(policy)?;
                let mut errors = p.nodes(&i);
                let mut pass = true;
                if i.scenarios.is_empty() {
                    errors.extend(p.check(
                        &i.cluster_name,
                        syssim_cost::estimate(&i, 1, 0, &[]).monthly_usd,
                        None,
                        None,
                    ))
                }
                for s in &i.scenarios {
                    let r = syssim_core::run(&i, s, s.seed)?;
                    pass &= r.pass;
                    errors.extend(p.check(&s.name, r.cost.monthly_usd, Some(&r), None))
                }
                if !errors.is_empty() {
                    return Err(errors.join("\n").into());
                }
                if !pass {
                    println!("SLA failure");
                    return Ok(false);
                }
            }
            println!(
                "OK {} · {} nodes · {} endpoints",
                i.cluster_name,
                i.nodes.len(),
                i.endpoints.len()
            )
        }
        Cli::Run {
            infra,
            profile,
            op,
            seed,
            json,
            timeseries,
            max_inflight,
        } => {
            let mut i = load(infra, profile, op)?;
            println!("Confidence: {}", i.confidence());
            if i.scenarios.is_empty() {
                if i.endpoints.is_empty() {
                    return Err("missing route".into());
                }
                i.scenarios.push(ScenarioIr {
                    name: "preview".into(),
                    duration_us: 1000000,
                    workloads: vec![WorkloadIr {
                        rps: 100,
                        ..Default::default()
                    }],
                    ..Default::default()
                })
            }
            let mut reports = vec![];
            for s in &i.scenarios {
                let o = syssim_core::run_with_limit(&i, s, seed.unwrap_or(s.seed), max_inflight)?;
                println!("circuit_open_rejects {} max_queue_depth {} max_consumer_lag_us {} dlq_count {}",o.circuit_open_rejects,o.max_queue_depth,o.max_consumer_lag_us,o.dlq_count);
                if let Some(m) = &o.scale {
                    println!("{}", serde_json::to_string(m)?);
                    println!("{}", serde_json::to_string(&o.cost)?);
                }
                println!("{}  seed {}  {} requests  {} errors ({} bps)\np50 {} us  p95 {} us  p99 {} us  p99.9 {} us\nbottleneck {}  OOM {}  max repl lag {} us  retries {}  shed {}  pool timeouts {}",s.name,o.seed,o.requests,o.errors,o.error_rate_bps,o.p50_us,o.p95_us,o.p99_us,o.p999_us,o.bottleneck,o.oom_kills,o.max_repl_lag_us,o.retries,o.shed,o.pool_timeouts);
                for (a, v, ok) in &o.assertions {
                    println!(
                        "{:4}  {:32} actual {}",
                        if *ok { "PASS" } else { "FAIL" },
                        a,
                        v
                    )
                }
                println!(
                    "Monthly USD ${:.2} · per 1M successes {}",
                    o.cost.monthly_usd,
                    o.cost
                        .usd_per_million_success
                        .map_or("n/a".into(), |v| format!("${v:.6}"))
                );
                for (h, v) in i.hosts.iter().zip(&o.cost.hosts) {
                    println!("Host {} ${v:.2}", h.name)
                }
                for (n, v) in i.nodes.iter().zip(&o.cost.nodes) {
                    println!("Node {} ${v:.2}", n.name)
                }
                reports.push(o)
            }
            if let Some(path) = timeseries {
                fs::write(
                    path,
                    if reports.len() == 1 {
                        serde_json::to_vec_pretty(&reports[0].timeseries)?
                    } else {
                        serde_json::to_vec_pretty(
                            &reports.iter().map(|r| &r.timeseries).collect::<Vec<_>>(),
                        )?
                    },
                )?
            }
            if let Some(path) = json {
                fs::write(
                    path,
                    if reports.len() == 1 {
                        serde_json::to_string_pretty(&reports[0])?
                    } else {
                        serde_json::to_string_pretty(&reports)?
                    },
                )?
            }
            return Ok(reports.iter().all(|x| x.pass));
        }
        Cli::Fuzz {
            infra,
            profile,
            op,
            trials,
        } => {
            if trials == 0 {
                return Err("trials must be positive".into());
            }
            let i = load(infra, profile, Some(op))?;
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(rayon::current_num_threads().min(8))
                .build()?;
            for s in &i.scenarios {
                let count = s.chaos_events.len();
                if count > 63 {
                    return Err("fuzz supports up to 63 faults".into());
                }
                let space = 1u64 << count;
                let result = pool.install(|| {
                    (0..trials)
                        .into_par_iter()
                        .map(|j| {
                            let mut t = s.clone();
                            let mask = j as u64 % space;
                            let mut bit = 0;
                            t.chaos_events.retain(|_| {
                                let keep = mask & (1 << bit) != 0;
                                bit += 1;
                                keep
                            });
                            let seed = t.seed.wrapping_add(j as u64 / space);
                            let o = syssim_core::run(&i, &t, seed)?;
                            Ok::<_, String>((!o.pass).then_some((mask.count_ones(), mask, seed)))
                        })
                        .try_reduce(
                            || None,
                            |a, b| {
                                Ok(match (a, b) {
                                    (Some(x), Some(y)) => Some(x.min(y)),
                                    _ => a.or(b),
                                })
                            },
                        )
                })?;
                if let Some((k, mask, seed)) = result {
                    println!(
                        "{} smallest observed failure with {k} faults, seed {seed}",
                        s.name
                    );
                    for (j, c) in s.chaos_events.iter().enumerate() {
                        if mask & (1 << j) != 0 {
                            println!("{c:?}")
                        }
                    }
                } else {
                    println!("{} passed {trials} trials", s.name)
                }
            }
        }
    }
    Ok(true)
}
fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|x| x == "plan-gate") {
        return match Cli::try_parse() {
            Ok(Cli::PlanGate(a)) => match a.execute() {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::from(2),
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                let _ = e.print();
                if e.use_stderr() {
                    ExitCode::FAILURE
                } else {
                    ExitCode::SUCCESS
                }
            }
            _ => ExitCode::FAILURE,
        };
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|x| x == "blind-test")
        && std::env::args_os().any(|x| x.to_string_lossy().split('=').next() == Some("--max-iops"))
    {
        eprintln!("--max-iops is forbidden in witnessed runs; pass --local-experiment for unwitnessed local sensitivity tests. Use docker-audit for overrides.");
        return ExitCode::from(2);
    }
    match execute() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
