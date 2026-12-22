"""Run offline with preinstalled toolchains. Retain the archived v1.2 regression."""
from pathlib import Path
import json,os,tempfile,traceback,subprocess,sys,shutil,urllib.request
import verify_v12 as old
from verify_v12 import previous,g,v,stack
sha=previous.sha

def archived(tmp):
    g.say('Gate 36 | Replay original 10 locked trials under audited scoring, preserving expected failure')
    src=Path('audit/original')
    assert (src/'hard.infra').read_bytes()==(stack/'hard.infra').read_bytes()
    # Run the legacy audit in isolation. Keep its archived JSON byte for byte.
    folder=tmp/'legacy-audit'
    shutil.copytree('audit',folder)
    g.run(sys.executable,folder/'replay.py',g.sim)
    fresh=folder/'rescore.json'
    shutil.copyfile(fresh,v/'v14_legacy_replay.json')
    replay=json.loads(fresh.read_bytes())
    data=json.loads(Path('audit/rescore.json').read_bytes())
    for k in ['scores','outcome','trials','prediction','deadline_evidence']:assert replay[k]==data[k]
    assert data['outcome']=='FAIL' and data['verified'] and data['valid']
    assert data['prediction']['step_rps']==25 and len(data['trials'])==10
    for trial in data['trials']:
        assert trial['fault']['p99_us']>=trial['high']['p99_us']*2 and trial['fault']['error_bps']>0
    for row in data['scores']:
        if row['metric']=='error_bps':
            assert row['worst_case_delta_pp']<=10 if row['phase']=='high' else row['status']=='FAIL'
        else:
            assert {'median','min','max','spread_pct','worst_case_delta_pct'}<=row.keys()
    assert 'DB_POOL_ACQUIRE_TIMEOUT_DRIFT' in g.cli('explain-drift','--blind-report','audit/rescore.json','--infra',stack/'hard.infra','--profile',src/'blind_calibrated_v12.prof','--md',v/'acquire_diagnosis.md','--json',v/'acquire_diagnosis.json')
    g.say(Path('audit/rescore.md').read_text())

def regress(tmp):
    os.environ.pop('SYSSIM_WINDOWS_EXE',None)
    previous.old.prev.release(tmp/'legacy.zip')
    previous.old.extra(tmp)
    previous.badges(tmp)
    previous.blind()
    previous.bundle(tmp)
    archived(tmp)
    old.storms(tmp)
    old.finish(tmp)

def main():
    with (v/'v13.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                from scripts.validate13 import complete
                complete(tmp)
        except Exception:
            traceback.print_exc(file=g.log)
            raise
if __name__=='__main__':main()
