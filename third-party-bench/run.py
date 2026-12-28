"""One disposable, persistent Compose project from healthy lock to witnessed score."""
import argparse,json,os,re,statistics,subprocess,sys,time,threading,urllib.request
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
here=Path(__file__).resolve().parent
root=here.parent
sys.path.insert(0,str(root/'benchmarks/blind_test_stack'))
from run_docker_blind_test import digest,append_record,timestamp,reserve,record_verdict
base='http://127.0.0.1:18316'
out=here/'evidence-v170'
binary=root/'target/release'/('syssim.exe' if os.name=='nt' else 'syssim')
model=out/'stack.infra'
profile=out/'calibrated.prof'
lock=out/'prediction.lock.json'
witness=out/'WITNESS_POST.md'
probe=out/'healthy.json'
spec=root/'docs/SCORING_SPEC_V14_1.md'
stack=root/'benchmarks/blind_test_stack'
compose=['docker','compose','-p','syssim-kutt-170','-f',str(here/'compose.yml')]
def dc(*cmd,text=None):
    return subprocess.check_output([*compose,*cmd],input=text,text=True,timeout=900).strip()
def get(path,data=None):
    req=urllib.request.Request(base+path,data=data,headers={'Accept':'application/json','Content-Type':'application/json'})
    with urllib.request.urlopen(req,timeout=3) as r:return r.read()
def ready():
    for _ in range(120):
        try:
            if get('/api/v2/health')==b'OK':return
        except OSError:pass
        time.sleep(1)
    raise TimeoutError('Kutt unavailable')
def containers():
    return {s:dc('ps','-q',s) for s in ('server','redis','postgres')}
def manifest():
    paths=[lock,model,profile,probe,here/'UPSTREAM_PIN.json',here/'compose.yml',here/'run.py',stack/'blind.op',stack/'stack.prof',stack/'stack.infra',spec,binary]
    return '# SysSim v1.7.0 Kutt prediction\n\nHealthy calibration only. Low RPS '+args.low_rps+'. Kutt info lookup, 480 RPS, 10 trials. Frozen v14.1 scoring with a different target and calibration procedure. All attempts including invalid runs will be published.\n\n'+''.join(f'- {p.relative_to(root).as_posix()} SHA-256 `{digest(p)}`\n' for p in paths)
def command(address):
    return [binary,'blind-test',model,'--target-url',base+'/'+address+'+','--scoring-profile','v14.1','--step-rps','25','--low-rps',args.low_rps,'--high-rps','480','--max-rps','1000']
def calibrate():
    out.mkdir()
    if dc('ps','-aq'):raise RuntimeError('Use a fresh isolated project')
    if os.name=='nt':
        import tempfile
        pin=json.loads((here/'UPSTREAM_PIN.json').read_bytes())
        with tempfile.TemporaryDirectory() as td:
            subprocess.run(['git','init','-q',td],check=True)
            subprocess.run(['git','-C',td,'fetch','--depth','1',pin['repository']+'.git',pin['commit']],check=True)
            subprocess.run(['git','-C',td,'checkout','-q','FETCH_HEAD'],check=True)
            subprocess.run(['docker','build','-t','syssim-kutt-170-server',td],check=True)
        dc('up','-d','--no-build')
    else:
        dc('up','-d','--build')
    ready()
    get('/api/v2/links',b'{"target":"https://example.org/"}')
    def sql(text):return dc('exec','-T','postgres','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','postgres','-d','kutt',text=text)
    address=sql('SELECT address FROM links;')
    if not re.fullmatch('[A-Za-z0-9_-]+',address):raise ValueError('Expected exactly one short link')
    target='/'+address+'+'
    assert 'example.org' in json.loads(get(target))['target']
    if dc('exec','-T','redis','redis-cli','EXISTS','l:'+address+':')!='1':raise RuntimeError('No cached link')
    q=f"SELECT links.*,domains.address FROM links LEFT JOIN domains ON links.domain_id=domains.id WHERE links.address='{address}' AND links.domain_id IS NULL LIMIT 1;\n"
    raw=sql('BEGIN READ ONLY;\n\\timing on\n'+11*q+'\\timing off\nCOMMIT;')
    times=[float(v) for v in re.findall(r'Time: ([0-9.]+) ms',raw)]
    if len(times)!=11 or min(times)<=0:raise RuntimeError('Invalid SQL timing')
    iops=max(1,round(1000/statistics.median(times[1:])))
    probe.write_text(json.dumps(dict(address=address,containers=containers(),query=q,warmup_ms=times[0],samples_ms=times[1:],iops=iops),indent=2))
    model.write_text((stack/'stack.infra').read_text().replace('max_iops: 300',f'max_iops: {iops}').replace('pool_max: 1 pool_acquire_timeout: 35ms','pool_max: 10 pool_discipline: fifo').replace('hit_rate: 95%','hit_rate: 100% outage_mode: fail_closed').replace('replica_count: 1','replica_count: 0').replace('read_from_replicas: true','read_from_replicas: false'))
    subprocess.run([*command(address),'--profile',stack/'stack.prof',stack/'blind.op','--lock-only','--lock-out',lock,'--calibrated-prof',profile],check=True)
    witness.write_text(manifest())
    print(witness.read_text())
class Control(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path=='/stop':dc('stop','-t','1','redis')
        elif self.path=='/start':
            dc('start','redis')
            for _ in range(60):
                try:
                    if 'example.org' in json.loads(get('/'+self.server.address+'+'))['target']:break
                except OSError:pass
                time.sleep(.5)
            else:raise TimeoutError('Cache restore failed')
        else:return self.send_error(404)
        self.send_response(204)
        self.end_headers()
def score(args):
    n,folder,_=reserve(out)
    log=out/'attempt_log.jsonl'
    row=dict(attempt_number=n,witness_url=args.witness_url,commit_ref=args.commit_ref)
    append_record(log,dict(row,event='START',started_utc=timestamp()))
    row.update(event='FINISH',status='CRASHED')
    try:
        if not re.fullmatch(r'https://github.com/salione898909/syssim/issues/[1-9][0-9]*',args.witness_url or '') or not re.fullmatch('[a-f0-9]{40}',args.commit_ref or ''):raise ValueError('Public witness and full commit required')
        if witness.read_text()!=manifest() or subprocess.check_output(['git','show',args.commit_ref+':third-party-bench/evidence-v170/WITNESS_POST.md'],cwd=root)!=witness.read_bytes():raise RuntimeError('Witness inputs changed')
        data=json.loads(probe.read_text())
        if data['containers']!=containers():raise RuntimeError('Project changed')
        with ThreadingHTTPServer(('127.0.0.1',0),Control) as srv:
            srv.address=data['address']
            threading.Thread(target=srv.serve_forever,daemon=True).start()
            admin=f'http://127.0.0.1:{srv.server_port}'
            try:
                rc=subprocess.call([*command(srv.address),'--profile',profile,stack/'blind.op','--score-from-lock',lock,'--trials','10','--commit-ref',args.commit_ref,'--witness-url',args.witness_url,'--fault-trigger-url',admin+'/stop','--fault-restore-url',admin+'/start','--json',folder/'report.json','--md',folder/'report.md'],timeout=1800)
                record_verdict(folder/'report.json',rc,row,digest(lock),'v14.1')
                row.update(status='COMPLETED',exit_code=rc)
                return rc
            finally:srv.shutdown()
    finally:append_record(log,dict(row,finished_utc=timestamp()))
if __name__=='__main__':
    p=argparse.ArgumentParser(allow_abbrev=False)
    p.add_argument('--low-rps',default='40,80,120')
    p.add_argument('phase',choices=['lock','score'])
    p.add_argument('--commit-ref')
    p.add_argument('--witness-url')
    args=p.parse_args()
    if digest(spec)!='bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103':sys.exit('Specification changed')
    sys.exit(calibrate() if args.phase=='lock' else score(args))
