"""Independently check error margins and substitutions from the original trials."""
from statistics import median
import math
from scripts.matrix14 import read,v,g

def verify(name):
    data=read(v/f'blind_test_v14_{name}.json')
    scores={(s['phase'],s['metric']):s for s in data['scores']}
    trials=data['trials']
    pred=data['prediction']
    for phase in ('high','fault'):
        p=pred[phase]
        errors=[t[phase]['error_bps'] for t in trials]
        def margin(x):
            limit=100 if not x else min(1000,max(200,math.floor(x/2+.5)))
            return limit-abs(p['error_bps']-x)
        missed=p['error_bps']==0 and max(errors)>=100
        row=scores[phase,'error_bps']
        assert row['gate']['missed']==missed
        assert row['gate']['margin']==margin(median(errors))
        assert row['gate']['worst']==min(map(margin,errors))
        ok=not missed and min(map(margin,[*errors,median(errors)]))>=0
        assert (row['status']=='PASS')==ok
        rank=data['deadline_evidence'][phase]['p99_us']
        below=rank['below_bucket']
        pinned=below<rank['rank']<=below+rank['deadline_in_bucket']
        assert pinned==(scores[phase,'p99_us']['status']=='CENSORED')
        minimum=min(p['ok_count'],*(t[phase]['ok_count'] for t in trials))
        for metric in ['p99_us','ok_p99_us']:
            if metric=='p99_us' and pinned:continue
            if metric=='ok_p99_us' and minimum<50:
                assert scores[phase,metric]['status']=='INSUFFICIENT_OK'
                continue
            vals=[t[phase][metric] for t in trials]
            def within(x,pct):return 100*abs(p[metric]-x)<=pct*max(1,x)
            valid=within(median(vals),25) and all(within(x,35) for x in vals)
            assert valid==(scores[phase,metric]['status']=='PASS')
        if phase=='fault':
            assert data['fault_via_ok']==(minimum>=100 and pinned and ok and scores[phase,'ok_p99_us']['status']=='PASS')
        if data['pass']:
            assert ok and (not pinned or (phase=='fault' and data['fault_via_ok']))
    if data['pass']:
        assert all(abs(t['max_sustainable_rps']-pred['max_sustainable_rps'])<=25 for t in trials)
    g.say(name,'independent arithmetic and censor checks verified',data['outcome'])

def release_replay(tmp):
    """Prove the distributed executables still reproduce all predictions after packaging changes."""
    import os,re,sys
    from pathlib import Path
    from verify_v11 import sha
    from verify_v13 import archived
    from scripts.trace13 import replay
    from scripts.matrix14 import matrix
    g.say('Final compatibility checks | omitted and explicit zero, release binaries, offline replays')
    g.run('cargo','fmt','--all','--check')
    g.run('cargo','clippy','--workspace','--all-targets','--locked','--','-D','warnings')
    tests=g.run('cargo','test','--locked','--workspace',env={'RUSTFLAGS':'-D warnings'})
    n=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',tests)))
    g.say(n,'tests passed')
    assert n>=102
    g.run('cargo','build','--locked','--release','-p','syssim-cli','-p','syssim-live')
    g.run('cargo','build','--locked','--release','--target','x86_64-pc-windows-gnu','-p','syssim-cli')
    g.run('sh','studio/build.sh')
    from verify_v07 import regional
    g.cli('run',*regional,'--json',v/'regional.json')
    g.run('node','verification/regional.cjs')
    g.run(sys.executable,v/'stream.py')
    assert sha(v/'ten-million.json')=='82e036796a216e496f91a60c24ad46a07b6f2ffb2b0daf3063fec6b070ae0e6a'
    g.say('10M zero-overhead report equals the original v1.3 report byte for byte')
    folder=tmp/'release-check'
    folder.mkdir()
    archived(folder)
    replay(folder,False)
    replay(folder,True)
    assert all((v/('v14_'+name+'.sha256')).exists() for name in ['pool2','redis_timeout'])
    return matrix(folder)
