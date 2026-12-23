"""Gates 49-58. Run via python3 verify_v15.py from the workspace."""
import json, re, sys, tomllib
from pathlib import Path
from zipfile import ZipFile
from scripts.audit141 import SPEC141, sha, g, v, stack

evidence=Path('docker-evidence')
infra=evidence/'stack.infra'
profile=evidence/'docker_calibrated.prof'
source=evidence/'docker_blind_report.json'
commitment='eeb238282d5da74ad6b403200e5e44ea4de255ca64b47301ca878ee87c9a1a4d'

def read(p):
    return json.loads(p.read_bytes())

def incidents(tmp):
    # Synthetic CLI tests only. Never publish these rows.
    op=tmp/'incident.op'
    op.write_text((stack/'blind.op').read_text().replace('450rps','480rps\n  chaos at 0s kill hot for 3s'))
    spike=tmp/'spike.op'
    spike.write_text((stack/'blind.op').read_text().replace('constant 450rps','spike 80rps 700rps hold 1s'))
    def lock(alias,model,scenario,event):
        folder=tmp/alias
        cmd=['external-test','lock',model,'--profile',profile,scenario,'--alias',alias,'--event-type',event,'--out',folder]
        g.cli(*cmd,want=1)
        g.cli(*cmd,'--consent-recorded')
        path=folder/'external_lock.json'
        assert sha(path)==(folder/'external_lock.json.sha256').read_text().strip()
        assert sha(path) in (folder/'WITNESS_POST.md').read_text()
        data=read(path)
        assert data['consent_recorded'] and data['protocol_sha256']==sha(Path('docs/EXTERNAL_SCORING_PROTOCOL.md'))
        assert data['model_files_sha256']==dict(infra=sha(model),op=sha(scenario),prof=sha(profile))
        g.cli(*cmd,'--consent-recorded',want=1)
        return path,data['prediction']
    def score(path,obs,reason,url='https://example.invalid/witness'):
        observed=tmp/'observations.json'
        observed.write_text(json.dumps(obs))
        out=tmp/'scores'
        log=out/'external_attempt_log.jsonl'
        prior=log.read_bytes() if log.exists() else b''
        row=g.cli('external-test','score','--lock',path,'--observed',observed,'--witness-url',url,'--out',out,want=int(reason!='PASS'))
        if reason=='INVALID':
            assert 'INVALID' in row and log.read_bytes().startswith(prior)
            assert json.loads(log.read_bytes().splitlines()[-1])['verdict']=='INVALID'
            return
        data=read(out/'external_report.json')
        assert data['verdict']==reason.split()[0] and reason in json.dumps(data)
        assert data['ledger_row'] in row and data['label'] in (out/'external_report.md').read_text()
        assert log.read_bytes().startswith(prior) and json.loads(log.read_bytes().splitlines()[-1])==data
        g.say(reason,data['gates'])
    path,p=lock('healthy',infra,stack/'blind.op','pool_saturation')
    assert p['error_bps']==0 and not p['p99_censored']
    score(path,p,'PASS')
    score(path,dict(p,p99_us=p['p99_us']*2),'FAIL (LATENCY)')
    score(path,dict(total_requests=100,error_bps=100),'FAIL (MISSED_OUTAGE)')
    for k in ['total_requests','ok_count','error_bps']:
        score(path,{x:y for x,y in p.items() if x!=k},'INCONCLUSIVE')
    for url in ['http://example.invalid','https://a b','https://a`b']:
        score(path,p,'INVALID',url)
    path.write_bytes(path.read_bytes()+b' ')
    score(path,p,'INVALID')
    storm,p=lock('storm',infra,spike,'retry_storm')
    score(storm,dict(p,recovered=not p['recovered']),'FAIL (WRONG_RECOVERY_REGIME)')
    score(storm,dict(p,recovered=None),'INCONCLUSIVE')
    observed=read(source)
    assert observed['lock_sha256']==commitment and observed['outcome']=='FAIL'
    results={}
    for discipline in ['fifo','random','lifo']:
        model=tmp/(discipline+'.infra')
        model.write_text(infra.read_text().replace('pool_max:',f'pool_discipline: {discipline} pool_max:'))
        path,p=lock(discipline,model,op,'cache_outage')
        results[discipline]=p
        assert p['p99_censored']
        if discipline=='fifo':
            for key in p.keys() & observed['prediction']['fault'].keys():
                assert p[key]==observed['prediction']['fault'][key]
            score(path,p,'PASS')
            score(path,dict(p,ok_p99_us=None),'INCONCLUSIVE')
            score(path,dict(p,ok_count=99,error_count=None),'INCONCLUSIVE')
            score(path,dict(total_requests=1000,error_bps=5000,ok_count=500),'FAIL (OUT_OF_BAND)')
        if discipline=='random':
            score(path,dict(error_bps=8000,total_requests=1000,ok_count=200),'FAIL (SEVERE_UNDERPREDICTION)')
    assert [p['ok_count'] for p in results.values()]==[368,866,905]
    (v/'retrospective_v15.json').write_text(json.dumps(dict(label='RETROSPECTIVE - NOT A BLIND PASS',original_lock=commitment,report_sha256=sha(source),seed=577,simulations=results),indent=2)+'\n')
    return op

def trace(tmp):
    from statistics import median
    events=v/'v15_fifo_trace.jsonl'
    report=read(source)
    out=tmp/'docker_replay.json'
    g.cli('blind-test',infra,'--profile',profile,stack/'blind.op','--target-url',report['prediction']['target'],
          '--score-from-lock',evidence/'blind_prediction_docker.lock.json','--rescore',source,
          '--trace-timeouts',events,'--json',out,'--md',tmp/'replay.md',want=1)
    check=read(out)
    assert check['source_sha256']==sha(source) and check['retrospective']
    for key in ('prediction','trials','scores','outcome','deadline_evidence'):
        assert check[key]==report[key]
    rows={}
    for raw in events.read_text().splitlines():
        event=json.loads(raw)
        if event['phase']!='fault':continue
        e=event['event']
        row=rows.setdefault((e['slot'],e['start_us']),{})
        assert e['attempt']==0 and e['event'] not in row
        row[e['event']]=e['at_us']
    assert len(rows)==1440
    held=[]
    expired=success=busy=waste=0
    for r in rows.values():
        assert ('deadline' in r)!=('success' in r)
        if 'enqueue' in r:assert ('acquire' in r)!=('queue_expired' in r)
        if 'acquire' in r:
            duration=r['release']-r['acquire']
            busy+=duration
            if 'deadline' in r:
                held.append(r['deadline']-r['acquire'])
                waste+=duration
        expired+='queue_expired' in r
        success+='success' in r
    assert (success,expired,len(held),median(held),busy,waste)==(368,266,806,2083,3014605,1801029)
    g.say('FIFO trace',sha(events),'successes',success,'queue expiries',expired,'doomed admissions',len(held),'median remaining us',median(held),'busy us',busy,'doomed us',waste)

def verify(tmp):
    g.say('Gate 49 | workspace and full Rust tests')
    packages=list(Path('crates').glob('*/Cargo.toml'))
    assert len(packages)==15 and all(tomllib.loads(f.read_text())['package']['version']=='1.5.1' for f in packages)
    tests=g.run('cargo','test','--workspace','--locked')
    assert all('test '+name+' ... ok' in tests for name in ['discipline15','compatibility15','bulkhead15','external::external_boundaries'])
    g.say('Gate 50 | historical bincode, default identity, parsing')
    for n,name in enumerate(['compatibility15','discipline15','bulkhead15'],50):
        if n>50:g.say('Gate',n,'|',name)
        g.run('cargo','test','--locked','-p','syssim-core','--test','physics15',name,'--','--nocapture')
    g.run('node','verification/physics15.cjs')
    g.say('Gate 53 | synthetic external scoring and evidence integrity')
    op=incidents(tmp)
    trace(tmp)
    g.say('Gate 54 | original Docker failure and passing negative control')
    assert sha(evidence/'blind_prediction_docker.lock.json')==commitment
    witness=(evidence/'WITNESS_POST.md').read_text()
    for f in ['blind_prediction_docker.lock.json','docker_calibrated.prof','stack.infra','low_cohorts.json','docker_prelock_probe.json','stack_config.json']:
        assert sha(evidence/f) in witness
    assert sha(source)=='196df8a60f71e110034f7b9ea32318dcc2c73d2280d00bf3d258a61b109c196a'
    for report,expected in [(source,True),(v/'blind_test_v14_pool2.json',False)]:
        dest=v/'docker_v15_drift' if expected else tmp/'negative'
        text=g.cli('explain-drift','--blind-report',report,'--infra',infra,'--profile',profile,'--md',dest.with_suffix('.md'),'--json',dest.with_suffix('.json'))
        assert ('POOL_DISCIPLINE_MISMATCH' in text)==expected
    g.say('Gate 55 | synthetic Docker lifecycle and parameter tampering')
    g.run(sys.executable,'verification/test_docker_audit.py','-v')
    g.say('Gate 56 | printable ASCII source and terminal output')
    src=''.join(p.read_text() for p in Path('crates/syssim-tui/src').glob('**/*.rs'))
    assert 'KeyEventKind::Press' in src and 'env!("CARGO_PKG_VERSION")' in src
    cap=tmp/'cap.infra'
    cap.write_text((tmp/'random.infra').read_text().replace('workers_per_replica: 40','workers_per_replica: 8 max_in_flight: 40'))
    frame=g.cli('tui',cap,'--profile',profile,op,'--snapshot','120x36')
    assert all(x in frame for x in ['SYSSIM v1.5.1','max_in_flight=40','pool_discipline=random','doomed_db_pct='])
    assert all(c=='\n' or ' '<=c<='~' for c in src+frame)
    g.say('non_ascii == 0')
    g.say('Gate 57 | independent 10M benchmark')
    results=g.run(sys.executable,v/'stream.py')
    trials=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',results)
    assert len(trials)==2 and all(float(t)<=3.5 and int(m)<=16384 for t,m in trials)
    g.say('Gate 58 | dual-platform bundle and clean archive')
    dist=Path('dist/syssim-v1.5.1')
    hashes={s[66:]:s[:64] for s in (dist/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes['docs/SCORING_SPEC_V14_1.md']==SPEC141==sha(Path('docs/SCORING_SPEC_V14_1.md'))
    assert hashes['syssim']==sha(Path(g.sim)) and hashes['syssim.exe']==sha(Path('target/x86_64-pc-windows-gnu/release/syssim.exe'))
    assert hashes=={p.relative_to(dist).as_posix():sha(p) for p in dist.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    g.say(len(hashes),'of',len(hashes),'verified',trials)
    dest=tmp/'inherited.zip'
    g.package(dest,'SysSim v1.5.1 | 58/58 verification gates passed | historical FAIL and INCONCLUSIVE preserved | Docker dry run only',15)
    with ZipFile(dest) as z:
        assert not any({'target','.git','__pycache__','node_modules'} & set(Path(f).parts) for f in z.namelist())
        assert 'syssim/docker-evidence/attempt_log.jsonl' in z.namelist()
