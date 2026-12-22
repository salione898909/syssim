"""Run against a fresh, isolated Compose project. No Docker socket inside the API."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import argparse,hashlib,socket,shlex
from urllib.parse import urlsplit
import json, os, secrets, shutil, subprocess, threading, time, urllib.request

HERE=Path(__file__).resolve().parent
ROOT=HERE.parent.parent
EXE='syssim.exe' if os.name=='nt' else 'syssim'
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--phase',choices=['lock','score','all'],default='all')
    parser.add_argument('--out',type=Path,default=Path('docker-evidence'))
    parser.add_argument('--keep-up',action='store_true')
    parser.add_argument('--commit-ref')
    args=parser.parse_args()
    if args.phase=='score' and not args.commit_ref:parser.error('Supply --commit-ref')
    out=args.out.resolve()
    out.mkdir(parents=True,exist_ok=True)
    lock=out/'blind_prediction_docker.lock.json'
    side=Path(str(lock)+'.sha256')
    prof=out/'docker_calibrated.prof'
    manifest=out/'stack_config.json'
    def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
    cfg=dict(pool_max=1,acquire_timeout_ms=35,request_timeout_ms=50,max_retries=0,retry_budget_pct=100)
    files={f:digest(HERE/f) for f in ['stack.infra','blind.op','go_api/main.go','go_api/go.mod','go_api/go.sum','go_api/Dockerfile','docker-compose.yml']}
    if args.phase=='score':
        if digest(lock)!=side.read_text().strip():raise SystemExit('SHA-256 mismatch before launch')
        pred=json.loads(lock.read_bytes())
        if pred['profile_sha256']!=digest(prof):raise SystemExit('Profile differs from lock')
        if json.loads(manifest.read_bytes())!={'files':files,'config':cfg}:raise SystemExit('Stack changed')
        target=urlsplit(pred['target'])
        if target.hostname!='127.0.0.1' or not target.port or target.path!='/api/order':raise SystemExit('Unexpected target')
        port=target.port
    else:
        if any(p.exists() for p in (lock,side,prof,manifest)):raise SystemExit('Use an empty output directory')
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0))
            port=sock.getsockname()[1]
    binary=next((p for p in (ROOT/EXE,ROOT/'target/release'/EXE,ROOT/'dist/syssim-v1.3.0'/EXE) if p.is_file()),shutil.which('syssim'))
    if not binary or not shutil.which('docker'):raise SystemExit('Install SysSim and Docker Compose v2')
    project='syssimblind'+hashlib.sha256(str(out).encode()).hexdigest()[:12]
    env={**os.environ,'MAX_RETRIES':'0','RETRY_BUDGET_PCT':'100','DB_POOL_ACQUIRE_TIMEOUT_MS':'35','BLIND_DB_PASSWORD':secrets.token_hex(20)}
    url=f'http://127.0.0.1:{port}'
    def compose(*cmd):
        subprocess.run(['docker','compose','--project-directory',str(HERE),'-p',project,'-f','-',*cmd],
                       input=(HERE/'docker-compose.yml').read_text().replace('127.0.0.1::8080',f'127.0.0.1:{port}:8080'),
                       env=env,cwd=HERE,check=True,text=True)
    def ready():
        for _ in range(100):
            try:
                with urllib.request.urlopen(url+'/health',timeout=1) as r:
                    if r.read()==b'ready': return
            except OSError: pass
            time.sleep(.15)
        raise TimeoutError('API did not become ready')
    class Control(BaseHTTPRequestHandler):
        def do_POST(self):
            try:
                if self.path=='/kill-cache': compose('stop','-t','1','redis')
                elif self.path=='/restore-cache':
                    compose('start','redis')
                    ready()
                else: self.send_error(404);return
                self.send_response(204)
                self.end_headers()
            except Exception as exc:
                print(exc)
                self.send_error(500)
    cmd=[binary,'blind-test',HERE/'stack.infra','--target-url',url+'/api/order','--step-rps','25']
    try:
        compose('up','-d','--build','--no-recreate')
        ready()
        with urllib.request.urlopen(url+'/config',timeout=3) as response:actual=json.load(response)
        if actual!=cfg:raise RuntimeError(f'Active config mismatch {actual}')
        if args.phase!='score':
            manifest.write_text(json.dumps(dict(files=files,config=actual),indent=2))
            subprocess.run([*cmd,'--profile',HERE/'stack.prof',HERE/'blind.op','--low-rps','80,120,160',
                            '--high-rps','480','--max-rps','900','--lock-only','--lock-out',lock,'--calibrated-prof',prof],check=True)
            if digest(lock)!=side.read_text().strip():raise RuntimeError('Commitment mismatch')
            print('SHA-256',digest(lock),flush=True)
            if args.phase=='lock':
                paths=' '.join(shlex.quote(os.path.relpath(p)) for p in (lock,side,prof,manifest))
                print(f'git add -- {paths} && git commit -m "Precommit SysSim Docker prediction {digest(lock)}" -- {paths} && git push')
                return 0
        with ThreadingHTTPServer(('127.0.0.1',0),Control) as server:
            admin=f'http://127.0.0.1:{server.server_port}'
            threading.Thread(target=server.serve_forever,daemon=True).start()
            try:
                print('Reports in',out,flush=True)
                score=subprocess.call([*cmd,'--profile',prof,HERE/'blind.op','--score-from-lock',lock,
                      '--trials','10','--commit-ref',args.commit_ref or 'local_unlocked_timestamp',
                      '--fault-trigger-url',admin+'/kill-cache','--fault-restore-url',admin+'/restore-cache',
                      '--json',out/'docker_blind_report.json','--md',out/'docker_blind_report.md'])
            finally: server.shutdown()
        outcomes=[]
        for name,expected in [('candidate',1),('fixed',0)]:
            rc=subprocess.call([binary,'live',HERE/(name+'.infra'),'--profile',HERE/'app.prof',HERE/'load.op',
                '--target-url',url+'/api/storm','--reproduce-metastable','--json',name+'.json','--md',name+'.md'],cwd=out)
            outcomes.append(rc==expected)
        if score==2: return 2
        live=json.loads((out/'docker_blind_report.json').read_text())['live']
        saturated=live['fault']['p99_us']>=2*live['high']['p99_us'] and live['fault']['error_bps']>0
        print('DB stress',saturated,'unsafe and fixed verdicts',outcomes)
        return int(bool(score) or not (saturated and all(outcomes)))
    finally:
        if not args.keep_up:compose('down','-v')
if __name__=='__main__':raise SystemExit(main())
