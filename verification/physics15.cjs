// Native/WASM equivalence for a known, retrospective fixture.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const read = p => fs.readFileSync(p, 'utf8')
const api = eval(read('studio/pkg/engine.js') + '\nwasm_bindgen')
api.initSync({ module: fs.readFileSync('studio/pkg/engine_bg.wasm') })
const profile = read('docker-evidence/docker_calibrated.prof')
const op = read('benchmarks/blind_test_stack/blind.op').replace('450rps', '480rps\n  chaos at 0s kill hot for 3s')
for (const [discipline, lost] of [['fifo', 1801029], ['random', 134454], ['lifo', 0]]) {
  const model = read('docker-evidence/stack.infra').replace('pool_max:', 'pool_discipline: '+discipline+' pool_max:')
  const result = api.simulate(model,profile,op,577,1048576)
  assert.equal(result.db_zombie_slot_us,lost)
  const capped = model.replace('workers_per_replica: 40','workers_per_replica: 8 max_in_flight: 40')
  const stressed = api.simulate(capped,profile,op.replace('480rps','1600rps'),577,1048576)
  assert.ok(stressed.admission_rejects>0)
  for (const t of ['docker','k8s']) {
    const manifest=api.emit_manifest(capped,t)
    assert.match(manifest,/POOL_DISCIPLINE/)
    assert.match(manifest,/MAX_IN_FLIGHT/)
  }
}
console.log('WASM waiter disciplines, admission and both manifest targets verified')
