"""Offline replay only. Never run requests against recorded loopback URLs."""
import hashlib,json,statistics,subprocess,tempfile,os
from pathlib import Path

def replay():
    results={}
    exe=Path('target/release/syssim'+('.exe' if os.name=='nt' else ''))
    stack=Path('benchmarks/blind_test_stack')
    for issue,src in [(1,'docker-evidence'),(2,'docker-v151-b'),(4,'docker-v160-c')]:
        folder=Path(src)
        source=folder/'blind_prediction_docker.lock.json'
        saved=json.loads(source.read_bytes())
        report=json.loads((folder/'docker_blind_report.json').read_bytes())
        assert report['outcome']=='FAIL' and report['prediction']==saved
        assert hashlib.sha256(source.read_bytes()).hexdigest()==report['lock_sha256']
        with tempfile.TemporaryDirectory() as tmp:
            lock=Path(tmp)/'retro.json'
            prof=Path(tmp)/'fit.prof'
            cmd=[exe,'blind-test',folder/'stack.infra','--profile',stack/'stack.prof',stack/'blind.op',
                '--from-low',folder/'low_cohorts.json','--low-rps','80,120,160','--high-rps','480',
                '--step-rps','25','--max-rps','900','--target-url',saved['target'],
                '--run-kind','retrospective','--lock-only','--lock-out',lock,'--calibrated-prof',prof]
            subprocess.run(cmd,check=True,capture_output=True)
            pred=json.loads(lock.read_bytes())
            assert pred['db_execution']=='host_parallel_v1'
            assert prof.read_bytes()==(folder/'docker_calibrated.prof').read_bytes()
            for k in ['low','model_sha256','profile_sha256','seed','request_sha256','seconds']:assert pred[k]==saved[k],(issue,k)
            if issue!=4:
                for k in ['high','fault','sweep','max_sustainable_rps']:assert pred[k]==saved[k],(issue,k)
            else:
                subprocess.run([*cmd,'--legacy-serial-db'],check=True,capture_output=True)
                serial=json.loads(lock.read_bytes())
                for k in ['high','fault','sweep','max_sustainable_rps']:assert serial[k]==saved[k],k
            measured={k:statistics.median(t['fault'][k] for t in report['trials']) for k in ('error_bps','p99_us','ok_p99_us','ok_count')}
            results[str(issue)]=dict(lock_sha256=report['lock_sha256'],original_outcome=report['outcome'],original_fault=saved['fault'],observed_medians=measured,parallel_fault=pred['fault'],parallel_high=pred['high'],parallel_capacity=pred['max_sustainable_rps'])
            print('Issue',issue,measured,pred['fault'],pred['max_sustainable_rps'])
    return {'label':'RETROSPECTIVE — NOT A BLIND PASS','issues':results}
if __name__=='__main__':
    Path('verification/retro161.json').write_bytes((json.dumps(replay(),indent=2,ensure_ascii=False)+'\n').encode())
