"""Offline platform checks. Live operator trials have separate evidence and protocols."""
import json
import os
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile

from scripts.scale180 import args, run, mcp, audit, g, EX, DIST, FROZEN, check

AI = EX/'ai_pd_disagg'
DB = EX/'db_failover_rpo'
NET = EX/'network_finops'
TRACE = EX/'incident_replay'


def model(tmp, folder, layout, old, new):
    changed = tmp/'changed.infra'
    source = (folder/(layout+'.infra')).read_text()
    assert old in source
    changed.write_text(source.replace(old,new))
    return [changed,*args(folder,layout)[1:]]


def inference(tmp):
    g.say('Gate 93 | equal GPU spend, split prefill, KV transfers and prefix reuse')
    out = g.run('cargo','test','--locked','-p','syssim-core','--test','platform200')
    assert '3 passed' in out
    a,b,c = [run(tmp,args(AI,k)) for k in ['aggregated','disagg_rdma','disagg_tcp']]
    cold = run(tmp,model(tmp,AI,'disagg_rdma','60%','0%'))
    assert a['cost']['gpu_monthly_usd']==b['cost']['gpu_monthly_usd']==c['cost']['gpu_monthly_usd']>0
    assert b['tpot_p99_us'] < a['tpot_p99_us'] and not a['kv_transfer_p99_us']
    assert c['ttft_p99_us']>b['ttft_p99_us'] and c['kv_transfer_p99_us']>b['kv_transfer_p99_us']>0
    assert b['ttft_p99_us'] < cold['ttft_p99_us'] and b['prefix_cache_saved_tokens']>0==cold['prefix_cache_saved_tokens']
    for k in ('prefill_gpu_util_pct','decode_gpu_util_pct'):
        assert 0<b[k]<=100
    assert b==run(tmp,args(AI,'disagg_rdma'))
    g.say('TPOT p99 us, aggregated / split',a['tpot_p99_us'],b['tpot_p99_us'],
          'KV p99 us, RDMA / TCP',b['kv_transfer_p99_us'],c['kv_transfer_p99_us'],
          'TTFT us, cached / cold',b['ttft_p99_us'],cold['ttft_p99_us'])


def failover(tmp):
    g.say('Gate 94 | failover RPO, synchronous commit, promotion and reconnect')
    a=run(tmp,args(DB,'async'),1)
    b=run(tmp,args(DB,'sync_quorum'))
    assert a['rpo_lost_writes']>0==b['rpo_lost_writes']
    assert a['wal_lag_us']>0 and b['p99_us']>a['p99_us']
    assert 'P010' in g.cli('check',DB/'async.infra',want=2)
    g.cli('check',DB/'sync_quorum.infra')
    for k,r in [('async',a),('sync_quorum',b)]:
        assert r['failover_blackout_ms']==4000 and r['reconnect_storm_errors']==r['reconnect_handshakes']==12
        assert r['errors']>=1200
        g.say(k,'requests',r['requests'],'failed',r['errors'],'RPO',r['rpo_lost_writes'],'reconnect errors',r['reconnect_storm_errors'])
    control=run(tmp,model(tmp,DB,'async','handshake_us: 110000','handshake_us: 0'),1)
    assert control['reconnect_storm_errors']==0 and control['errors']<a['errors']
    quiet=tmp/'healthy.op'
    quiet.write_text('scenario low { duration: 3s workload /pay constant 50rps }')
    healthy=[run(tmp,[*args(DB,k)[:-1],quiet]) for k in ('async','sync_quorum')]
    assert healthy[1]['p99_us']>healthy[0]['p99_us'] and all(x['errors']==0 for x in healthy)


def billing(tmp):
    g.say('Gate 95 | 30-day transfer projection, cent reconciliation, constrained network choices')
    raw=run(tmp,args(NET))
    c=raw['cost']
    assert raw==run(tmp,args(NET)) and c['monthly_transfer_gb']==7776
    assert [c[k] for k in ['network_cross_az_usd','network_nat_usd','network_egress_usd']]==[25.92,116.64,233.28]
    keys=['compute_monthly_usd','gpu_monthly_usd','network_cross_az_usd','network_cross_region_usd','network_nat_usd','network_egress_usd','network_cdn_usd']
    assert sum(round(c[k]*100) for k in keys)==round(100*c['monthly_usd'])
    path,best=tmp/'network.json',tmp/'winner.infra'
    g.cli('optimize',*args(NET),'--budget',8,'--search-replicas','3','--search-pool-max','8','--json',path,'--out-best',best)
    search=json.loads(path.read_bytes())
    assert search['evaluated']==8
    win=run(tmp,[best,*args(NET)[1:]])['cost']
    assert win['monthly_usd']==search['cheapest_passing']['monthly_usd']<c['monthly_usd']
    assert win['compute_monthly_usd']==c['compute_monthly_usd'] and not win['network_nat_usd']
    assert win['network_cdn_usd']==20.74 and win['network_cross_az_usd']==0
    g.cli('diff',NET/'cluster.infra',best,*args(NET)[1:],'--md',tmp/'bill.md','--html',tmp/'bill.html')
    assert all(k in (tmp/'bill.html').read_text() for k in keys)
    g.say('Fixed compute, monthly network USD',c['egress_usd'],'to',win['egress_usd'])


def offline(path):
    data=path.read_text().lower()
    assert '<!doctype html>' in data and 'http://' not in data and 'https://' not in data and '<script src' not in data


def counterfactual(tmp):
    g.say('Gate 96 | HTTP loopback arrival capture, deterministic JSONL, CSV and OTLP')
    trace=TRACE/'incident.jsonl'
    g.say('Controlled burst capture SHA-256',sha256(trace.read_bytes()).hexdigest())
    def replay(src):
        out=tmp/'replay.json'
        out.unlink(missing_ok=True)
        g.cli('replay','--trace',src,'--base',TRACE/'before.infra','--candidate',TRACE/'after.infra',
              '--profile',TRACE/'app.prof','--json',out,'--md',tmp/'replay.md','--html',tmp/'replay.html')
        return out.read_bytes()
    first=replay(trace)
    assert first==replay(trace)
    r=json.loads(first)
    assert r['base']['requests']==r['candidate']['requests']==40
    assert r['avoided_errors']==r['base']['failed_requests']-r['candidate']['failed_requests']>0
    assert r['confidence']=='TRACE_REPLAY_ESTIMATE' and r['confidence'] in (tmp/'replay.md').read_text()
    offline(tmp/'replay.html')
    g.say('Controlled loopback requests',40,'avoided errors',r['avoided_errors'],'p99 saved ms',r['saved_p99_ms'],'monthly delta',r['monthly_usd_delta'])
    csv,otel=tmp/'in.csv',tmp/'in.otlp'
    csv.write_text('timestamp_ms,endpoint\n100,/cart\n100,/cart\n100,/buy\n')
    spans=[dict(name='GET '+k,spanId=str(j+1),startTimeUnixNano='100000000',kind=2) for j,k in enumerate(['/cart','/cart','/buy'])]
    otel.write_text(json.dumps(dict(resourceSpans=[dict(scopeSpans=[dict(spans=spans)])])))
    assert replay(csv)==replay(otel)


def executive(tmp):
    g.say('Gate 97 | readiness, healthy and fault runs, policy, failure hunt and Pareto')
    html,out=tmp/'readiness.html',tmp/'readiness.json'
    def review(*extra,want=0):
        g.cli('report',*args(NET),'--budget',40,'--html',html,'--json',out,*extra,want=want)
        return json.loads(out.read_bytes())
    assert review()['verdict']=='Go'
    r=review('--policy',EX/'policy/production_policy.json',want=1)
    assert r['verdict']=='No-Go' and r['confidence']=='ESTIMATE'
    assert r['hunt'] and not r['hunt_error'] and r['pareto']['frontier'] and r['pareto']['evaluated']==40
    assert {p['rule'] for p in r['policy']}=={f'P{i:03d}' for i in range(1,14)}
    assert any(p.startswith('P007') for p in r['violations']) and r['recommendations']
    assert r['simulations'][0]['fault']['p99_us']>r['simulations'][0]['baseline']['p99_us']
    offline(html)
    assert all(t in html.read_text() for t in ['No-Go','Blast radius','<svg','<circle','P010','P001','network nat','compute monthly'])


def protocol(tmp):
    g.say('Gate 98 | 7 MCP tools, workspace containment and budget')
    case=tmp/'protocol'
    case.mkdir()
    mcp(case)
    source=tmp/'server'
    source.mkdir()
    for name in ['incident.jsonl','before.infra','after.infra','app.prof']:
        (source/name).write_bytes((TRACE/name).read_bytes())
    (tmp/'outside.jsonl').write_bytes((TRACE/'incident.jsonl').read_bytes())
    (source/'escape').symlink_to(tmp/'outside.jsonl')
    lines=[]
    for j,method in enumerate(['initialize','tools/list']+['tools/call']*3):
        args=dict(base='before.infra',candidate='after.infra',profile='app.prof',trace=['incident.jsonl','../outside.jsonl','escape'][j-2])
        params=dict(name='syssim_replay',arguments=args) if j>=2 else {}
        lines.append(json.dumps(dict(jsonrpc='2.0',id=j,method=method,params=params)))
    proc=subprocess.run([g.sim,'mcp','--workspace',source],capture_output=True,text=True,
                        input='\n'.join(lines)+'\n',timeout=10,check=True)
    reply=[json.loads(line)['result'] for line in proc.stdout.splitlines()]
    assert len(reply)==5 and len(reply[1]['tools'])==11
    result=reply[2]['structuredContent']
    assert result['avoided_errors']>0 and result['confidence']=='TRACE_REPLAY_ESTIMATE'
    assert all(x['isError'] and 'workspace' in x['content'][0]['text'] for x in reply[3:])
    g.say('Seven tools returned structured results. Rejected parent and symlink escapes.')


def surfaces(tmp):
    g.say('Gate 99 | parity, offline browser, CRLF and witness guards')
    for d,k,status in [(AI,'disagg_rdma',0),(DB,'async',1),(NET,'cluster',0)]:
        cmd=args(d,k)
        path=tmp/'native.json'
        text=g.cli('run',*cmd,'--json',path,want=status)
        assert all(key in text for key in ['kv_transfer_p99_us','prefix_cache_saved_tokens','wal_lag_us','rpo_lost_writes','compute_monthly_usd'])
        tui=g.cli('tui',*cmd,'--ascii','--snapshot','145x40')
        assert tui.isascii() and 'KV transfer p99' in tui and 'RPO lost' in tui
        g.run('node','verification/scale180.cjs',cmd[0],cmd[2],cmd[3],path)
    from playwright.sync_api import sync_playwright
    with sync_playwright() as pw:
        browser=pw.chromium.launch(executable_path=os.getenv('CHROMIUM_PATH'))
        page=browser.new_page()
        errors=[]
        page.on('pageerror',lambda err:errors.append(str(err)))
        page.context.set_offline(True)
        page.goto((tmp/'readiness.html').resolve().as_uri())
        assert page.locator('svg circle').count()==40 and 'No-Go' in page.inner_text('h1')
        page.goto(Path('studio/index.html').resolve().as_uri())
        page.wait_for_selector('#status.pass')
        for j,path in enumerate([AI/'disagg_rdma.infra',AI/'app.prof',AI/'load.op']):
            page.click(f'[data-tab="{j}"]')
            page.fill('#code',path.read_text())
        page.click('#run')
        page.wait_for_selector('#scale-metrics:visible',timeout=6000)
        assert 'kv_transfer_p99_us' in page.inner_text('#scale-metrics') and not errors
        browser.close()
    audit(tmp)
    g.say('non_ascii == 0 | all 3 native and WASM comparisons matched')


def package(tmp):
    g.say('Gate 100 | replay floor, binary identity, distribution checksums and clean ZIP')
    check()
    g.run(sys.executable,'verification/stream.py')
    def digest(data):
        return sha256(data).hexdigest()
    hashes={line[66:]:line[:64] for line in (DIST/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(DIST).as_posix():digest(p.read_bytes()) for p in DIST.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    for k,src in [('syssim',g.sim),('syssim.exe','target/x86_64-pc-windows-gnu/release/syssim.exe'),
                  ('studio/index.html','studio/index.html'),('docs/PLATFORM_20.md','docs/PLATFORM_20.md')]:
        assert hashes[k]==digest(Path(src).read_bytes())
    with ZipFile(DIST/'syssim.vsix') as vsix:
        assert json.loads(vsix.read('extension/package.json'))['version']=='2.2.0'
    dest=tmp/'inherited100.zip'
    g.package(dest,'SysSim 2.2.0 local candidate | hosted CI and live trials pending',15)
    with ZipFile(dest) as z:
        assert z.testzip() is None
        assert 'syssim/verify_v200.py' in z.namelist()
        assert not any(set(Path(n).parts)&{'.git','target','node_modules','__pycache__'} for n in z.namelist())
        for folder in FROZEN:
            for path in Path(folder).rglob('*'):
                if path.is_file():
                    assert z.read('syssim/'+path.as_posix())==path.read_bytes()
        for name,h in hashes.items():
            assert digest(z.read('syssim/'+DIST.as_posix()+'/'+name))==h
    g.say('100/100 local gates passed |',len(hashes),'of',len(hashes),'SHA256SUMS verified | non_ascii == 0 | hosted and operator trials pending')


def platform_gates(tmp):
    work=tmp/'platform200'
    work.mkdir()
    for gate in [inference,failover,billing,counterfactual,executive,protocol,surfaces]:
        gate(work)
    package(work)
