use std::{collections::BTreeMap, path::Path};
use syssim_lang::*;
#[derive(Default)]
struct Fs(BTreeMap<String, String>);
impl FileResolver for Fs {
    fn read(&self, p: &Path) -> Result<String, String> {
        self.0
            .get(&p.to_string_lossy().replace('\\', "/"))
            .cloned()
            .ok_or("missing".into())
    }
}
impl Fs {
    fn put(&mut self, k: &str, v: &str) {
        self.0.insert(k.into(), v.into());
    }
}
#[test]
fn virtual_team_modules() {
    let mut fs = Fs::default();
    fs.put(
        "cluster.infra",
        "import \"base.infra\"\ncluster c { import \"app/service.infra\" route /a: api }",
    );
    fs.put("base.infra", "cluster base {host shared {ram:2GB}}");
    fs.put("app/service.infra", "import \"../worker.infra\"");
    fs.put("worker.infra", "node api service on shared {replicas:2}");
    fs.put("p.prof", "profile p {import \"api.prof\"}");
    fs.put("api.prof", "profile team { endpoint /a {cpu_cost:9ms} }");
    fs.put(
        "o.op",
        "import \"extra.op\"\nscenario second {duration:1s workload /a constant 10rps}",
    );
    fs.put(
        "extra.op",
        "scenario first {duration:1s workload /a constant 2rps}",
    );
    let compile = |fs: &Fs| {
        compile_documents(
            &resolve(fs, "cluster.infra")?,
            Some(&resolve(fs, "p.prof")?),
            Some(&resolve(fs, "o.op")?),
        )
    };
    let ir = compile(&fs).unwrap();
    assert_eq!(ir.scenarios[0].name, "first");
    assert_eq!(ir.scenarios.len(), 2);
    assert_eq!(ir.endpoints[0].cpu_cost_us, 9000);
    for src in fs.0.values_mut() {
        *src = format_source(src).unwrap();
        assert_eq!(*src, format_source(src).unwrap())
    }
    assert_eq!(compile(&fs).unwrap(), ir);
    fs.put(
        "worker.infra",
        "node api service on shared {\n replicas:1 min_replicas:2\n}",
    );
    assert!(compile(&fs).unwrap_err().contains("worker.infra:2:11 E011"));
}
#[test]
fn import_limits() {
    let mut fs = Fs::default();
    for j in 0..18 {
        fs.put(&format!("{j}.op"), &format!("import \"{}.op\"", j + 1))
    }
    assert!(resolve(&fs, "0.op").err().unwrap().contains("E014"));
    fs.put("2.op", "import \"0.op\"");
    assert!(resolve(&fs, "0.op")
        .err()
        .unwrap()
        .contains("E013 circular import 0.op -> 1.op -> 2.op -> 0.op"));
    for invalid in [
        "../file.op",
        "/file.op",
        "C:/file.op",
        "missing.op",
        "foo.infra",
    ] {
        fs.put("0.op", &format!("import \"{invalid}\""));
        assert!(resolve(&fs, "0.op").err().unwrap().contains("E014"));
    }
}
#[test]
fn comments_and_ir() {
    let src="// start\ncluster x{host h{ram:1GB}/* keep */node a service on h{image:\"registry.test/a:1\"} # note\nnode b service on h{}link to a->b{}route /a{a->b}}";
    let f = format_source(src).unwrap();
    assert_eq!(format_source(&f).unwrap(), f);
    for term in [
        "// start",
        "/* keep */",
        "# note",
        "  host h {",
        "ram: 1GB",
        "a -> b",
    ] {
        assert!(f.contains(term))
    }
    assert_eq!(
        compile(("i", src), None, None),
        compile(("i", &f), None, None)
    );
}
