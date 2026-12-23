"""Offline synthetic CLI exploits, never a witnessed score."""
import hashlib,json,subprocess,tempfile,os
from pathlib import Path

exe=Path('target/release/syssim'+('.exe' if os.name=='nt' else ''))
def run(*args,code=0):
    p=subprocess.run([exe,*args],capture_output=True,text=True)
    assert p.returncode==code,(args,p.stdout,p.stderr)
    return p.stderr

def test():
    assert hashlib.sha256(Path('docs/EXTERNAL_SCORING_PROTOCOL.md').read_bytes()).hexdigest()=='535e306a314f9c02c9c9c08a43d5898fb30f1e6faa153344ed893dcab78c9ecd'
    for command in ['blind-test','docker-audit']:
        assert '--max-iops is forbidden in witnessed runs; pass --local-experiment for unwitnessed local sensitivity tests.' in run(command,'--max-iops=222',code=2)
    with tempfile.TemporaryDirectory() as folder:
        root=Path(folder)
        run('external-test','lock','docker-evidence/stack.infra','--profile','docker-evidence/docker_calibrated.prof','benchmarks/blind_test_stack/blind.op','--alias','synthetic','--event-type','cache_outage','--consent-recorded','--out',root)
        lock=root/'external_lock.json'
        data=json.loads(lock.read_bytes())
        assert data['protocol']=='v1.1'
        obs=root/'obs.json'
        obs.write_text(json.dumps(dict(total_requests=10000,error_count=99,ok_count=9901,error_bps=99)))
        for pred,verdict in [(4632,'FAIL'),(50,'INCONCLUSIVE')]:
            data['prediction'].update(total_requests=10000,ok_count=10000-pred,error_count=pred,error_bps=pred)
            lock.write_text(json.dumps(data))
            Path(str(lock)+'.sha256').write_text(hashlib.sha256(lock.read_bytes()).hexdigest())
            out=root/str(pred)
            run('external-test','score','--lock',lock,'--observed',obs,'--out',out,'--witness-url','https://example.invalid/fixture',code=1)
            report=json.loads((out/'external_report.json').read_bytes())
            assert report['verdict']==verdict,report
            if pred==4632:assert report['gates']['error_bps']=='FAIL (OUT_OF_BAND)'
            print(pred,'vs 99 bps no latency',verdict)
if __name__=='__main__':test()
