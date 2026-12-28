"""Embed the actual wasm-bindgen worker, engine and fixtures for offline file:// use."""
from pathlib import Path
import base64, json
here=Path(__file__).resolve().parent
ex=here.parent/'examples'
flash=ex/'flash_sale'
stress=ex/'oom_stress'
def files(a,b,c):
    return [p.read_text() for p in (a,b,c)]
presets={k:files(flash/'flash_sale.infra',flash/'order_api.prof',flash/f'{op}.op') for k,op in [('flash_sale','black_friday'),('windows','windows')]}
presets['oom_stress']=files(*(stress/f'stress.{x}' for x in ['infra','prof','op']))
presets['compound']=files(flash/'flash_sale.infra',flash/'order_api.prof',ex/'policy/compound.op')
for name in ['fullstack_vite_go_kafka', 'polyglot_microservices', 'edge_ai_realtime', 'real_world/ecommerce_payments', 'real_world/ai_inference_pipeline', 'real_world/fintech_ledger']:
    presets[name]=files(*(ex/name/n for n in ['cluster.infra','api.prof','load.op']))
samples=[(ex/f'telemetry/{key}_flash_sale.json').read_text() for key in ('otel','prom')]
worker=(here/'pkg/engine.js').read_text()+'\n'+(here/'worker.js').read_text()
worker=worker.replace("module_or_path = fetch(module_or_path);","throw new Error('Offline Studio requires embedded bytes');")
def embed(o):
    return json.dumps(o).replace('<','\\u003c')
data='const samples='+embed(samples)+';const presets='+embed(presets)+',workerSource='+embed(worker)+',binary="'+base64.b64encode((here/'pkg/engine_bg.wasm').read_bytes()).decode()+'";'
data+="const labSources="+embed([p.read_text() for p in sorted((ex/"blueprints").glob("*.syssim"))]+[(ex/"enterprise"/k).read_text() for k in ("gateway.syssim","spot.syssim")])+";"
html=(here/'template.html').read_text().replace('/*STYLE*/',(here/'style.css').read_text()).replace('/*SCRIPT*/',data+(here/'app.js').read_text()+';'+(here/'lab.js').read_text())
(here/'index.html').write_text(html)
