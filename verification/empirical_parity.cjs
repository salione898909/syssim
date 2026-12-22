// Run from the workspace root after building the CLI and Studio.
const fs = require("node:fs");
const assert = require("node:assert/strict");
const path = require("node:path");
const os = require("node:os");
const {execFileSync} = require("node:child_process");
const api = eval(fs.readFileSync("studio/pkg/engine.js", "utf8")+"\nwasm_bindgen");
api.initSync({module:fs.readFileSync("studio/pkg/engine_bg.wasm")});
const dir = fs.mkdtempSync(path.join(os.tmpdir(),"syssim-parity-"));
try {
  const base = "benchmarks/blind_test_stack/";
  const infra = base+"stack.infra", op = base+"blind.op";
  const prof = path.join(dir,"tail.prof"), report=path.join(dir,"result.json");
  fs.writeFileSync(prof,'profile measured { provenance: "empirical_calibrated" endpoint /api/order {cpu_cost: 8ms service_sigma: 0.38 base_err_bps: 45} }');
  execFileSync("target/release/syssim",["run",infra,"--profile",prof,op,"--json",report]);
  const wasm = api.simulate_json(...[infra,prof,op].map(f=>fs.readFileSync(f,"utf8")));
  assert.equal(wasm,fs.readFileSync(report,"utf8"));
  console.log("Seeded nonzero sigma and baseline errors produce byte-identical native and WASM JSON.");
} finally {
  fs.rmSync(dir,{recursive:true,force:true});
}
