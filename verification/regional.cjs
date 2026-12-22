const fs = require("node:fs"), assert = require("node:assert/strict");
const read = path => fs.readFileSync(path, "utf8");
const api = eval(read("studio/pkg/engine.js") + "\nwasm_bindgen");
api.initSync({ module: fs.readFileSync("studio/pkg/engine_bg.wasm") });
const args = ["global_shop.infra", "global_shop.prof", "region_failover.op"]
    .map(file => read("examples/multi_region/" + file));
assert.equal(api.simulate_json(...args).trim(), read("verification/regional.json").trim());
console.log("Multi-region native and WASM JSON match byte for byte excluding trailing whitespace.");
