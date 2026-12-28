"""Offline v2.2.0 checks. Synthetic observations never enter the public ledger."""
import hashlib, json, sys
from pathlib import Path
from zipfile import ZipFile
import yaml
from verify_v161 import g, DIST, FROZEN, check


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def outage(tmp):
    base=Path('docker-v160-c')
    stack=Path('benchmarks/blind_test_stack')
    src=tmp/'closed.infra'
    src.write_text((base/'stack.infra').read_text().replace('redis on storage {','redis on storage { outage_mode: fail_closed '))
    for kind,manifest in [('compose','docker-compose.yml'),('k8s','kubernetes.yaml')]:
        g.cli('build',src,'--target',kind,'--out',tmp/'emitted')
        generated=tmp/(kind+'.infra')
        g.cli('import','--from-'+kind,tmp/'emitted'/manifest,'--out',generated)
        assert 'outage_mode: fail_closed' in generated.read_text()
    lock,profile=tmp/'prediction.json',tmp/'fit.prof'
    target='http://127.0.0.1:19999/api/order'
    g.cli('blind-test',src,'--profile',stack/'stack.prof',stack/'blind.op','--from-low',base/'low_cohorts.json',
          '--low-rps','80,120,160','--high-rps','480','--step-rps','25','--max-rps','900','--target-url',target,
          '--run-kind','retrospective','--lock-only','--lock-out',lock,'--calibrated-prof',profile)
    pred=json.loads(lock.read_bytes())
    fault=pred['fault']
    assert fault['error_bps']==10000 and fault['ok_count']==fault['db_busy_us']==0
    saved=tmp/'synthetic.json'
    trial={k:pred[k] for k in ['high','fault','max_sustainable_rps']}
    saved.write_text(json.dumps(dict(prediction=pred,lock_sha256=sha(lock),verified=True,trials=[trial])))
    out=tmp/'report.json'
    g.cli('blind-test',src,'--profile',profile,stack/'blind.op','--target-url',target,
          '--score-from-lock',lock,'--rescore',saved,'--scoring-profile','v14.1','--json',out,'--md',tmp/'report.md',want=1)
    data=json.loads(out.read_bytes())
    status={s['metric']:s['status'] for s in data['scores'] if s['phase']=='fault'}
    assert all(status[k]=='CENSORED' for k in ('ok_p50_us','ok_p95_us','ok_p99_us'))
    assert status['error_bps']=='PASS' and data['outcome']=='INCONCLUSIVE',data['outcome']
    drift=json.loads((base/'docker_blind_report.json').read_bytes())
    drift['prediction']['fault']['error_bps']=0
    for t in drift['trials']:t['fault']=fault
    saved.write_text(json.dumps(drift))
    g.cli('explain-drift','--infra',base/'stack.infra','--profile',base/'docker_calibrated.prof',
          '--blind-report',saved,'--md',tmp/'hypothesis.md','--json',tmp/'hypothesis.json')
    assert 'CACHE_FAIL_CLOSED_QUEUE' in (tmp/'hypothesis.json').read_text()
    g.say('Synthetic zero 2xx |',status,'|',data['outcome'],'| CACHE_FAIL_CLOSED_QUEUE')


def onboarding(tmp):
    data=[('api','web',8080),('db','mysql',3306),('cache','valkey',6379),('events','company/bus',9092)]
    env={'PGPOOL_MAX':'7','REDIS_TIMEOUT':'13ms','REDIS_ENABLED':'true','REDIS_OUTAGE_MODE':'fail_closed'}
    services={k:dict(image=i,ports=[p]) for k,i,p in data}
    services['api'].update(environment=env,deploy=dict(resources=dict(limits=dict(cpus='2',memory='512Mi'))))
    compose=tmp/'compose.yaml'
    compose.write_text(json.dumps(dict(services=services)))
    k8s=tmp/'workloads.yaml'
    docs=[]
    for k,i,p in data:
        container=dict(name=k,image=i,ports=[dict(containerPort=p)])
        if k=='api':
            container.update(env=[dict(name=n,value=v) for n,v in env.items()],resources=dict(limits=dict(cpu='2000m',memory='512Mi')))
        docs.append(dict(apiVersion='apps/v1',kind='Deployment',metadata=dict(name=k),spec=dict(template=dict(spec=dict(containers=[container])))))
    k8s.write_text(yaml.safe_dump_all(docs))
    for kind,path in [('compose',compose),('k8s',k8s)]:
        dest=tmp/kind
        g.cli('import','--from-'+kind,path,'--scaffold','--out',dest)
        src=dest/'cluster.infra'
        assert (dest/'README.md').exists()
        for key in ['cpu_cores: 2','536870912B','pool_max: 7','offline_latency: 13ms','outage_mode: fail_closed','events queue']:
            assert key in src.read_text(),(key,src.read_text())
        g.cli('run',src,'--profile',dest/'app.prof',dest/'outage.op')
    prom=tmp/'histogram.prom'
    prom.write_text(''.join('http_cpu_seconds_bucket{route="/",le="'+le+'"} '+n+'\n' for le,n in [('0.001','50'),('0.002','95'),('0.003','100'),('+Inf','100')])+'cache_hits_total 75\ncache_misses_total 25\nbackend_calls_total 250\n')
    for fmt,infra,path,keys in [('otel',g.i,'examples/telemetry/otel_flash_sale.json',['exclusive span','cpu_cost: 290us']),('prom',src,prom,['p50=1000us','p95=2000us','p99=2800us','inferred_cache_hit=75.00%','call_fanout=2.500'])]:
        prof,op=tmp/(fmt+'.prof'),tmp/(fmt+'.op')
        g.cli('ingest','--infra',infra,'--from-'+fmt,path,'--out-prof',prof,'--out-op',op)
        assert all(k in prof.read_text() for k in ['Confidence: INGESTED_TELEMETRY',*keys]),prof.read_text()
        g.cli('run',infra,'--profile',prof,op)
    md,html=tmp/'diff.md',tmp/'diff.html'
    g.cli('diff',g.prod,g.prod,*g.rules,'--md',md,'--html',html)
    action=yaml.safe_load(Path('action/action.yml').read_text())
    assert action['runs']['using']=='composite'
    g.run('bash','action/entrypoint.sh',env=dict(SYSSIM_BIN=g.sim,BASE_INFRA=str(g.prod),CANDIDATE_INFRA=str(g.prod),
          PROFILE=str(g.p),OP=str(g.lab),POLICY=str(g.policy),GITHUB_STEP_SUMMARY=str(tmp/'summary'),POST_PR_COMMENT='false'))
    for path in [md,html,tmp/'summary']:
        assert all(k in path.read_text() for k in ['circuit_open_rejects','max_queue_depth','max_consumer_lag_us','shed','Monthly cost','Policy PASS'])


def verify(tmp):
    g.say('Gate 79 | fail-closed Redis, HTTP 503, synthetic censoring and drift')
    g.run('cargo','test','--locked','-p','syssim-core','--test','production170','fail_closed','--','--nocapture')
    assert '1 passed' in g.run('cargo','test','--locked','-p','syssim-live','zero_2xx_probe')
    outage(tmp)
    g.say('Gate 80 | breaker epochs, recovery and admission at twice capacity')
    assert '1 passed' in g.run('cargo','test','--locked','-p','syssim-core','--lib','breaker_window')
    for name in ['storm','shedding','backpressure']:
        if name=='backpressure':g.say('Gate 81 | async checkout, delay, expiry and scenario assertions')
        assert '1 passed' in g.run('cargo','test','--locked','-p','syssim-core','--test','production170',name,'--','--nocapture')
    g.say('Gate 82 | scaffold, telemetry, HTML, Markdown and offline action')
    onboarding(tmp)
    g.say('Gate 83 | warmup, configurable cohorts, lock protection and manifests')
    assert 'redundant_homepage' not in g.run('cargo','check','--workspace','--locked')
    g.run(sys.executable,'verification/test_docker_audit.py','AuditTest.test_low_cohorts','-v')
    assert '--low-rps' in g.run(sys.executable,'benchmarks/blind_test_stack/run_docker_blind_test.py','--help')
    log=Path(g.log.name).read_text()
    assert 'before holdout request 1101:' in log and log.count('blocked before publishing, lock intact')>=6
    assert 'probe(&c, 20, 1, 1)' in Path('crates/syssim-live/src/blind.rs').read_text()
    assert 'outage_mode: fail_closed' in Path('third-party-bench/run.py').read_text()
    g.say('Gate 84 | final streaming floor, bundle, archive and historical bytes')
    check()
    g.run(sys.executable,'verification/stream.py')
    hashes={s[66:]:s[:64] for s in (DIST/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(DIST).as_posix():sha(p) for p in DIST.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    assert (DIST/'syssim').read_bytes().startswith(b'\x7fELF') and (DIST/'syssim.exe').read_bytes().startswith(b'MZ')
    with ZipFile(DIST/'syssim.vsix') as z:assert json.loads(z.read('extension/package.json'))['version']=='2.2.0'
    assert (DIST/'studio/index.html').stat().st_size>100000
    dest=tmp/'inherited84.zip'
    g.package(dest,'SysSim v2.2.0 local candidate | hosted CI and both public trials pending',15)
    with ZipFile(dest) as z:
        assert 'syssim/verify_v170.py' in z.namelist()
        assert not any(set(Path(n).parts)&{'.git','target','node_modules','__pycache__'} for n in z.namelist())
        for folder in FROZEN:
            for p in Path(folder).rglob('*'):
                if p.is_file():assert z.read('syssim/'+p.as_posix())==p.read_bytes()
        for name,h in hashes.items():assert hashlib.sha256(z.read('syssim/'+DIST.as_posix()+'/'+name)).hexdigest()==h
    g.say('84/84 local gates passed |',len(hashes),'of',len(hashes),'SHA256SUMS verified | non_ascii == 0 | no live Docker or hosted results')
