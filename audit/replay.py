"""Reproduce the retrospective FAIL. Run from anywhere with Python 3."""
import hashlib,json,subprocess,sys,tempfile
from pathlib import Path
root=Path(__file__).resolve().parent
src=root/'original'
exe=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else root/'syssim'
lock=src/'blind_prediction_v12.lock.json'
report=src/'blind_test_v12.json'
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(report)=='034d86f4864d6f44c2bb25ca9d35e381b51a443150b26dba311d5c39aec3beaa'
assert sha(lock)=='606f4db295e0086df1985e1c2a2ac8edc1a444aa4d1ca5278d050d9825c7d9a2'
prediction=json.loads(lock.read_bytes())
args=[exe,'blind-test',*(['--scoring-profile','v13-audit'] if len(sys.argv)>1 else []),src/'hard.infra','--profile',src/'blind_calibrated_v12.prof',src/'blind.op',
      '--target-url',prediction['target'],'--score-from-lock',lock]
def run(source,out,status):
    result=subprocess.run([*args,'--rescore',source,'--trace-timeouts',out/'events.jsonl',
                           '--md',out/'rescore.md','--json',out/'rescore.json'],capture_output=True,text=True)
    assert result.returncode==status,(result.returncode,result.stderr)
    if status==2:
        assert 'commitment differ' in result.stderr
        return
    return json.loads((out/'rescore.json').read_bytes())
r=run(report,root,1)
assert r['outcome']=='FAIL' and r['valid'] and not r['pass'] and r['retrospective']
assert r['prediction']==prediction and r['trials']==json.loads(report.read_bytes())['trials']
assert r['source_sha256']==sha(report) and r['lock_sha256']==sha(lock)
assert len(r['trials'])==10 and len(r['known_misses'])==10
rows={x['metric']:x for x in r['scores'] if x['phase']=='fault'}
assert all(rows[k]['status']=='CENSORED' for k in ['p50_us','p95_us','p99_us'])
assert rows['error_bps']['status']=='FAIL' and rows['error_bps']['median_delta_pp']==41.985
assert rows['error_bps']['worst_case_delta_pp']==42.64
subprocess.run([sys.executable,root/'analyze.py'],check=True)
s=json.loads((root/'summary.json').read_bytes())
assert s['fault']['outcomes']==dict(success=292,expired_waiting=206,expired_holding=942)
assert s['fault']['doomed_us']==2067610 and s['high']['doomed']==0
with tempfile.TemporaryDirectory() as folder:
    d=Path(folder)
    r2=run(report,d,1)
    for f in ['rescore.md','rescore.json','events.jsonl']:
        assert (d/f).read_bytes()==(root/f).read_bytes()
    # Synthetic boundaries stay outside the source evidence and output directory.
    sample=json.loads(report.read_bytes())
    tmp=d/'synthetic.json'
    for trial in sample['trials']:
        trial['fault']['error_bps']=6972
    tmp.write_text(json.dumps(sample))
    assert run(tmp,d,1)['outcome']=='INCONCLUSIVE'
    sample['trials'][0]['fault']['error_bps']=6971
    tmp.write_text(json.dumps(sample))
    assert run(tmp,d,1)['outcome']=='FAIL'
    sample['prediction']['fault']['error_bps']=6971
    tmp.write_text(json.dumps(sample))
    run(tmp,d,2)
print('Verified original FAIL, independent trace accounting, byte-identical replay, 10.00 vs 10.01 pp and modified prediction rejection.')
