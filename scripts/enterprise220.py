"""Exercise the release CLI, stdio server, browser and release packaging offline."""
import json, os, re, shutil, subprocess, sys
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile
import yaml
from scripts.adoption210 import check,digest,DIST,FROZEN,g,SPEC

EX=Path('examples/enterprise')
MODELS=sorted(EX.glob('*.syssim'))
SPOT,FIX,GW=[EX/(x+'.syssim') for x in ('spot','protected','gateway')]
TRACE=Path('examples/incident_replay/incident.jsonl')

def report(tmp,src,want=0):
    path,out=tmp/'case.syssim',tmp/'result.json'
    path.write_text(src)
    out.unlink(missing_ok=True)
    g.cli('run',path,'--json',out,want=want)
    return json.loads(out.read_text())

def gateway(tmp):
    g.say('Gate 109 | Provider budgets, retry safety, caching and interactive reserve')
    s=GW.read_text()
    single=re.sub('.*name: backup.*\n','',s)
    for bad in [single,s.replace('full_jitter: true','full_jitter: false'),
                *[s.replace(k,'',1) for k in ('deadline_ms: 2500','rpm_limit: 6000','tpm_limit: 60000')]]:
        case=tmp/'bad.syssim'
        case.write_text(bad)
        assert 'P012' in g.cli('check',case,want=2)
    g.cli('check',GW)
    a=report(tmp,s)
    assert a==report(tmp,s) and a['requests']==330
    assert a['gateway_429_throttles']==a['gateway_fallback_routed']==284
    assert round(a['gateway_fallback_cost_surge_pct'],6)==258.181818
    b=report(tmp,s.replace('reserve_pct: 70','reserve_pct: 0'))
    c=report(tmp,s.replace('hit_rate: 0.0','hit_rate: 0.6'))
    d=report(tmp,s.replace('529_prob: 0.0','529_prob: 1.0',1))
    assert d['gateway_529_overloads']==28 and d['gateway_breaker_skips']==287
    assert report(tmp,single.replace('rpm_limit: 6000','rpm_limit: 3'))['gateway_deadline_aborts']>0
    assert report(tmp,single.replace('tpm_limit: 60000','tpm_limit: 200000').replace('reserve_pct: 70','reserve_pct: 0'))['gateway_retries']>0
    tokens=lambda r:sum(x['tokens'] for x in r['gateway_provider_breakdown'].values())
    assert (tokens(a),tokens(c),c['gateway_semantic_cache_hits'])==(330000,138000,192)
    costs=[round(x['gateway_monthly_usd'],2) for x in (a,c)]
    p99=[x['gateway_interactive_p99_ms'] for x in (b,a)]
    assert costs==[796573.44,311351.04] and p99==[895.487,248.063]
    g.say('P012 x5 | 330 calls, 284 throttles and fallbacks, +258.181818% | interactive p99 ms',p99,'| 192 hits, tokens 330000 -> 138000 USD/mo',costs,'| 28 overloads, 287 breaker skips')

def spot(tmp):
    g.say('Gate 110 | Spot reclaim and P013')
    assert 'P013' in g.cli('check',SPOT,want=2)
    g.cli('check',FIX)
    a,b=[report(tmp,p.read_text()) for p in (SPOT,FIX)]
    for k,x,y in [('spot_reclaims_total',10,10),('spot_evictions_simultaneous',10,0),('spot_blackout_ms',45000,0),('errors',900,0),('spot_monthly_savings_usd',175.18,70.07),('spot_effective_monthly_usd',75.07,180.18)]:
        assert (a[k],b[k])==(x,y)
        g.say(k,x,'->',y)
    assert b['spot_fallback_activations']==1
    assert [r['cost']['monthly_usd'] for r in (a,b)]==[580.81,686.93]
    assert report(tmp,FIX.read_text().replace('120000','30000'))['spot_blackout_ms']==20000
    assert report(tmp,FIX.read_text().replace('diversity: 1','diversity: 2'))['spot_reclaims_total']==5
    g.say('1 fallback | total USD/mo 580.81 -> 686.93 | short notice 20000 ms | diversified 5 reclaims')

def dora(tmp):
    g.say('Gate 111 | DORA paired simulation evidence')
    for model,want in [(FIX,0),(SPOT,1)]:
        out=tmp/('bank'+str(want))
        g.cli('dora-pack','--baseline',SPOT,'--remediated',model,'--out-dir',out,'--rto-target-ms',5000,'--rpo-target-writes',0,'--max-error-bps',10,want=want)
        m=out/'EVIDENCE_SHA256SUMS.txt'
        hashes={line[66:]:line[:64] for line in m.read_text().splitlines()}
        assert len(hashes)==5 and hashes=={p.name:digest(p) for p in out.iterdir() if p!=m}
        v=json.loads((out/'dora-evidence.json').read_text())
        assert v['CLOSED_LOOP_VERIFIED'] is (want==0) and v['created_utc']
        assert len(v['tests'])==3 and all(t['seed']==41 for t in v['tests'])
        for side,path in [('baseline',SPOT),('remediated',model)]:
            assert hashes[side+'.syssim']==v['models'][side]==digest(path)
        for suffix in ['html','md']:
            body=(out/('DORA_EVIDENCE_REPORT.'+suffix)).read_text()
            assert not re.search('https?://',body,re.I) and ('OPEN' if want else 'VERIFIED') in body
        if not want:
            assert 'P013' in str(v['policy']['resolved']) and not v['policy']['remediated']
            t=v['tests'][-1]
            assert [[t[s][k] for k in ['rto_ms','rpo_writes','error_bps']] for s in ('baseline','remediated')]==[[45001,0,2250],[0,0,0]]
            g.say('3 pairs, seed 41 | RTO 45001 -> 0 ms, RPO 0 -> 0 writes, errors 2250 -> 0 bps | P013 resolved, VERIFIED | 5/5 hashes, 0 URLs')

def counter(tmp):
    g.say('Gate 112 | Counterfactual trace, candidate order and format parity')
    def replay(trace,reverse=False):
        fixes=[('small',3),('medium',12),('large',24)]
        args=[]
        for name,n in fixes[::(-1 if reverse else 1)]:
            args+=['--candidate',f'{name}={EX}/checkout-{n}.syssim']
        md,out=tmp/'review.md',tmp/'review.json'
        g.cli('counterfactual','--trace',trace,'--base',EX/'checkout-1.syssim',*args,'--markdown-out',md,'--json-out',out)
        assert json.loads(out.read_text())['markdown']==md.read_text()
        return out.read_bytes(),md.read_bytes()
    pair=replay(TRACE)
    assert pair==replay(TRACE,True)
    v=json.loads(pair[0])
    assert v['requests']==40 and v['base']['errors']==32 and v['recommended_fix']=='medium'
    assert [(r['name'],r['errors_prevented_pct'],round(r['monthly_cost_delta_usd'],2)) for r in v['candidates']]==[('medium',100,275.29),('large',100,575.60),('small',31.25,50.06)]
    g.say(v['markdown'])
    csv,otel=tmp/'in.csv',tmp/'in.otlp'
    csv.write_text('timestamp_ms,endpoint\n100,/cart\n100,/cart\n100,/buy\n')
    spans=[dict(name='GET '+k,spanId=str(j+1),startTimeUnixNano='100000000',kind=2) for j,k in enumerate(['/cart','/cart','/buy'])]
    otel.write_text(json.dumps(dict(resourceSpans=[dict(scopeSpans=[dict(spans=spans)])])))
    assert replay(csv)[1]==replay(otel)[1]

def protocol(tmp):
    g.say('Gate 113 | Eleven MCP tools over stdio')
    root=tmp/'server'
    root.mkdir()
    for path in [*MODELS,TRACE]:
        shutil.copy(path,root)
    outside=shutil.copy(FIX,tmp/'outside')
    (root/'link').symlink_to(outside)
    q=[]
    def send(method,**params):
        q.append(json.dumps(dict(jsonrpc='2.0',method=method,id=len(q),params=params)))
    def bank(path):
        send('tools/call',name='syssim_dora_pack',arguments=dict(baseline=SPOT.name,remediated=path))
    def fix(path,**extra):
        send('tools/call',name='syssim_counterfactual',arguments=dict(trace=TRACE.name,base='checkout-1.syssim',candidates=dict(medium=path,large='checkout-24.syssim'),**extra))
    send('initialize')
    send('tools/list')
    bank(FIX.name)
    fix('checkout-12.syssim')
    for escape in ('../outside','link',str(outside)):
        bank(escape)
        fix(escape)
    fix('checkout-12.syssim',budget=1)
    proc=subprocess.run([g.sim,'mcp','--workspace',root],capture_output=True,text=True,input='\n'.join(q)+'\n',timeout=15,check=True)
    r=[json.loads(line)['result'] for line in proc.stdout.splitlines()]
    assert len(r)==len(q) and len(r[1]['tools'])==11
    assert r[2].get('structuredContent',{}).get('CLOSED_LOOP_VERIFIED'),r[2]
    assert r[3].get('structuredContent',{}).get('recommended_fix')=='medium',r[3]
    for i,x in enumerate(r[4:]):
        assert x['isError'] and ('workspace' if i<6 else 'budget') in x['content'][0]['text'],x
    g.say('11 tools, 2 successful calls, 6 escapes and 1 excess budget rejected')

def browser(html):
    from playwright.sync_api import sync_playwright
    assert not re.search(r'https?://|fetch\s*\(|<script[^>]+src=|<link[^>]+href="(?!data:)',html.read_text(),re.I)
    with sync_playwright() as pw:
        b=pw.chromium.launch(executable_path=os.getenv('CHROMIUM_PATH'))
        page=b.new_page(viewport={'width':1440,'height':960})
        errors=[]
        page.on('pageerror',lambda e: errors.append(str(e)))
        page.on('request',lambda r: errors.append(r.url) if r.url.startswith(('http:','https:')) else None)
        page.context.set_offline(True)
        page.goto(html.resolve().as_uri())
        page.click('#labOpen')
        def read():
            page.wait_for_selector('#labRead[data-result]',timeout=15000)
            return json.loads(page.get_attribute('#labRead','data-result'))
        read()
        assert page.locator('#labFaults button').count()==7
        results=[]
        for name,key,metric,n in [('LLM Gateway 429 Storm','gateway','gateway_429_throttles',284),('Spot Reclaim Wave','spot','spot_blackout_ms',45000)]:
            page.get_by_role('button',name=name).click()
            v=read()
            assert v[key][metric]==n
            page.reload()
            assert read()==v
            results.append(v)
        assert not errors,errors
        b.close()
        return results

def studio(tmp):
    g.say('Gate 114 | Seven offline WASM chaos modes')
    html=Path('studio/index.html')
    browser(html)
    assert digest(html)==digest(DIST/html)
    g.say('7 buttons, 2 reloads, 284 throttles, 45000 ms blackout, 0 external URLs, Studio SHA-256',digest(html))

def surfaces(tmp):
    g.say('Gate 115 | Windows workflow commands, cost signs and release guardrails')
    stage=tmp/'release'
    package=stage/'package'
    package.mkdir(parents=True)
    for name in ['syssim.exe','LICENSE','README.md']:
        shutil.copy(DIST/name,package)
    lines=Path('.github/workflows/release.yml').read_text().splitlines()
    def command(fragment):
        line,=[x.strip() for x in lines if fragment in x]
        return line
    archive=stage/'syssim-windows-x86_64.zip'
    cmd=command('python -m zipfile -c').replace('$'+'{{ matrix.asset }}',archive.name)
    subprocess.run(['bash','-euc',cmd],cwd=stage,check=True)
    with ZipFile(archive) as z:
        assert sorted(z.namelist())==['LICENSE','README.md','syssim.exe'] and z.testzip() is None
        assert z.read('syssim.exe')==(DIST/'syssim.exe').read_bytes()
    winget=Path('packaging/winget/salione898909.SysSim.yaml')
    (tmp/winget.parent).mkdir(parents=True)
    shutil.copy(winget,tmp/winget)
    cmds=[command('digest=$(sha256sum syssim-windows'),command('sed "s/InstallerSha256:')]
    subprocess.run(['bash','-euc','\n'.join(cmds)],cwd=stage,check=True)
    for file,source in [(stage/winget.name,archive),(DIST/winget,DIST/archive.name)]:
        assert yaml.safe_load(file.read_text())['Installers'][0]['InstallerSha256']==digest(source).upper()
    for p in [GW,SPOT,FIX,*sorted(Path('examples/blueprints').glob('*.syssim'))]:
        fail=p.name.startswith('02_')
        r=report(tmp,p.read_text(),int(fail))
        if fail:
            assert r['p99_us']>5000
        assert not re.search(r'-0\.0(?:\s*[,}\]]|$)',json.dumps(r['cost']))
    with ZipFile(DIST/'syssim.vsix') as z:
        assert json.loads(z.read('extension/package.json'))['version']=='2.2.0'
    assert all(p.read_bytes().isascii() for p in Path('crates/syssim-tui').rglob('*.rs'))
    assert 'python verify_v220.py' in Path('.github/workflows/ci.yml').read_text()
    metadata=json.loads(g.run('cargo','metadata','--locked','--no-deps','--format-version','1'))
    assert len(metadata['packages'])==15 and all(x['version']=='2.2.0' and x['homepage'] is None for x in metadata['packages'])
    check()
    assert len(FROZEN)==5
    g.say('Windows ZIP flat, uppercase winget SHA',digest(archive).upper(),'| 8 cost reports, 0 negative zero | VSIX 2.2.0 | TUI non_ascii == 0 | 15 crates, 0 homepage fields | 5 witnesses, scoring spec',SPEC)

def package(tmp):
    g.say('Gate 116 | Final 10M replay, peak RSS, distribution parity and ZIP integrity')
    stream=g.run(sys.executable,'verification/stream.py')
    metrics=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',stream)
    assert len(metrics)==2 and '10M replay byte-identical' in stream
    assert all(float(t)<3.5 and int(rss)<=16384 for t,rss in metrics)
    hashes={line[66:]:line[:64] for line in (DIST/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(DIST).as_posix():digest(p) for p in DIST.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    for f in ['studio/index.html','action.yml','docs/ENTERPRISE_22.md',*MODELS]:
        assert hashes[str(f)]==digest(Path(f))
    g.say('10M trial seconds and peak KiB',metrics,'byte-identical |',len(hashes),'checksums, 0 mismatches')
    dest=g.root.parent/'syssim-v2.2.0.zip'
    def validate(file):
        with ZipFile(file) as z:
            assert z.testzip() is None and len(z.namelist())==len(set(z.namelist()))
            assert not any(set(Path(p).parts)&{'.git','target','node_modules','__pycache__','.pytest_cache'} for p in z.namelist())
            for k,h in hashes.items():
                assert sha256(z.read('syssim/'+DIST.as_posix()+'/'+k)).hexdigest()==h
            for f in ['verify_v220.py','scripts/enterprise220.py','.github/workflows/ci.yml','action.yml',*MODELS]:
                assert z.read('syssim/'+str(f))==Path(f).read_bytes()
            return len(z.namelist())
    staging=tmp/'preflight.zip'
    g.package(staging,'ZIP preflight | local only',15)
    g.say('ZIP preflight entries',validate(staging),'CRC OK, 0 forbidden entries')
    g.package(dest,'116/116 local gates passed | 116/116 PASS | hosted CI and live trials pending',15)
    g.say('Final CRC OK | entries',validate(dest),'| SHA-256',digest(dest))

def enterprise(tmp):
    work=tmp/'enterprise220'
    work.mkdir()
    for gate in [gateway,spot,dora,counter,protocol,studio,surfaces,package]:
        gate(work)
