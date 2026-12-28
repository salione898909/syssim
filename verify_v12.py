"""Rebuild and verify the 15-crate release, including timed local HTTP trials."""
import contextlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import traceback
import urllib.request
import yaml
import verify_v04 as g
import verify_v11 as previous

v, stack = g.v, previous.stack
hard = stack/'hard.infra'
report = v/'blind_test_v12.json'
prof = v/'blind_calibrated_v12.prof'
lock = v/'blind_prediction_v12.lock.json'
digest = Path(str(lock)+'.sha256')

@contextlib.contextmanager
def server(**options):
    proc = subprocess.Popen(['target/release/ref_server'], stdout=subprocess.PIPE,
                            text=True, env={**os.environ, **options})
    try:
        url=proc.stdout.readline().strip()
        assert url.startswith('http://127.0.0.1:')
        yield url
    finally:
        proc.terminate()
        witness=proc.communicate(timeout=5)[0].strip()
        if witness: g.say('Server witness',witness)
    if 'SYSSIM_WITNESS' in options:
        assert witness=='before holdout request 1101: '+previous.sha(lock)

def rigorous(tmp):
    g.say('Gate 36 | 10 sequential holdouts, independently scheduled HTTP requests, one DB connection')
    md=v/'blind_test_v12.md'
    for p in (report,prof,lock,digest,md): p.unlink(missing_ok=True)
    with server(SYSSIM_HARD='1',SYSSIM_WITNESS=str(digest.resolve())) as url:
        common=['--target-url',url+'/api/order','--step-rps','25']
        g.cli('blind-test',hard,'--profile',previous.prof,previous.op,*common,
              '--low-rps','80,120,160','--high-rps','480','--max-rps','900',
              '--lock-only','--lock-out',lock,'--calibrated-prof',prof)
        pred=json.loads(lock.read_text())
        assert pred['protocol']=='syssim-blind-v2' and pred['step_rps']==25
        assert pred['created_utc'].endswith('Z') and len(pred['prediction_sha256'])==64
        assert pred['profile_sha256']==previous.sha(prof) and not report.exists()
        commitment=previous.sha(lock)
        g.say('Precommitted SHA256',commitment)
        assert digest.read_text().strip()==commitment
        args=['blind-test',hard,'--profile',prof,previous.op,*common,
              '--fault-trigger-url',url+'/admin/kill-cache','--fault-restore-url',url+'/admin/restore-cache',
              '--json',report,'--md',md]
        bad=tmp/'changed.lock'
        bad.write_bytes(lock.read_bytes()+b' ')
        Path(str(bad)+'.sha256').write_bytes(digest.read_bytes())
        assert 'commitment changed' in g.cli(*args,'--score-from-lock',bad,want=2)
        g.cli(*args,'--score-from-lock',lock,'--repeats','10')
        with urllib.request.urlopen(url+'/health',timeout=3) as r: assert r.read()==b'on'
    data=json.loads(report.read_text())
    assert data['pass'] and data['valid'] and data['verified'] and data['prediction']==pred
    assert previous.sha(lock)==commitment==data['lock_sha256']
    assert len(data['trials'])==10 and len(data['scores'])==9
    for trial in data['trials']:
        assert trial['fault']['p99_us']>=trial['high']['p99_us']*2 and trial['fault']['error_bps']>0
    for row in data['scores']:
        assert {'median','min','max','spread_pct','worst_case_delta_pct'}<=row.keys()
        if row['status']=='PASS':
            lim=20 if row['phase']=='capacity' else 25
            assert abs(row['median_delta_pct'])<=lim and row['worst_case_delta_pct']<=lim+10
    assert 'Known Misses & Scope' in md.read_text() and '±25 RPS' in md.read_text()
    g.say(md.read_text())

def storms(tmp):
    g.say('Gate 37 | Paired PR, hunt and live trials with an isolated server for each policy')
    for name,want,suffix in [('candidate',1,''),('fixed',0,'_fixed')]:
        args=[stack/(name+'.infra'),'--profile',stack/'app.prof',stack/'load.op',
              '--trigger-duration','5s','--recovery-window','20s','--spike-multiplier','2.5']
        expected='METASTABLE FAILURE: This retry change means a 5s spike never recovers' if want else 'RECOVERED (PASS)'
        def paths(prefix):
            return ['--md',v/(prefix+suffix+'.md'),'--json',v/(prefix+suffix+'.json')]
        assert expected in g.cli('diff',stack/'base.infra',*args,'--metastable',*paths('metastable_pr'),want=want)
        assert expected in g.cli('hunt',*args,'--metastable',want=want)
        # Let the preceding overload fixture drain before starting a new baseline.
        if suffix:
            import time
            time.sleep(10)
        with server(SYSSIM_STORM='1') as url:
            assert expected in g.cli('live',*args,'--target-url',url+'/api/order','--reproduce-metastable',*paths('live_metastable'),want=want)
        for prefix in ['metastable_pr','live_metastable']:
            data=json.loads(paths(prefix)[-1].read_text())
            if prefix=='metastable_pr':assert data['base']['pass']
            assert data['result']['baseline_ok'] and len(data['result']['timeline'])==30
            assert data['pass']==(want==0)
            if want: assert data['result']['recovery']['retries']>4500
            else: assert data['result']['spike']['retries_suppressed_by_budget']>0
            g.say(paths(prefix)[1].read_text())
    def diagnose(p,label):
        return g.cli('explain-drift','--blind-report',p,'--infra',hard,'--profile',prof,
                     '--md',v/(label+'.md'),'--json',v/(label+'.json'))
    result=diagnose(report,'drift_diagnosis')
    g.say(result)
    data=json.loads(report.read_text())
    if abs(data['prediction']['max_sustainable_rps']-next(x['median'] for x in data['scores'] if x['phase']=='capacity'))<=25:
        assert 'WITHIN_GRID_RESOLUTION' in result
    synthetic=tmp/'synthetic.json'
    observed=data['prediction']['fault'].copy()
    observed['p99_us']*=3
    synthetic.write_text(json.dumps({'prediction':data['prediction'],'live':dict(data['live'],fault=observed)}))
    diagnosis=diagnose(synthetic,'drift_synthetic')
    assert 'DB_POOL_WAIT_DRIFT' in diagnosis and 'TAIL_DISPERSION_DRIFT' in diagnosis

def finish(tmp):
    g.say('Gate 38 | SocialNetwork, Compose, Go, ASCII terminal and binaries')
    f=Path('benchmarks/third_party/deathstar_social')
    for cmd in ('check','run'):
        g.cli(cmd,f/'social.infra','--profile',f/'social.prof',f/'compose_post.op')
    api=yaml.safe_load((stack/'docker-compose.yml').read_text())['services']['api']
    assert {'MAX_RETRIES','RETRY_BUDGET_PCT'}<=api['environment'].keys()
    for tab in ['blast','map']:
        frame=g.cli('tui','--tab',tab,'--snapshot','120x36')
        assert all(x=='\n' or 32<=ord(x)<127 for x in frame)
        if tab=='blast': assert '[ Metastable ]' in frame
        (v/('tui_v12_'+tab+'.txt')).write_text(frame)
        g.say(tab,'non_ascii == 0')
    assert '2.2.0' in g.cli('--version')
    g.run('python3','scripts/release_bundle.py')
    dest=Path('dist/syssim-v2.2.0')
    assert (dest/f/'social.infra').is_file()
    for line in (dest/'SHA256SUMS.txt').read_text().splitlines():
        sha,file=line.split('  ',1)
        assert previous.sha(dest/file)==sha

if __name__=='__main__':
    with (v/'v12.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                os.environ.pop('SYSSIM_WINDOWS_EXE',None)
                previous.old.prev.release(tmp/'legacy.zip')
                previous.old.extra(tmp)
                previous.badges(tmp)
                previous.blind()
                previous.bundle(tmp)
                rigorous(tmp)
                storms(tmp)
                finish(tmp)
            g.package(g.root.parent/'syssim-v1.2.zip','SysSim v1.2 gates 1-38 passed',15)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
