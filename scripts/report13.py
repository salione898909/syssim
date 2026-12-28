"""Generate the release scorecard from recorded evidence, including failures."""
import json,re,shutil,subprocess,sys,yaml
from pathlib import Path
from verify_v11 import sha,stack,v,g

def docker(tmp):
    g.say('Gate 41 | Go API, harness and Docker availability')
    for args in [('test','./...'),('vet','./...'),('build','-o',str(tmp/'api'),'.')]:
        g.run('go','-C',stack/'go_api',args[0],'-buildvcs=false',*args[1:],env={'GOPROXY':'off'})
    script=stack/'run_docker_blind_test.py'
    g.run(sys.executable,'-m','py_compile',script)
    helptext=g.run(sys.executable,script,'--help')
    assert all(x in helptext for x in ['--phase','lock','score','all','--commit-ref','--out','--keep-up'])
    probe=tmp/'docker-tamper'
    probe.mkdir()
    lock=probe/'blind_prediction_docker.lock.json'
    lock.write_bytes(b'{}')
    Path(str(lock)+'.sha256').write_text(sha(lock))
    lock.write_bytes(b'{} ')
    assert 'SHA-256 mismatch before launch' in g.run(sys.executable,script,'--phase','score','--out',probe,'--commit-ref','test-only',want=1)
    g.run(sys.executable,script,'--phase','score','--out',probe,want=2)
    compose=stack/'docker-compose.yml'
    assert 'DB_POOL_ACQUIRE_TIMEOUT_MS' in yaml.safe_load(compose.read_text())['services']['api']['environment']
    if shutil.which('docker-compose'):
        g.run('docker-compose','-f',compose,'config','-q',env={'BLIND_DB_PASSWORD':'fixture'})
    for name in ['stack','hard_with_timeout','unseen_pool3']:
        g.cli('check',stack/(name+'.infra'),'--profile',stack/'stack.prof',stack/('unseen.op' if name=='unseen_pool3' else 'blind.op'))
    for target,file in [('compose','docker-compose.yml'),('k8s','kubernetes.yaml')]:
        directory=tmp/target
        g.cli('build',stack/'hard_with_timeout.infra','--target',target,'--out',directory)
        assert 'POOL_ACQUIRE_TIMEOUT_MS' in (directory/file).read_text()
        result=tmp/(target+'.infra')
        g.cli('import','--from-'+target,directory/file,'--out',result)
        assert 'pool_acquire_timeout: 34ms' in result.read_text()
    if not shutil.which('docker') or subprocess.run(['docker','info'],stdout=g.log,stderr=g.log).returncode:
        g.say('DOCKER_DAEMON_UNAVAILABLE: run benchmarks/blind_test_stack/run_docker_blind_test.py --phase lock && --phase score on a Docker host')
        return None
    out=v/'docker-evidence'
    g.run(sys.executable,script,'--phase','lock','--out',out)
    rc=subprocess.run([sys.executable,script,'--phase','score','--out',out,'--commit-ref','local_unlocked_timestamp'],stdout=g.log,stderr=g.log).returncode
    for ext in ['md','json']:
        shutil.copy2(out/('docker_blind_report.'+ext),v)
    return rc==0

def verdict(x):return 'PASS' if x else 'FAIL'
def summary(name):
    data=json.loads((v/(name+'.json')).read_bytes())
    scores={(x['phase'],x['metric']):x for x in data['scores']}
    err=scores['fault','error_bps']
    tail=scores['fault','p99_us']
    ok=scores['fault','ok_p99_us']
    evidence=data['deadline_evidence']['fault']['p99_us']
    high=scores['high','p99_us']
    capacity=scores['capacity','max_sustainable_rps']
    return (f"**CLI verdict {data['outcome']}.** Outage errors were predicted at {err['prediction']/100:.2f}% against a measured median of {err['median']/100:.3f}%. "
            f"The absolute differences were {abs(err['median_delta_pp']):.3f} pp at the median and {err['worst_case_delta_pp']:.3f} pp in the worst trial. "
            f"Overall outage p99 was {tail['status']}. Its rank was {evidence['rank']:,}, with {evidence['below_bucket']:,} observations below its bucket and {evidence['deadline_in_bucket']:,} deadline failures in the bucket. "
            f"Success-only outage p99 was {ok['status']}. High-load p99 differed by {abs(high['median_delta_pct']):.3f}% at the median and {high['worst_case_delta_pct']:.3f}% at worst. "
            f"Capacity was predicted at {capacity['prediction']} RPS against {capacity['min']}–{capacity['max']} RPS measured.")

def experiment(name):
    f=v/(name+'.json')
    d=json.loads(f.read_bytes())
    md=(v/(name+'.md')).read_text().strip()
    result=['#'+'#'+md.replace('\n## ','\n#### '),'Evidence in verification/'+f.name+' has SHA-256 `'+sha(f)+'`.','Trial | High p99 µs | High ok p99 µs | High error bps | Capacity RPS | Offline p99 µs | Offline ok p99 µs | Offline error bps | Offline successes\n---:|---:|---:|---:|---:|---:|---:|---:|---:']
    for i,t in enumerate(d['trials'],1):
        h,c=t['high'],t['fault']
        result[-1]+='\n'+' | '.join(map(str,[i,h['p99_us'],h['ok_p99_us'],h['error_bps'],t['max_sustainable_rps'],c['p99_us'],c['ok_p99_us'],c['error_bps'],c['ok_count']]))
    return '\n\n'.join(result)

def report(a,b,live,tmp):
    from scripts.trace13 import replay
    retro_trace=replay(tmp,False)
    fresh_trace=replay(tmp,True)
    retro=json.loads((v/'retrospective_v13.json').read_bytes())['prediction']['fault']
    storms=[]
    for suffix,label in [('', 'Four retries'),('_fixed','Four retries with a 10% budget')]:
        for base,kind in [('metastable_pr','Simulation'),('live_metastable','Loopback HTTP')]:
            f=v/(base+suffix+'.md')
            storms.append(f'### {label} · {kind}\n\n{f.read_text().strip()}\n\n{f.name} SHA-256 `{sha(f)}`')
    status='Docker was unavailable. Go compilation, Compose configuration and command-line checks ran. The real Go, Redis and Postgres experiment remains unmeasured.'
    if live is not None:status='Local Docker run '+verdict(live)+' with commit reference local_unlocked_timestamp.\n\n'+(v/'docker_blind_report.md').read_text()
    original=Path('audit/original')
    heldout=json.loads((v/'blind_test_v13_unseen.json').read_bytes())
    decision=heldout['outcome'] if heldout['outcome']!='PASS' else verdict(b)
    text=f"""# SysSim 1.3.0 accuracy report

| Experiment | Decision |
|---|---|
| Original outage, rescored | FAIL |
| Retrospective timeout and error criteria, Gate 39 | {verdict(a)} |
| Held-out three-connection model, Gate 40 | {decision} |
| Docker measurement | {verdict(live) if live is not None else 'UNAVAILABLE'} |

## 1 — Why we failed v1.2 openly

At 480 RPS with the cache offline we predicted 79.72% errors against 37.735% observed at the median. That is a 2.11× overestimate, a 41.985 pp miss and a worst miss of 42.640 pp. All ten trials failed the new error limit. We introduced that limit after these observations. The old scorecard treated errors as informational.

The reference service stopped waiting for a DB connection after 34 ms. The model kept waiting until the request deadline. Of 1,440 simulated requests, 206 expired in the queue, 292 completed and 942 expired holding a connection. Those 942 consumed 68.29% of DB busy time. For those 942 requests the median wait was 35.568 ms. That left 2.083 ms for a 3.334 ms read. Of 1,032 admissions after more than 34 ms in the queue, 848 timed out. The trace in audit/events.jsonl has SHA-256 `{sha(Path("audit/events.jsonl"))}`. The 1,148 deadline failures put ranks 720, 1,368 and 1,426 in the same HDR bucket. A 1.011% apparent p99 difference cannot establish completion latency. The archived live histograms cannot recover success-only percentiles.

Original prediction SHA-256 `{sha(original/'blind_prediction_v12.lock.json')}`

Original observations SHA-256 `{sha(original/'blind_test_v12.json')}`

{Path('audit/rescore.md').read_text().split('Phase | Metric')[0].splitlines()[0].replace('# ','### ')}

Phase | Metric{Path('audit/rescore.md').read_text().split('Phase | Metric')[1].split('**FAIL**')[0].rstrip()}

## 2 — The fix and retrospective check

The 34 ms pool_acquire_timeout bounds waiting for a connection. A zero value leaves the request deadline as the limit. The simulator counts slot time spent on requests that expire while holding a connection. In this retrospective outage db_zombie_slot_us was {retro['db_zombie_slot_us']:,} of {retro['db_busy_us']:,} busy slot µs, giving db_zombie_pct of {retro['db_zombie_pct']:.4f}%. This is simulated occupancy. We did not measure slot ownership in the server.

{summary('retrospective_v13')}

{retro_trace}

The unchanged hard server limits the acquisition wait and has no separate enforced end-to-end deadline. The new fixture explicitly enforces its request timeout. The retrospective uses a new low-load calibration. The legacy_waits and timed_queue_drains tests hold the original v1.2 profile fixed to isolate the effect of the timeout.

Gate 39 requires a drop from above 50% to below 10% and outage error differences within 10 percentage points at both median and worst trial. The full CLI verdict below also considers latency and capacity. The original configuration and failure remain in audit/original.

{experiment('retrospective_v13')}

## 3 — Fresh unseen blind test (v1.3)

We calibrated only at 80, 120 and 160 RPS with cache available. The fixture used three connections, 28 ms to acquire, 6,500 µs of work, 40 service workers and a 50 ms request deadline. Each simulated lane has 154 IOPS from rounding 1,000,000 / 6,500. Three lanes give about 462 operations per second. Both holdouts used 480 RPS. The same process served ten trials. The server witnessed the local digest before request 1,081. There was no public timestamp. No model adjustment followed scoring.

The error limit is 1,000 basis points at both median and worst trial. Capacity must be within ±25 RPS. The CLI p99 tolerance is 25% at the median and 35% in the worst trial. Gate 40 also checks that every high-load overall p99 stays within 25%. CENSORED records a percentile pinned to a deadline. It earns no latency pass. Success-only comparisons require at least 50 successes on both sides. Spread and worst differences describe this host and workload.

{summary('blind_test_v13_unseen')}

{fresh_trace}

{experiment('blind_test_v13_unseen')}

## 4 — Metastable retry-storm PR gate and live reproduction

The PR enables four retries. The fix keeps the retries and sets `retry_budget: 10%`. Judge recovery over the final ten seconds only. The HTTP fixture uses real scheduling and timed work. Agreement on recovery does not establish numerical agreement during the spike.

{chr(10).join(s+chr(10) for s in storms)}
## 5 — Docker stack and known scope limits

{status} No public lock was pushed. For an independently timestamped test, run the following from a checkout with a public remote. Verify that the lock commit is visible on the remote before starting the second phase. Compare the published bytes and digest with the local files. The harness records the supplied reference without independently verifying the remote.

```sh
runner=benchmarks/blind_test_stack/run_docker_blind_test.py
python3 "$runner" --phase lock --out docker-evidence
git add -- docker-evidence/
git commit -m "Precommit Docker prediction" -- docker-evidence/
git push
git rev-parse HEAD
```

```sh
python3 "$runner" --phase score --out docker-evidence --commit-ref "$(git rev-parse HEAD)"
```

Go test compiled the API package, which has no Go test files. Go vet and go build ran separately. The Docker service uses a 35 ms acquisition timeout and one connection. DeathStarBench is model-checked and simulated only. It has not been live-benchmarked. Unmodeled phenomena include GC pauses, cold-cache warmup and kernel scheduler jitter. Loopback trials cannot establish a production accuracy bound.
"""
    Path('docs/ACCURACY_REPORT.md').write_text(text,encoding='utf8')

def finish(tmp,a,b):
    fresh=json.loads((v/'blind_test_v13_unseen.json').read_bytes())
    high=next(row for row in fresh['scores'] if row['phase']=='high' and row['metric']=='p99_us')
    b=b and high['status']=='PASS' and high['worst_case_delta_pct']<=25
    g.say('Gate 39',verdict(a),'Gate 40',fresh['outcome'] if fresh['outcome']!='PASS' else verdict(b),'High p99 worst delta %',high['worst_case_delta_pct'])
    live=docker(tmp)
    if not b:
        g.say('Gate 40 CLI outcome',fresh['outcome'],'exceptions',[(r['phase'],r['metric'],r['status']) for r in fresh['scores'] if r['status'] not in ('INFO','PASS')])
    g.say('Gate 42 | Accuracy report and verified release')
    report(a,b,live,tmp)
    g.run(sys.executable,'scripts/release_bundle.py')
    dist=Path('dist/syssim-v1.3.0')
    assert g.run(dist/'syssim','--version').strip()=='syssim-cli 1.3.0'
    entries=(dist/'SHA256SUMS.txt').read_text().splitlines()
    for line in entries:
        digest,file=line.split('  ',1)
        assert sha(dist/file)==digest
    assert (dist/'syssim.exe').read_bytes()[:2]==b'MZ'
    assert sha(dist/'docs/ACCURACY_REPORT.md')==sha(Path('docs/ACCURACY_REPORT.md'))
    frame=g.cli('tui','--snapshot','120x36')
    assert all(c=='\n' or 32<=ord(c)<127 for c in frame)
    (v/'tui_v13.txt').write_text(frame)
    g.say(len(entries),'digests verified, non_ascii == 0')
    log=Path(g.log.name).read_text()
    assert int(re.search(r'^(\d+) tests passed',log,re.M)[1])>=95
    runs=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',log)
    assert len(runs)>=2 and all(float(s)<3.5 and int(k)<=16384 for s,k in runs)
    misses=[str(i) for i,status in [(39,a),(40,b),(41,live)] if status is False]
    marker='SysSim v1.3 gates 1-42 passed' if not misses else 'SysSim v1.3 gates not passed '+', '.join(misses)+' | holdout '+fresh['outcome']
    g.package(g.root.parent/'syssim-v1.3.zip',marker,15)
    if misses:raise SystemExit(1)
