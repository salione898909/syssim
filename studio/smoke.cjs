const fs = require("node:fs"),
  assert = require("node:assert/strict");
const read = (f) => fs.readFileSync(f, "utf8");
const api = eval(read("studio/pkg/engine.js") + "\nwasm_bindgen");
api.initSync({ module: fs.readFileSync("studio/pkg/engine_bg.wasm") });
let args = ["flash_sale.infra", "order_api.prof", "black_friday.op"].map((x) =>
  read("examples/flash_sale/" + x),
);
const ir = api.compile_and_check(...args);
assert.equal(ir.nodes.length, 5);
const bad = api.compile_and_check(
  args[0].replace("replicas: 4", "replicas: 0"),
  ...args.slice(1),
);
assert.equal(bad.code, "E003");
assert.equal(bad.file, "infra");
assert.equal(bad.line, 22);
const result = api.simulate(...args, 42, 1048576);
assert.equal(result.requests, 1000000);
assert.equal(result.pass, true);
assert.deepEqual(result, JSON.parse(read("verification/a.json")));
for (const k of ["docker", "k8s", "envoy"])
  assert.ok(api.emit_manifest(args[0], k).length > 100);
const tiny =
  "scenario smoke { duration:1s workload /order constant 10rps assert error_rate < 1% }";
assert.equal(
  api.optimize_infra(args[0], args[1], tiny, 4).recommendations.length,
  3,
);
assert.ok(api.hunt(args[0], args[1], tiny, 6).length);
console.log(
  "WASM smoke passed. Complete report matches native JSON including buckets and cost.",
);
for (const type of ["docker", "k8s"]) {
  const imported = api.import_manifest(
    api.emit_manifest(args[0], type),
    type === "k8s",
  );
  assert.equal(api.compile_and_check(imported, "", "").nodes.length, 5);
}
assert.match(api.compare_infra(args[0], args[0], args[1], tiny), /PASS/);
console.log("WASM importer and CI diff passed.");
const v = path => read("verification/" + path);
assert.equal(api.simulate_json(...args), v("a.json"));
const lab = [args[0],args[1],read("examples/policy/compound.op")];
const matrix = api.blast_radius(...lab,80);
assert.deepEqual(matrix,JSON.parse(v("blast_radius.json")));
assert.equal(matrix.synergy.replay_op,v("compound_fail.op"));
assert.equal(api.simulate(lab[0],lab[1],matrix.synergy.replay_op).pass,false);
const observed = api.ingest_telemetry(args[0],...["otel","prom"].map(k=>read("examples/telemetry/"+k+"_flash_sale.json")));
assert.equal(observed.profile,v("ingested.prof"));
assert.equal(observed.operation,v("ingested.op"));
assert.deepEqual(api.optimize_ha(...lab,4),JSON.parse(v("ha.json")));
for(const [key,val] of Object.entries(api.terraform_files(args[0]))) assert.equal(val,v("terraform/"+key));
const prod=read("examples/policy/production.infra");
assert.equal(api.compare_infra(prod,prod,lab[1],lab[2]),v("pr_report.md"));
console.log("Native and WASM agree on serialized simulation, Markdown, HCL, telemetry, HA frontier and blast radius.");
