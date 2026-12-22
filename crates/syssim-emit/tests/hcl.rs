use std::collections::{BTreeMap, BTreeSet};
use syssim_emit::terraform::render;
fn validate(files: &BTreeMap<String, String>) -> Result<(), String> {
    let mut refs = BTreeSet::new();
    let mut defs = BTreeSet::new();
    for (name, text) in files {
        let body = hcl::parse(text).map_err(|e| e.to_string())?;
        if body.attributes().next().is_some() {
            return Err("root attribute".into());
        }
        for block in body.blocks() {
            let labels = block.labels();
            let expected = match block.identifier() {
                "terraform" => 0,
                "provider" | "output" => 1,
                "variable" if name == "variables.tf" => 1,
                "resource" => 2,
                _ => return Err("unknown or misplaced block".into()),
            };
            if labels.len() != expected {
                return Err("bad labels".into());
            }
            let addr = match block.identifier() {
                "provider" => format!(
                    "provider.{}.{:?}",
                    labels[0].as_str(),
                    block
                        .body
                        .attributes()
                        .find(|a| a.key() == "alias")
                        .map(|a| a.expr())
                ),
                "resource" => format!("{}.{}", labels[0].as_str(), labels[1].as_str()),
                "variable" => format!("var.{}", labels[0].as_str()),
                _ => format!("{}{:?}", block.identifier(), labels),
            };
            if !defs.insert(addr) {
                return Err("duplicate address".into());
            }
        }
        // Generated templates only use direct traversals. Reject template directives.
        if text.replace("$${", "").replace("%%{", "").contains("${")
            || text.replace("%%{", "").contains("%{")
        {
            return Err("interpolation".into());
        }
        let mut quoted = false;
        let mut escaped = false;
        let mut code = String::new();
        for ch in text.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            if quoted && ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == '"' {
                quoted = !quoted;
                code.push(' ')
            } else if !quoted {
                code.push(ch)
            }
        }
        for word in code.split(|c: char| !c.is_alphanumeric() && !"._-".contains(c)) {
            if word.starts_with("var.") || word.starts_with("google_") || word.starts_with("aws_") {
                refs.insert(word.split('.').take(2).collect::<Vec<_>>().join("."));
            }
        }
    }
    if !refs.is_subset(&defs) {
        return Err(format!("missing {:?}", refs.difference(&defs)));
    }
    Ok(())
}
#[test]
fn hcl_modules() {
    let source = include_str!("../../../examples/flash_sale/flash_sale.infra");
    for cloud in [
        source.to_string(),
        source
            .replace("aws", "gcp")
            .replace("us-east-1", "us-central1"),
    ] {
        let mut i = syssim_lang::compile(("i", &cloud), None, None).unwrap();
        i.nodes[1].image = Some("example/${v}:%{x}".into());
        let files = render(&i).unwrap();
        assert_eq!(files.len(), 4);
        validate(&files).unwrap();
        assert_eq!(files, render(&i).unwrap());
        assert!(
            files["main.tf"].contains("allkeys-lru")
                && files["main.tf"].contains("max_connections")
        );
        for bad in [
            "resource \"x\" \"y\" {",
            "module \"x\" {}",
            "output \"foo\" { value = var.typo }",
            "output \"foo\" { value = \"${var.region}\" }",
            "resource \"x\" \"y\" {}\nresource \"x\" \"y\" {}",
        ] {
            let mut copy = files.clone();
            copy.insert("broken.tf".into(), bad.into());
            assert!(validate(&copy).is_err(), "{bad}")
        }
    }
}

#[test]
fn hcl_from_cli() {
    if let Ok(dir) = std::env::var("SYSSIM_HCL_DIR") {
        let files = ["providers.tf", "variables.tf", "main.tf", "outputs.tf"]
            .into_iter()
            .map(|f| {
                (
                    f.to_string(),
                    std::fs::read_to_string(std::path::Path::new(&dir).join(f)).unwrap(),
                )
            })
            .collect();
        validate(&files).unwrap()
    }
}

#[test]
fn regional_hpa() {
    let src = include_str!("../../../examples/multi_region/global_shop.infra");
    for cloud in ["aws", "gcp"] {
        let ir = syssim_lang::compile(("shop", &src.replace("aws", cloud)), None, None).unwrap();
        let f = render(&ir).unwrap();
        validate(&f).unwrap();
        assert!(f["main.tf"].contains(if cloud == "aws" {
            "TargetTrackingScaling"
        } else {
            "max_instance_count"
        }));
    }
}
