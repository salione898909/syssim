const fs = require("node:fs"),
  assert = require("node:assert/strict");
const read = (f) => fs.readFileSync(f, "utf8");
const api = eval(read("studio/pkg/engine.js") + "\nwasm_bindgen");
api.initSync({ module: fs.readFileSync("studio/pkg/engine_bg.wasm") });
const [infra, prof, op, native] = process.argv.slice(2);
const got = JSON.parse(api.simulate_json(...[infra, prof, op].map(read)));
assert.deepEqual(got, JSON.parse(read(native)));
console.log(infra, "WASM and native reports match");
