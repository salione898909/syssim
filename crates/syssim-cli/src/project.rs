use super::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
#[derive(clap::ValueEnum, Clone, Copy)]
pub enum Template {
    #[value(alias = "fullstack-vite-go-kafka")]
    FullstackGoKafka,
    PolyglotMicroservices,
    EdgeAiRealtime,
    Fintech,
    AiPipeline,
    Ecommerce,
    Api,
    FlashSale,
    MultiRegion,
    Modular,
}
pub fn init(dir: PathBuf, template: Template, force: bool) -> ResultOf<()> {
    let mut files = Vec::new();

    let [infra, prof, op] = match template {
        Template::FullstackGoKafka => {
            files.push((
                "main.go",
                include_str!("../../../examples/fullstack_vite_go_kafka/main.go").into(),
            ));
            files.push((
                "vite.config.js",
                include_str!("../../../examples/fullstack_vite_go_kafka/vite.config.js").into(),
            ));
            files.push((
                "docker-compose.yml",
                include_str!("../../../examples/fullstack_vite_go_kafka/docker-compose.yml").into(),
            ));
            syssim_tui::preset(8)
        }
        Template::PolyglotMicroservices => syssim_tui::preset(9),
        Template::EdgeAiRealtime => syssim_tui::preset(10),
        Template::Fintech => syssim_tui::preset(7),
        Template::AiPipeline => syssim_tui::preset(6),
        Template::Ecommerce => syssim_tui::preset(5),
        Template::Modular => {
            files.push((
                "hosts.infra",
                include_str!("../../../examples/modular/hosts.infra").to_owned(),
            ));
            files.push((
                "services.infra",
                include_str!("../../../examples/modular/services.infra").to_owned(),
            ));
            [
                include_str!("../../../examples/modular/cluster.infra"),
                include_str!("../../../examples/modular/api.prof"),
                include_str!("../../../examples/modular/load.op"),
            ]
            .map(str::to_owned)
        }
        Template::MultiRegion => syssim_tui::preset(4),
        Template::FlashSale => syssim_tui::preset(2),
        Template::Api => [
            include_str!("../../../examples/api/cluster.infra"),
            include_str!("../../../examples/api/api.prof"),
            include_str!("../../../examples/api/load.op"),
        ]
        .map(str::to_owned),
    };
    for (file, src) in [
        ("cluster.infra", infra),
        ("api.prof", prof),
        ("load.op", op),
    ] {
        files.push((file, syssim_lang::format_source(&src)?))
    }
    files.push((
        "policy.json",
        include_str!("../../../examples/policy/production_policy.json").into(),
    ));
    files.push((
        ".github/workflows/syssim.yml",
        r#"name: SysSim
on: [push, workflow_dispatch]
permissions:
  contents: read
jobs:
  simulate:
    runs-on: [self-hosted, syssim]
    steps:
      - uses: actions/checkout@v4
      - run: syssim fmt --check .
      - run: syssim check cluster.infra --profile api.prof load.op --policy policy.json
      - run: syssim run cluster.infra --profile api.prof load.op
"#
        .into(),
    ));
    files.push(("README.md",r#"# SysSim starter

Run these commands here with SysSim 1.0 on PATH.

```sh
syssim fmt --check .
syssim check cluster.infra --profile api.prof load.op --policy policy.json
syssim run cluster.infra --profile api.prof load.op
syssim tui cluster.infra --profile api.prof load.op --watch
syssim capacity cluster.infra --profile api.prof load.op --min-rps 100 --max-rps 3000 --steps 8 --md capacity.md
syssim build cluster.infra --target terraform --out terraform
```

Press Ctrl+P for commands. The included push workflow needs a trusted self-hosted runner labeled syssim with the CLI installed.
"#.into()));
    for (file, _) in &files {
        let path = dir.join(file);
        for p in path.ancestors().take_while(|p| *p != dir) {
            if p.is_symlink() {
                return Err(format!("refusing symlink {}", p.display()).into());
            }
        }
        if path.exists() && (!path.is_file() || (!force && path.metadata()?.len() > 0)) {
            return Err(format!("{} exists. Use --force to replace files", path.display()).into());
        }
    }
    for (file, text) in files {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().ok_or("missing parent")?)?;
        fs::write(path, text)?
    }
    println!(
        "Created {}. Run syssim check cluster.infra --profile api.prof load.op there.",
        dir.display()
    );
    Ok(())
}
fn walk(p: &Path, files: &mut BTreeSet<PathBuf>) -> ResultOf<()> {
    if p.is_symlink() {
        return Ok(());
    }
    if p.is_dir() {
        for child in fs::read_dir(p)? {
            let c = child?;
            if !matches!(
                c.file_name().to_str(),
                Some(".git" | "target" | "node_modules")
            ) {
                walk(&c.path(), files)?
            }
        }
    } else if matches!(
        p.extension().and_then(|s| s.to_str()),
        Some("infra" | "prof" | "op")
    ) {
        files.insert(p.into());
    }
    Ok(())
}
pub fn fmt(paths: Vec<PathBuf>, check: bool) -> ResultOf<bool> {
    let mut files = BTreeSet::new();
    for p in paths {
        if !p.exists() {
            return Err(format!("missing {}", p.display()).into());
        }
        walk(&p, &mut files)?
    }
    let mut clean = true;
    for p in files {
        let old = syssim_ir::read_text(&p)?;
        let new = syssim_lang::format_source(&old).map_err(|e| format!("{} {e}", p.display()))?;
        if new == old {
            continue;
        }
        clean = false;
        if check {
            let name = p.display();
            println!(
                "--- {name}\n+++ {name}\n@@ -1,{} +1,{} @@",
                old.lines().count(),
                new.lines().count()
            );
            for (sign, text) in [('-', &old), ('+', &new)] {
                for line in text.lines() {
                    println!("{sign}{line}")
                }
                if !text.is_empty() && !text.ends_with('\n') {
                    println!("\\ No newline at end of file")
                }
            }
        } else {
            fs::write(p, new)?
        }
    }
    Ok(!check || clean)
}
