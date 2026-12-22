"""Local-only trials. Never replace a prior held-out result with a second attempt."""
import hashlib,json,os,sys,subprocess,shutil,urllib.request,yaml
from pathlib import Path
import verify_v04 as g
from verify_v11 import sha,stack,v
def read(path):return json.loads(path.read_bytes())
def experiment(fresh,tmp):
    kind='blind' if fresh else 'retrospective'
    suffix='v13_unseen' if fresh else 'v13_retro'
    name='blind_test_v13_unseen' if fresh else 'retrospective_v13'
    out=v/(name+'.json')
    md=v/(name+'.md')
    lock=v/('blind_prediction_'+suffix+'.lock.json')
    side=Path(str(lock)+'.sha256')
    fitted=v/('calibrated_'+suffix+'.prof')
    cfg=v/(suffix+'_config.json')
    infra=stack/('unseen_pool3.infra' if fresh else 'hard_with_timeout.infra')
    op=stack/('unseen.op' if fresh else 'blind.op')
    g.say('Gate 40 | First holdout or immutable evidence replay' if fresh else 'Gate 39 | Retrospective validation')
    if not out.exists():
        if lock.exists():raise RuntimeError('Found an incomplete experiment. Preserve its lock for investigation.')
        extra=['--pool-max','3','--acquire-timeout-ms','28','--db-work-us','6500','--req-timeout-ms','50'] if fresh else []
        proc=subprocess.Popen(['target/release/ref_server','--hard',*extra],stdout=subprocess.PIPE,text=True,env={**os.environ,'SYSSIM_WITNESS':str(side.resolve())})
        try:
            url=proc.stdout.readline().strip()
            assert url.startswith('http://127.0.0.1:')
            with urllib.request.urlopen(url+'/config',timeout=4) as response:cfg.write_bytes(response.read())
            c=read(cfg)
            assert [c[k] for k in ('pool_max','acquire_timeout_ms','db_work_us','request_timeout_ms')]==([3,28,6500,50] if fresh else [1,34,3000,50])
            g.say('Active configuration',c)
            common=['--target-url',url+'/api/order','--step-rps','25','--run-kind',kind]
            g.cli('blind-test',infra,'--profile',stack/'stack.prof',op,*common,'--low-rps','80,120,160','--high-rps','480','--max-rps','900','--lock-only','--lock-out',lock,'--calibrated-prof',fitted)
            commitment=sha(lock)
            assert commitment==side.read_text().strip() and sha(fitted)==read(lock)['profile_sha256']
            g.say('SHA-256 before holdouts',commitment)
            args=['blind-test',infra,'--profile',fitted,op,*common,'--fault-trigger-url',url+'/admin/kill-cache','--fault-restore-url',url+'/admin/restore-cache','--json',out,'--md',md]
            bad=tmp/'bad.lock'
            bad.write_bytes(lock.read_bytes()+b' ')
            Path(str(bad)+'.sha256').write_bytes(side.read_bytes())
            assert 'commitment changed' in g.cli(*args,'--score-from-lock',bad,want=2)
            cmd=[g.sim,*args,'--score-from-lock',lock,'--trials','10']
            g.say('$',*cmd)
            rc=subprocess.run(cmd,stdout=g.log,stderr=subprocess.STDOUT).returncode
            assert rc in (0,1) and rc==int(not read(out)['pass'])
            assert sha(lock)==commitment
            with urllib.request.urlopen(url+'/health',timeout=4) as r:assert r.read()==b'on'
        finally:
            proc.terminate()
            witness=proc.communicate(timeout=5)[0].strip()
            g.say('Server witness',witness)
        assert witness=='before holdout request 1081: '+commitment
        (v/(suffix+'.sha256')).write_text(''.join(sha(f)+'  '+f.name+'\n' for f in [lock,side,fitted,out,md,cfg,infra,op]))
    else:g.say('Rechecking existing experiment without new traffic',out)
    for line in (v/(suffix+'.sha256')).read_text().splitlines():
        h,f=line.split('  ')
        assert sha(stack/f if f in (infra.name,op.name) else v/f)==h
    data=read(out)
    p=data['prediction']
    assert p==read(lock) and sha(lock)==data['lock_sha256']==side.read_text().strip()
    assert data['run_kind']==kind and data['valid'] and data['verified'] and len(data['trials'])==10
    assert [l['rps'] for l in p['low']]==[80,120,160] and p['step_rps']==25
    assert all(t['fault']['rps']==480 and t['fault']['error_bps']>0 for t in data['trials'])
    assert 'ok_p99_us' in md.read_text()
    scores={(x['phase'],x['metric']):x for x in data['scores']}
    for phase in ('high','fault'):
        if data['deadline_evidence'][phase]['censored']['p99_us']:assert scores[phase,'p99_us']['status']=='CENSORED'
    g.say(md.read_text())
    if fresh:
        return data['pass'] and all(abs(t['max_sustainable_rps']-p['max_sustainable_rps'])<=25 for t in data['trials']) and all(scores[k,'ok_p99_us']['status']=='PASS' for k in ('high','fault'))
    assert md.read_text().startswith('# Retrospective validation (NOT A BLIND TEST)')
    err=scores['fault','error_bps']
    return read(Path('audit/rescore.json'))['deadline_evidence']['fault']['db_zombie_pct']>50 and p['fault']['db_zombie_pct']<10 and err['worst_case_delta_pp']<=10 and abs(err['median_delta_pp'])<=10

def complete(tmp):
    a=experiment(False,tmp)
    b=experiment(True,tmp)
    from scripts.report13 import finish
    finish(tmp,a,b)
