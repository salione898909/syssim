"""Run against a fresh, isolated Compose project. No Docker socket inside the API."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import statistics, argparse,hashlib,socket,shlex
from urllib.parse import urlsplit
import json, os, secrets, shutil, subprocess, threading, time, urllib.request

HERE=Path(__file__).resolve().parent
ROOT=HERE.parent.parent
EXE='syssim.exe' if os.name=='nt' else 'syssim'
from datetime import datetime, timezone
import signal
from concurrent.futures import ThreadPoolExecutor
LOCAL='UNWITNESSED_LOCAL_EXPERIMENT'


def burst(url):
    def sample(_):
        start=time.monotonic_ns()
        with urllib.request.urlopen(url+'/probe-redis',timeout=3) as r:
            r.read()
            if r.headers['X-Cache-State']!='offline' or 'X-Db-Us' in r.headers:
                raise RuntimeError('Expected cache-only offline response')
            return dict(start_ns=start,redis_us=int(r.headers['X-Redis-Us']),pool_size=int(r.headers['X-Pool-Size']))
    cold=sample(0)
    size=cold['pool_size']
    if not 1<=size<=2048:raise ValueError('Redis pool outside probe budget')
    with ThreadPoolExecutor(max_workers=10) as pool:
        # Drain pre-existing idle sockets, then cross the dial error threshold.
        warm=list(pool.map(sample,range(2*size)))
        rows=sorted(pool.map(sample,range(30)),key=lambda r:r['start_ns'])
    return dict(cold_dial_us=cold['redis_us'],cold=cold,warmup=warm,stopped=rows,
                concurrency=10,steady_state_redis_us=statistics.median(r['redis_us'] for r in rows[15:]))

import sys
import uuid


def timestamp():
    return datetime.now(timezone.utc).isoformat().replace('+00:00','Z')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def append_record(path, row):
    # One append per event, synced before proceeding to live traffic.
    raw = (json.dumps(row, ensure_ascii=True, allow_nan=False)+'\n').encode()
    with path.open('ab',buffering=0) as stream:
        if stream.write(raw) != len(raw):
            raise OSError('Incomplete audit write')
        os.fsync(stream.fileno())


def reserve(out):
    # Directory creation is exclusive across processes and survives interruptions.
    attempts = out/'attempts'
    attempts.mkdir(exist_ok=True)
    n = 1
    while True:
        folder = attempts/str(n)
        stem = 'docker_blind_report'+(f'_attempt_{n}' if n>1 else '')
        if any((out/(stem+ext)).exists() for ext in ('.json','.md')):
            n+=1
            continue
        try:
            folder.mkdir()
        except FileExistsError:
            n+=1
            continue
        return n,folder,stem


def audited(args, run):
    out=args.out.resolve()
    out.mkdir(parents=True,exist_ok=True)
    lock=out/'blind_prediction_docker.lock.json'
    log=out/'attempt_log.jsonl'
    n,folder,stem=reserve(out)
    attempt_id=uuid.uuid4().hex
    try:
        fingerprint=digest(lock)
    except OSError:
        fingerprint=None
    entry=dict(local_experiment=args.local_experiment,attempt_id=attempt_id,attempt_number=n,report_stem=stem)
    append_record(log,dict(**entry,event='START',started_utc=timestamp(),commit_ref=args.commit_ref,
                      witness_url=args.witness_url,lock_sha256=fingerprint,scoring_profile=args.scoring_profile))
    result=dict(**entry,event='FINISH',status='CRASHED',blind_test_verdict=None,db_stress_ok=None,
                retry_storm_ok=None,exit_code=1,error_summary=None)
    try:
        code=run(args,folder,stem,result,fingerprint)
        if result['blind_test_verdict'] is None:
            raise RuntimeError('No official verdict produced')
        result.update(status='COMPLETED',exit_code=code)
        return code
    except KeyboardInterrupt:
        result.update(status='ABORTED',exit_code=130,error_summary='Interrupted')
        return 130
    except SystemExit as exc:
        result.update(exit_code=exc.code if isinstance(exc.code,int) else 1,error_summary=str(exc.code))
        raise
    except Exception as exc:
        # Avoid logging full command bodies or generated credentials.
        result['error_summary']=type(exc).__name__+': '+str(exc).splitlines()[0][:300] if str(exc) else type(exc).__name__
        print(result['error_summary'],file=sys.stderr)
        return 1
    finally:
        result['finished_utc']=timestamp()
        append_record(log,result)
        print(LOCAL if args.local_experiment else 'RETROSPECTIVE - NOT A BLIND PASS' if (args.pool_max,args.acquire_timeout_ms,args.redis_timeout_ms,args.high_rps)==(1,35,10,480) else 'Check public timestamp before claiming blind validation.')
        print(LOCAL if args.local_experiment else 'OFFICIAL BLIND-TEST VERDICT:',result['blind_test_verdict'] or 'NOT_AVAILABLE')
        print('COMPANION DB-STRESS CHECK (non-verdict):',{True:'OK',False:'NOT_STRESSED',None:'NOT_RUN'}[result['db_stress_ok']])
        print('COMPANION RETRY-STORM CHECK (non-verdict):',{True:'OK',False:'FAILED',None:'NOT_RUN'}[result['retry_storm_ok']])


def record_verdict(path,code,result,fingerprint,profile):
    report=json.loads(path.read_bytes())
    verdict=report['outcome']
    if verdict not in ('PASS','FAIL','INVALID','INCONCLUSIVE') or code!=int(verdict!='PASS'):
        raise RuntimeError('Scorer exit and official report disagree')
    if report['lock_sha256']!=fingerprint or report['scoring_profile']!=profile:
        raise RuntimeError('Unexpected lock or scoring profile in report')
    result['blind_test_verdict']=verdict
    return report


def companions(report,binary,url,folder,result):
    problems=[]
    def stress(row):
        return row['fault']['p99_us']>=2*row['high']['p99_us'] and row['fault']['error_bps']>0
    try:
        result['db_stress_ok']=stress(report['live'])
    except Exception as exc:
        problems.append('DB stress '+type(exc).__name__)
    outcomes=[]
    for name,expected in [('candidate',1),('fixed',0)]:
        try:
            rc=subprocess.call([binary,'live',HERE/(name+'.infra'),'--profile',HERE/'app.prof',HERE/'load.op',
                '--target-url',url+'/api/storm','--reproduce-metastable','--json',name+'.json','--md',name+'.md'],
                cwd=folder,timeout=180)
            outcomes.append(rc==expected)
            if rc!=expected:problems.append(f'{name} exit {rc}')
        except Exception as exc:
            outcomes.append(False)
            problems.append(name+' '+type(exc).__name__)
    result['retry_storm_ok']=all(outcomes)
    if problems:result['error_summary']=', '.join(problems)


def db_measurement(healthy):
    samples=[row['db_us'] for row in healthy]
    if len(samples)!=10 or any(type(x) is not int or x<=0 for x in samples):
        raise ValueError('Expected ten positive healthy X-Db-Us readings')
    micros=round(statistics.median(samples))
    return dict(measured_db_query_us=micros,measured_db_query_ms=micros/1000,
                measured_max_iops=max(1,round(1_000_000/micros)))


def render_stack(args,delay,iops=None):
    text=(HERE/'stack.infra').read_text()
    for field,value in [
        ('max_iops: 300',f'max_iops: {args.max_iops or iops or 300}'),
        ('node hot redis on storage {','node hot redis on storage { offline_latency: '+str(delay)+'us'),
        ('pool_max: 1 pool_acquire_timeout: 35ms',f'pool_max: {args.pool_max} pool_acquire_timeout: {args.acquire_timeout_ms}ms pool_discipline: {args.pool_discipline}'),
        ('workers_per_replica: 40','workers_per_replica: 8 max_in_flight: 40' if args.model_in_flight else 'workers_per_replica: 40')]:
        if text.count(field)!=1:raise RuntimeError('Unexpected template for '+field)
        text=text.replace(field,value)
    return text


def main():
    parser=argparse.ArgumentParser(description=__doc__,allow_abbrev=False)
    parser.add_argument('--phase',choices=['lock','score','all'],default='all')
    parser.add_argument('--out',type=Path,default=Path('docker-retrospective-v15'))
    parser.add_argument('--keep-up',action='store_true')
    parser.add_argument('--commit-ref')
    parser.add_argument('--witness-url')
    parser.add_argument('--scoring-profile',default='v14.1')
    parser.add_argument('--local-experiment',action='store_true')
    parser.add_argument('--max-iops',type=int,help='Local sensitivity only')
    parser.add_argument('--pool-max',type=int,default=1)
    parser.add_argument('--acquire-timeout-ms',type=int,default=35)
    parser.add_argument('--redis-timeout-ms',type=int,default=10)
    parser.add_argument('--low-rps',default='80,120,160')
    parser.add_argument('--high-rps',type=int,default=480)
    parser.add_argument('--pool-discipline',default='random')
    parser.add_argument('--model-in-flight',action='store_true',help='Use 8 workers and a 40-request admission cap. Default uses 40 legacy workers.')
    args,extra=parser.parse_known_args()
    def run(args,folder=None,stem=None,result=None,fingerprint=None):
        if args.max_iops is not None and not args.local_experiment:
            parser.error('--max-iops is forbidden in witnessed runs; pass --local-experiment for unwitnessed local sensitivity tests.')
        if args.local_experiment:
            if args.witness_url or args.commit_ref not in (None,'local_unlocked_timestamp'):
                parser.error('Local experiments cannot carry a witness or public commit')
            args.commit_ref='local_unlocked_timestamp'
            print(LOCAL)
        try: rates=list(map(int,args.low_rps.split(',')))
        except ValueError:parser.error('invalid --low-rps')
        if not (3<=len(rates)<=8 and sorted(set(rates))==rates and rates[0]>=10 and rates[-1]<args.high_rps and rates[-1]<=315):parser.error('invalid --low-rps')
        if not (1<=args.pool_max<=64 and 1<=args.acquire_timeout_ms<=60000 and 1<=args.redis_timeout_ms<=60000 and 160<args.high_rps<900 and args.pool_discipline in ('fifo','random','lifo')):
            parser.error('Expected pool 1..64, positive timeouts <=60000 ms, 161..899 high RPS and fifo, random or lifo')
        if args.max_iops is not None and not 1<=args.max_iops<=4294967295:
            parser.error('Expected --max-iops in 1..4294967295')
        if extra:parser.error('Unexpected arguments')
        if args.scoring_profile not in ('v14.1','v14'):parser.error('Unsupported scoring profile')
        return execute(parser,args,folder,stem,result,fingerprint)
    if args.phase=='score':
        return audited(args,run)
    both=args.phase=='all'
    args.phase='lock'
    code=run(args)
    if code or not both:return code
    args.phase='score'
    args.commit_ref=args.commit_ref or 'local_unlocked_timestamp'
    return audited(args,run)


def execute(parser,args,folder,stem,result,fingerprint):
    if args.witness_url:
        u=urlsplit(args.witness_url)
        if u.scheme!='https' or not u.hostname or any(x in args.witness_url for x in '\r\n` '):parser.error('Supply an HTTPS witness URL')
    if args.phase=='score' and not args.commit_ref:parser.error('Supply --commit-ref')
    out=args.out.resolve()
    out.mkdir(parents=True,exist_ok=True)
    lock=out/'blind_prediction_docker.lock.json'
    side=Path(str(lock)+'.sha256')
    prof=out/'docker_calibrated.prof'
    manifest=out/'stack_config.json'
    probe=out/'docker_prelock_probe.json'
    infra=out/'stack.infra'
    low=out/'low_cohorts.json'
    witness=out/'WITNESS_POST.md'
    def witness_text():
        # Calibration has changed since the frozen scoring document.
        lines=[f'# SysSim {args.scoring_profile} prediction witness','Scoring thresholds unchanged. Calibration now uses a stopped-cache burst on a Redis-only handler, with no outage-load data.',f'- Run kind {kind}',f'- Low RPS {args.low_rps}','',f'- scoring_spec_sha256 `{digest(spec)}`',
               '','All `--phase score` attempts after this timestamp—including crashes, `INVALID`, and reruns—will be published in `attempt_log.jsonl`.','']
        for key,path in [('lock',lock),('infra',infra),('calibration',prof),('prelock_probe',probe),('low_cohorts',low),('stack_config',manifest)]:
            lines.append(f'- {key}_sha256 `{digest(path)}`')
        lines.append('- created_utc `'+json.loads(lock.read_bytes())['created_utc']+'`')
        lines.extend(['', "Git commit dates can be backdated locally. Post `WITNESS_POST.md` as a GitHub Issue comment or public Gist so GitHub's server records an immutable timestamp, then pass `--witness-url <url>` to `--phase score`.",'','Check publication time and edit history independently. Comments can be edited or deleted. Archive a permalink to the original revision.'])
        return '\n'.join(lines)+'\n'
    spec=ROOT/'docs'/('SCORING_SPEC_V14_1.md' if args.scoring_profile=='v14.1' else 'SCORING_SPEC_V14.md')
    if args.scoring_profile=='v14.1' and digest(spec)!='bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103':
        raise SystemExit('Scoring specification changed')
    kind=LOCAL if args.local_experiment else 'retrospective' if (args.pool_max,args.acquire_timeout_ms,args.redis_timeout_ms,args.high_rps) in ((1,35,10,480),(1,15,15,480)) else 'blind'
    cfg=dict(redis_client_timeout_ms=args.redis_timeout_ms,pool_max=args.pool_max,acquire_timeout_ms=args.acquire_timeout_ms,request_timeout_ms=50,workers=8,max_in_flight=40,max_retries=0,retry_budget_pct=100)
    def settings(delay,iops):
        return dict(files=files,config=cfg,max_iops_override=args.max_iops,measured_max_iops=iops,max_iops=args.max_iops or iops,prelock_probe_sha256=digest(probe),high_rps=args.high_rps,low_rps=args.low_rps,pool_discipline=args.pool_discipline,
                    model_in_flight=args.model_in_flight,offline_latency_us=delay,run_kind=kind,
                    scoring_profile=args.scoring_profile,scoring_spec_sha256=digest(spec),infra_sha256=digest(infra))
    files={f:digest(HERE/f) for f in ['stack.infra','stack.prof','blind.op','go_api/main.go','go_api/go.mod','go_api/go.sum','go_api/Dockerfile','docker-compose.yml']}
    if args.phase=='score':
        if digest(lock)!=fingerprint or fingerprint!=side.read_text().strip():raise SystemExit('SHA-256 mismatch before launch')
        if not args.witness_url and args.commit_ref!='local_unlocked_timestamp':parser.error('Supply --witness-url for a public score')
        if args.local_experiment != (json.loads(manifest.read_bytes())['run_kind']==LOCAL):raise SystemExit('Cannot switch experiment mode')
        if not args.local_experiment and witness.read_text(encoding='utf8')!=witness_text():raise SystemExit('Witness inputs changed')
        pred=json.loads(lock.read_bytes())
        if pred['scoring_policy']['spec_sha256']!=digest(spec):raise SystemExit('Scoring specification changed')
        if pred['profile_sha256']!=digest(prof):raise SystemExit('Profile differs from lock')
        saved=json.loads(probe.read_bytes())
        measured=db_measurement(saved['healthy_miss'])
        if any(saved[k]!=v for k,v in measured.items()):raise SystemExit('DB measurement changed')
        iops=measured['measured_max_iops']
        delay=round(saved['measured_redis_offline_overhead_ms']*1000)
        if json.loads(manifest.read_bytes())!=settings(delay,iops) or infra.read_text()!=render_stack(args,delay,iops):raise SystemExit('Stack changed')
        target=urlsplit(pred['target'])
        if target.hostname!='127.0.0.1' or not target.port or target.path!='/api/order':raise SystemExit('Unexpected target')
        port=target.port
    else:
        if any(p.exists() for p in (lock,side,prof,manifest,probe,infra,low,witness)):raise SystemExit('Use an empty output directory')
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0))
            port=sock.getsockname()[1]
    binary=os.getenv('SYSSIM_BIN') or next((p for p in (ROOT/'target/release'/EXE,ROOT/'dist/syssim-v2.2.0'/EXE,ROOT/EXE) if p.is_file()),shutil.which('syssim'))
    if not binary or not shutil.which('docker'):raise SystemExit('Install SysSim and Docker Compose v2')
    project='syssimblind'+hashlib.sha256(str(out).encode()).hexdigest()[:12]
    env={**os.environ,'DB_POOL_MAX':str(args.pool_max),'REDIS_CLIENT_TIMEOUT_MS':str(args.redis_timeout_ms),'MAX_RETRIES':'0','RETRY_BUDGET_PCT':'100','DB_POOL_ACQUIRE_TIMEOUT_MS':str(args.acquire_timeout_ms),'BLIND_DB_PASSWORD':secrets.token_hex(20)}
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
    def samples(state):
        rows=[]
        for _ in range(10):
            start=time.monotonic()
            request=urllib.request.Request(url+'/api/order',headers={'X-SysSim-Probe':'miss'})
            with urllib.request.urlopen(request,timeout=2) as response:
                response.read()
                if response.headers['X-Cache-State']!=state:raise RuntimeError('unexpected cache state')
                row=dict(redis_us=int(response.headers['X-Redis-Us']),http_us=round((time.monotonic()-start)*1e6))
                if state=='miss':
                    row['db_us']=int(response.headers['X-Db-Us'])
                rows.append(row)
            time.sleep(max(0,1-(time.monotonic()-start)))
        return rows
    cmd=[binary,'blind-test','--run-kind',kind,'--scoring-profile',args.scoring_profile,infra,'--target-url',url+'/api/order','--step-rps','25']
    try:
        compose('up','-d','--build','--no-recreate')
        ready()
        with urllib.request.urlopen(url+'/config',timeout=3) as response:actual=json.load(response)
        if actual!=cfg:raise RuntimeError(f'Active config mismatch {actual}')
        if args.phase!='score':
            infra.write_text(render_stack(args,0))
            subprocess.run([*cmd,'--profile',HERE/'stack.prof',HERE/'blind.op','--low-rps',args.low_rps,'--high-rps',str(args.high_rps),'--calibration-only',low,'--calibrated-prof',prof],check=True)
            healthy=samples('miss')
            measured=db_measurement(healthy)
            iops=measured['measured_max_iops']
            try:
                compose('stop','-t','1','redis')
                offline=burst(url)
            finally:
                compose('start','redis')
                ready()
            def median(rows):return statistics.median(x['redis_us'] for x in rows)
            delay=max(0,round(offline['steady_state_redis_us']-median(healthy)))
            probe.write_text(json.dumps(dict(run_kind=kind,healthy_miss=healthy,**offline,measured_redis_offline_overhead_ms=delay/1000,**measured),indent=2))
            infra.write_text(render_stack(args,delay,iops))
            manifest.write_text(json.dumps(settings(delay,iops),indent=2))
            subprocess.run([*cmd,'--from-low',low,'--profile',HERE/'stack.prof',HERE/'blind.op','--low-rps',args.low_rps,
                            '--high-rps',str(args.high_rps),'--max-rps','900','--lock-only','--lock-out',lock,'--calibrated-prof',prof],check=True)
            if digest(lock)!=side.read_text().strip():raise RuntimeError('Commitment mismatch')
            if json.loads(lock.read_bytes())['scoring_policy']['spec_sha256']!=digest(spec):raise RuntimeError('Scorer does not match specification')
            if args.local_experiment:return 0
            witness.write_text(witness_text(),encoding='utf8')
            print(witness.read_text(encoding='utf8'),flush=True)
            print('SHA-256',digest(lock),flush=True)
            if args.phase=='lock':
                paths=' '.join(shlex.quote(os.path.relpath(p)) for p in (lock,side,prof,manifest,probe,infra,low,witness))
                print(f'git add -- {paths} && git commit -m "Precommit SysSim Docker prediction {digest(lock)}" -- {paths} && git push')
                return 0
        with ThreadingHTTPServer(('127.0.0.1',0),Control) as server:
            admin=f'http://127.0.0.1:{server.server_port}'
            threading.Thread(target=server.serve_forever,daemon=True).start()
            try:
                print('Reports in',out,flush=True)
                score=subprocess.call([*cmd,'--profile',prof,HERE/'blind.op','--score-from-lock',lock,
                      '--trials','10','--commit-ref',args.commit_ref or 'local_unlocked_timestamp',
                      *(['--witness-url',args.witness_url] if args.witness_url else []),
                      '--fault-trigger-url',admin+'/kill-cache','--fault-restore-url',admin+'/restore-cache',
                      '--json',out/(stem+'.json'),'--md',out/(stem+'.md')],timeout=1800)
                if score not in (0,1):raise SystemExit(score if score>0 else 1)
                report=record_verdict(out/(stem+'.json'),score,result,fingerprint,args.scoring_profile)
            finally: server.shutdown()
        if args.local_experiment:return score
        companions(report,binary,url,folder,result)
        return score
    finally:
        if not args.keep_up:
            try:
                compose('down','-v')
            except Exception as exc:
                if not result or not result['blind_test_verdict']:raise
                result['error_summary']=((result['error_summary'] or '')+' Cleanup failed: '+type(exc).__name__).strip()
                print(result['error_summary'],file=sys.stderr)

if __name__=='__main__':
    def stop(signum,frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM,stop)
    raise SystemExit(main())
