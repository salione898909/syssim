"""Local v1.8 engineering gates. No external traffic or publication."""
import hashlib
import json
import subprocess
import sys
import time
from pathlib import Path
from zipfile import ZipFile

from verify_v161 import g, DIST, FROZEN, check, checkout

EX = Path('examples')
GPU = EX/'ai_rag_gateway'
HPA = EX/'hpa_lag'
FIN = EX/'finops'
CELL = EX/'cell_saas'


def args(d, layout='cluster', op='load'):
    return [d/(layout+'.infra'), '--profile', d/'app.prof', d/(op+'.op')]


def run(tmp, command, status=0):
    out = tmp/'report.json'
    out.unlink(missing_ok=True)
    g.cli('run', *command, '--json', out, want=status)
    return json.loads(out.read_bytes())


def gpu(tmp):
    g.say('Gate 85 | GPU service, admission, contention, RAG and token SLOs')
    infra = """cluster test { node llm : GpuInferenceCluster {
      gpu: nvidia_h100_sxm gpu_count: 1 model_weights: 35GB kv_bytes_per_token: 128KB
      batching: continuous max_batch_seqs: 8 prefill_tok_per_sec: 10000
      decode_hbm_efficiency: 0.75 timeout: 120s } route /gen: llm }"""
    def test(src, burst=False):
        tokens = '16 output_tokens: 10 output_tokens_max: 160' if burst else '100 output_tokens: 20'
        (tmp/'cluster.infra').write_text(src)
        (tmp/'app.prof').write_text('profile api { endpoint /gen { call llm { prompt_tokens: '+tokens+' } } }')
        (tmp/'load.op').write_text('scenario gen { duration: 4s workload /gen constant 1rps }'
                                   if not burst else 'scenario gen { duration: 2s workload /gen constant 30rps }')
        return run(tmp, args(tmp))
    regular = test(infra)
    assert test(infra) == regular
    slower = test(infra.replace('10000','5000'))
    assert 9900 <= slower['ttft_p99_us'] - regular['ttft_p99_us'] <= 10100
    assert slower['tpot_p99_us'] == regular['tpot_p99_us'] > 0
    for src in [infra.replace('0.75','0.375'), infra.replace('h100_sxm','a100_80gb')]:
        assert test(src)['tpot_p99_us'] > regular['tpot_p99_us'] * 1.5
    assert test(infra.replace('gpu_count: 1','gpu_count: 2'))['tpot_p99_us'] < regular['tpot_p99_us'] * .51
    full = test(infra.replace('35GB','79GB').replace('128KB','16MB'), True)
    assert full['kv_cache_oom_rejects'] and 90 <= full['kv_cache_peak_pct'] <= 100
    c = test(infra, True)
    s = test(infra.replace('continuous','static'), True)
    assert c['output_tokens_per_sec'] > s['output_tokens_per_sec']
    assert c['ttft_p99_us'] < s['ttft_p99_us'] and c['usd_per_1m_output_tokens'] > 0
    g.say('Continuous and static (tokens/s, TTFT p99 us)',[(i['output_tokens_per_sec'],i['ttft_p99_us']) for i in [c,s]])
    x = run(tmp,args(GPU))
    assert x['pass'] and 0 < x['ttft_p99_us'] <= 5000000 and 0 < x['tpot_p99_us'] <= 2000000
    op = (GPU/'load.op').read_text()
    (tmp/'strict.op').write_text(op.replace('<= 5s','<= 500ms').replace('<= 2s','<= 40ms'))
    assert not run(tmp,[*args(GPU)[:-1],tmp/'strict.op'],1)['pass']
    (tmp/'quiet.op').write_text('\n'.join(l for l in op.splitlines() if '/long' not in l and 'chaos' not in l))
    quiet = run(tmp,[*args(GPU)[:-1],tmp/'quiet.op'])
    assert quiet['ttft_p99_us'] < x['ttft_p99_us'] and quiet['tpot_p99_us'] < x['tpot_p99_us']


def hpa(tmp):
    g.say('Gate 86 | HPA delayed observations, first ready cohort and P009')
    r = run(tmp,args(HPA),1)
    assert r['scale_timeline'] == [[0,0,2,0],[75000000,0,2,4],[90000000,0,2,7],[120000000,0,6,3],[135000000,0,9,0]]
    assert (r['autoscale_scale_events'],r['peak_replicas'],r['warming_replicas_peak'],r['overload_window_ms']) == (2,9,7,90000)
    src = (HPA/'cluster.infra').read_text()
    dst = tmp/'floor.infra'
    dst.write_text(src.replace('replicas: 2','replicas: 6').replace('min: 2','min: 6'))
    safe = run(tmp,[dst,*args(HPA)[1:]])
    assert safe['pass'] and safe['overload_window_ms']==0 and safe['p99_us'] < r['p99_us']
    dst.write_text(src.replace('replicas: 2','vpa_mode: auto replicas: 2'))
    assert 'P009' in g.cli('check',dst,want=2)
    manifest = tmp/'controllers.yaml'
    manifest.write_text("""kind: HorizontalPodAutoscaler
spec:
  scaleTargetRef: {kind: Deployment, name: api}
  metrics: [{type: Resource, resource: {name: cpu}}]
---
kind: VerticalPodAutoscaler
spec:
  targetRef: {kind: Deployment, name: api}
  updatePolicy: {updateMode: Auto}
""")
    assert 'P009' in g.cli('import','--from-k8s',manifest,'--out',tmp/'invalid.infra',want=2)


def pareto(tmp):
    g.say('Gate 87 | exact evaluated frontier, repeatability and passing source replay')
    out, md, html, best = [tmp/n for n in ['pareto.json','pareto.md','pareto.html','best.infra']]
    def search():
        t = time.monotonic()
        g.cli('optimize',*args(FIN),'--budget',60,'--search-replicas','1..16','--search-pool-max','1..32',
              '--search-max-inflight','32,64,128,256','--json',out,'--md',md,'--html',html,'--out-best',best)
        elapsed = time.monotonic()-t
        g.say('60 evaluations in',round(elapsed,4),'seconds')
        assert elapsed < 3
        return out.read_bytes()
    raw = search()
    out.unlink()
    assert search()==raw
    r = json.loads(raw)
    points = r['candidates']
    assert len(points)==r['evaluated']==60 and r['search_space']==2048
    def dominates(a,b):
        dims = ('monthly_usd','p99_us','error_bps')
        return all(a[k]<=b[k] for k in dims) and any(a[k]<b[k] for k in dims)
    expected = [b for b in points if not any(dominates(a,b) for a in points)]
    assert sorted(map(str,r['frontier']))==sorted(map(str,expected))
    assert r['lowest_latency']['p99_us']==min(p['p99_us'] for p in points)
    assert all(p['verdict']==('PASS' if p['pass'] else 'FAIL') for p in points)
    baseline = run(tmp,args(FIN))
    win = run(tmp,[best,*args(FIN)[1:]])
    assert win['pass'] and win['cost']['monthly_usd']==r['cheapest_passing']['monthly_usd']==min(p['monthly_usd'] for p in points if p['pass'])
    assert win['cost']['monthly_usd'] < baseline['cost']['monthly_usd']
    g.say('Monthly USD estimate',baseline['cost']['monthly_usd'],'to',win['cost']['monthly_usd'])
    page = html.read_text()
    assert '<svg' in page and '<script' in page and 'http:' not in page and 'https:' not in page
    assert 'Cheapest' in md.read_text()


def cells(tmp):
    g.say('Gate 88 | 100 tenants under 25x noisy neighbor, exact p99 control')
    for layout in ['shared','strict','shuffle']:
        quiet = run(tmp,args(CELL,layout,'quiet'))
        x = run(tmp,args(CELL,layout),1)
        assert x == run(tmp,args(CELL,layout),1)
        g.say(layout,x['impacted_tenant_pct'],'percent impacted, unaffected p99 us',x['unaffected_tenant_p99_us'])
        assert quiet['impacted_tenant_pct']==0 and x['impacted_tenant_p99_us']>5000
        if layout=='shared':
            assert x['impacted_tenant_pct']==100 and not x['isolation_cost_overhead_usd']
        else:
            assert 0<x['impacted_tenant_pct']<=15 and x['isolation_cost_overhead_usd']>0
            assert x['unaffected_tenant_p99_us']==quiet['unaffected_tenant_p99_us']==1000


def mcp(tmp):
    g.say('Gate 89 | MCP initialize, six calls, traversal and budget rejection, EOF')
    root = tmp/'workspace'
    root.mkdir()
    for p in FIN.iterdir():
        (root/p.name).write_bytes(p.read_bytes())
    (root/'docker.yml').write_bytes(Path('verification/docker-compose.yml').read_bytes())
    (tmp/'outside.infra').write_bytes((FIN/'cluster.infra').read_bytes())
    (root/'escape').symlink_to(tmp/'outside.infra')
    def files():
        return {p.name:p.read_bytes() for p in root.iterdir()}
    original = files()
    q = []
    def ask(method, **params):
        q.append(dict(jsonrpc='2.0',method=method,id=len(q)+1,params=params))
    def call(tool, **kwargs):
        ask('tools/call',name='syssim_'+tool,arguments=kwargs)
    ask('initialize',protocolVersion='2025-06-18',capabilities={})
    ask('tools/list')
    a = dict(infra='cluster.infra',profile='app.prof',op='load.op')
    call('run',**a)
    call('diff',base=a['infra'],candidate=a['infra'],op=a['op'],profile=a['profile'])
    call('check',**a)
    call('optimize',**a,budget=6)
    call('hunt',**a,budget=3)
    call('import',path='docker.yml',format='compose')
    call('check',infra='../outside.infra')
    call('check',infra='escape')
    call('optimize',**a,budget=9)
    lines = list(map(json.dumps,q))
    lines.insert(1,json.dumps(dict(jsonrpc='2.0',method='notifications/initialized')))
    p = subprocess.run([g.sim,'mcp','--workspace',root,'--budget','8'],text=True,capture_output=True,
                       input='\n'.join(lines)+'\n',timeout=20,check=True)
    responses = list(map(json.loads,p.stdout.splitlines()))
    assert len(responses)==len(q) and files()==original
    assert all(r['id']==request['id'] and r['jsonrpc']=='2.0' for r,request in zip(responses,q))
    data = [r['result'] for r in responses]
    assert data[0]['serverInfo']['version']=='2.2.0'
    assert {t['name'] for t in data[1]['tools']}=={i['params']['name'] for i in q[2:8]}|{'syssim_replay','syssim_plan_gate','syssim_slo','syssim_dora_pack','syssim_counterfactual'}
    for r in data[2:8]:
        assert not r['isError'] and r['structuredContent']==json.loads(r['content'][0]['text']),r
    run_result,diff,policy,opt,hunt,imported = [r['structuredContent'] for r in data[2:8]]
    assert run_result['scenarios'][0]['cost']['monthly_usd'] and diff['scenarios'] and not policy['violations']
    assert opt['evaluated']==6 and opt['frontier'] and 'findings' in hunt and 'cluster.infra' in imported
    for r,word in zip(data[8:],['workspace','workspace','budget']):
        assert r['isError'] and word in r['content'][0]['text']
    g.say('Six structured responses, two workspace escapes and over-budget call rejected. EOF',p.returncode)


def parity(tmp):
    g.say('Gate 90 | CLI, TUI, diff HTML and offline WASM reports')
    keys = ['ttft_p99_us','tpot_p99_us','kv_cache_peak_pct','autoscale_scale_events','impacted_tenant_pct']
    for d,name,status in [(GPU,'cluster',0),(HPA,'cluster',1),(CELL,'shuffle',1)]:
        cmd = args(d,name)
        out = tmp/'native.json'
        text = g.cli('run',*cmd,'--json',out,want=status)
        report = json.loads(out.read_bytes())
        metrics = next(json.loads(line) for line in text.splitlines() if line.startswith('{"ttft'))
        assert 'Confidence: ESTIMATE' in text and all(metrics[k]==report[k] for k in keys)
        tui = g.cli('tui',*cmd,'--ascii','--snapshot','145x40')
        assert tui.isascii()
        for part in ['TTFT p50/95/99','TPOT p50/95/99',str(report['ttft_p99_us']),str(report['tpot_p99_us']),
                     f"KV peak {report['kv_cache_peak_pct']:.2f}%",f"HPA events {report['autoscale_scale_events']}",
                     f"impacted tenants {report['impacted_tenant_pct']:.2f}%"]:
            assert part in tui,part
        html = tmp/'diff.html'
        g.cli('diff',cmd[0],*cmd,'--md',tmp/'diff.md','--html',html,want=status)
        assert all(k in html.read_text() for k in keys)
        g.run('node','verification/scale180.cjs',cmd[0],cmd[2],cmd[3],out)
    g.say('non_ascii == 0 in all three advanced snapshots')
    import os
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.getenv('CHROMIUM_PATH'))
        page = browser.new_page()
        errors = []
        page.on('pageerror',lambda error:errors.append(str(error)))
        page.context.set_offline(True)
        page.goto(Path('studio/index.html').resolve().as_uri())
        page.wait_for_selector('#status.pass')
        for j,p in enumerate([GPU/'cluster.infra',GPU/'app.prof',GPU/'load.op']):
            page.click(f'[data-tab="{j}"]')
            page.fill('#code',p.read_text())
        page.click('#run')
        page.wait_for_selector('#scale-metrics:visible',timeout=5000)
        assert all(k in page.inner_text('#scale-metrics') for k in keys)
        page.goto((tmp/'pareto.html').resolve().as_uri())
        page.wait_for_selector('svg circle',timeout=5000)
        assert not errors,errors
        browser.close()


def audit(tmp):
    g.say('Gate 91 | autocrlf clone, fuzz safety, stale Git lock')
    check()
    dst = checkout(tmp/'second')
    g.run('cargo','test','--locked','-p','syssim-lang','--test','fuzz_safety')
    lock = dst/'.git/index.lock'
    lock.write_bytes(b'held')
    for cmd in [['pwsh','-NoProfile','-NonInteractive','-File','scripts/witness16.ps1'],
                ['bash','scripts/witness16.sh'],[sys.executable,'scripts/witness16.py']]:
        for phase in ['lock','score']:
            p = subprocess.run([*cmd,'kutt',phase],cwd=dst,capture_output=True,timeout=20)
            assert p.returncode!=0 and b'index.lock' in p.stderr and lock.read_bytes()==b'held'
            g.say(cmd[0],phase,'blocked before publishing, lock intact')


def release(tmp):
    g.say('Gate 92 | final 10M replay, release binary and source integrity')
    check()
    g.run(sys.executable,'verification/stream.py')
    def sha(b):
        return hashlib.sha256(b).hexdigest()
    hashes = {l[66:]:l[:64] for l in (DIST/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(DIST).as_posix():sha(p.read_bytes()) for p in DIST.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    for path in ['docs/MCP_SERVER.md','docs/SCALE_18.md','README.md','studio/index.html','docs/ACCURACY_REPORT.md','docs/CLI_REFERENCE.md']:
        assert hashes[path]==sha(Path(path).read_bytes())
    assert hashes['syssim']==sha(Path(g.sim).read_bytes())
    assert hashes['syssim.exe']==sha(Path('target/x86_64-pc-windows-gnu/release/syssim.exe').read_bytes())
    with ZipFile(DIST/'syssim.vsix') as z:
        assert json.loads(z.read('extension/package.json'))['version']=='2.2.0'
    dest = tmp/'inherited92.zip'
    g.package(dest,'SysSim v2.2.0 local candidate | hosted CI and public trials pending',15)
    with ZipFile(dest) as z:
        assert 'syssim/verify_v180.py' in z.namelist()
        assert not any(set(Path(n).parts)&{'.git','target','node_modules','__pycache__'} for n in z.namelist())
        for folder in FROZEN:
            for p in Path(folder).rglob('*'):
                if p.is_file():
                    assert z.read('syssim/'+p.as_posix())==p.read_bytes()
        for name,h in hashes.items():
            assert sha(z.read('syssim/'+DIST.as_posix()+'/'+name))==h
    g.say('92/92 local gates passed |',len(hashes),'of',len(hashes),'SHA256SUMS verified | non_ascii == 0 | hosted and live operator validation pending')


def gates(tmp):
    work = tmp/'scale180'
    work.mkdir()
    for gate in (gpu,hpa,pareto,cells,mcp,parity,audit):
        gate(work)
    release(work)
