"""One lock per fixture. Replays never refit, rerun, or replace observations."""
import json,os,statistics,subprocess,time,urllib.request
from pathlib import Path
from verify_v11 import g,v,sha,stack
spec=Path('docs/SCORING_SPEC_V14.md')
op=stack/'v14.op'
def read(path):return json.loads(path.read_bytes())
def save(path,obj):path.write_text(json.dumps(obj,indent=2)+'\n')
def get(url,post=False):
    with urllib.request.urlopen(url,data=b'' if post else None,timeout=4) as response:
        return response.read()
def probe(url,path):
    rows=[]
    try:
        assert get(url+'/admin/kill-cache',True)==b'off'
        for i in range(5):
            start=time.monotonic()
            assert get(url+'/api/order')==b'off'
            rows.append(round((time.monotonic()-start)*1e6))
            time.sleep(max(0,1-(time.monotonic()-start)))
    finally:
        assert get(url+'/admin/restore-cache',True)==b'on'
    save(path,dict(rps=1,stopped_http_us=rows,median_us=statistics.median(rows),configured_penalty_us=10000))
    g.say('Pre-lock, stopped-cache end-to-end probe',read(path))
    assert min(rows)>=26000

def experiment(tmp,name,acquire,work,delay):
    infra=stack/f'v14_unseen_{name}.infra'
    prefix='v14_'+name
    lock=v/f'blind_prediction_{prefix}.lock.json'
    side=Path(str(lock)+'.sha256')
    prof=v/f'calibrated_{prefix}.prof'
    cfg=v/f'{prefix}_config.json'
    out=v/f'blind_test_{prefix}.json'
    md=out.with_suffix('.md')
    manifest=v/f'{prefix}.sha256'
    probe_file=v/'v14_redis_timeout_probe.json'
    witness=v/f'{prefix}_witness.txt'
    paths=[infra,op,lock,side,prof,cfg,out,md,witness,spec]+([probe_file] if delay else [])
    def hashes():return ''.join(sha(f)+'  '+str(f)+'\n' for f in paths)
    options=['--scoring-profile','v14','--step-rps','25','--low-rps','80,120,160','--high-rps','480','--max-rps','900']
    g.say('Gate 44 | Redis offline timeout' if delay else 'Gate 43 | Heavy saturation',name,'spec',sha(spec))
    if not manifest.exists():
        if any(p.exists() for p in [lock,side,out,md,prof,witness]):raise RuntimeError('Partial evidence exists. Preserve original files.')
        before=1080+(5 if delay else 0)
        server=subprocess.Popen(['target/release/ref_server','--hard','--pool-max','2','--acquire-timeout-ms',str(acquire),'--db-work-us',str(work),'--ledger-sleep-us','0','--req-timeout-ms','50','--cache-fail-ms',str(delay)],env={**os.environ,'SYSSIM_WITNESS':str(side.resolve()),'SYSSIM_WITNESS_AT':str(before)},stdout=subprocess.PIPE,text=True)
        try:
            url=server.stdout.readline().strip()
            assert url.startswith('http://127.0.0.1:')
            cfg.write_bytes(get(url+'/config'))
            c=read(cfg)
            assert c==dict(hard=True,storm=False,pool_max=2,acquire_timeout_ms=acquire,db_work_us=work,request_timeout_ms=50,ledger_sleep_us=0,cache_fail_ms=delay,enforce_request_deadline=True)
            if delay:probe(url,probe_file)
            target=['--target-url',url+'/api/order']
            g.cli('blind-test',infra,'--profile',stack/'stack.prof',op,*target,*options,'--lock-only','--lock-out',lock,'--calibrated-prof',prof)
            commitment=sha(lock)
            g.say('Before holdout',commitment,read(cfg))
            assert commitment==side.read_text().strip() and read(lock)['scoring_policy']['spec_sha256']==sha(spec)
            cmd=[g.sim,'blind-test',infra,'--profile',prof,op,*target,*options,'--score-from-lock',lock,'--trials','10','--fault-trigger-url',url+'/admin/kill-cache','--fault-restore-url',url+'/admin/restore-cache','--json',out,'--md',md]
            g.say('$',*cmd)
            rc=subprocess.run(cmd,stdout=g.log,stderr=g.log).returncode
            assert rc in (0,1) and rc==int(not read(out)['pass'])
            assert get(url+'/health')==b'on' and sha(lock)==commitment
        finally:
            server.terminate()
            seen=server.communicate(timeout=5)[0].strip()
            witness.write_text(seen+'\n')
            g.say('Server witness',seen)
        assert seen==f'before holdout request {before+1}: '+commitment
        manifest.write_text(hashes())
    assert hashes()==manifest.read_text()
    data=read(out)
    pred=read(lock)
    assert pred==data['prediction'] and data['lock_sha256']==sha(lock)==side.read_text().strip()
    assert pred['profile_sha256']==sha(prof) and pred['scoring_policy']['spec_sha256']==sha(spec)
    assert data['run_kind']=='blind' and data['scoring_profile']=='v14' and data['verified']
    assert len(data['trials'])==10 and [r['rps'] for r in pred['low']]==[80,120,160]
    assert pred['step_rps']==25 and all(t['fault']['rps']==480 for t in data['trials'])
    assert (pred['fault']['cache_offline_overhead_us']>0)==bool(delay)
    check=tmp/(prefix+'.json')
    g.cli('blind-test',infra,'--profile',prof,op,*options,'--target-url',pred['target'],'--score-from-lock',lock,'--rescore',out,'--json',check,'--md',check.with_suffix('.md'),want=int(not data['pass']))
    for k in ('trials','scores','outcome','deadline_evidence','fault_via_ok'):assert data[k]==read(check)[k]
    g.say(md.read_text())
    if not delay:return data['pass']
    return ablate(data,infra,prof,options,tmp) and data['pass']

def ablate(data,infra,prof,options,tmp):
    """No HTTP traffic. Reuse saved low cohorts and exactly the original ten observations."""
    pred=data['prediction']
    zero=tmp/'ablation14.infra'
    zero.write_text(infra.read_text().replace(' offline_latency: 10ms',''))
    low=tmp/'ablation14_low.json'
    save(low,pred['low'])
    fit=tmp/'ablation14.prof'
    lock=tmp/'ablation14_model.json'
    g.cli('blind-test',zero,'--profile',stack/'stack.prof',op,*options,'--target-url',pred['target'],'--legacy-serial-db','--from-low',low,'--calibrated-prof',fit,'--lock-only','--run-kind','retrospective','--lock-out',lock)
    assert sha(fit)==sha(prof)
    simulated=read(lock)
    observed=statistics.median(t['fault']['error_bps'] for t in data['trials'])
    predicted=simulated['fault']['error_bps']
    report=tmp/'ablation14.json'
    save(report,dict(run_kind='retrospective ablation only',prediction=simulated,trials=data['trials'],observed_median_bps=observed,delta_bps=predicted-observed))
    text=g.cli('explain-drift','--blind-report',report,'--infra',zero,'--profile',fit,'--md',tmp/'ablation14.md','--json',tmp/'ablation14_diagnosis.json')
    g.say('Retrospective ablation | error bps',predicted,observed,text)
    return 'CACHE_OFFLINE_TIMEOUT_DRIFT' in text and predicted<observed

def matrix(tmp):
    return [experiment(tmp,'pool2',24,5800,0),experiment(tmp,'redis_timeout',22,5000,10)]
