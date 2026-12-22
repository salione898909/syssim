"""Construct the report directly from locked evidence and check the staged release."""
from pathlib import Path
import json,re,sys,shutil,os
from verify_v11 import v,sha,g,stack
from scripts.matrix14 import read,spec
from scripts.report13 import experiment

def section(name):
    stem='blind_test_v14_'+name
    data=read(v/(stem+'.json'))
    fault=data['prediction']['fault']
    scores={(row['phase'],row['metric']):row for row in data['scores']}
    rate=scores['fault','error_bps']
    detail=rate['gate']
    title='A · Heavy queueing' if name=='pool2' else 'B · Delayed cache failure'
    message=f"""### {title}

**{data['outcome']}** on ten trials. Predicted outage errors were {rate['prediction']/100:.2f}% against {rate['median']/100:.3f}% at the median. The median limit was {detail['limit']:.0f} bps and the signed margin was {detail['margin']:+.2f} bps. The tightest individual margin was {detail['worst']:+.2f} bps. Negative margins miss the band. The independent missed-outage rule also applies.

Simulated db_zombie_pct was {fault['db_zombie_pct']:.4f}%. Cache failure delay summed across requests was {fault['cache_offline_overhead_us']:,} µs. The fixture configuration and SHA-256 sidecar are in verification/v14_{name}_config.json and verification/v14_{name}.sha256.

"""
    if name!='pool2':
        e=data['deadline_evidence']['fault']['p99_us']
        stop=e['below_bucket']+e['deadline_in_bucket']
        message+=f"**Rank sensitivity.** The p99 bucket had {e['below_bucket']:,} observations below it and {e['deadline_in_bucket']} deadline failures inside it. Their sum was {stop:,}, compared with rank {e['rank']:,}. Overall p95 was {scores['fault','p95_us']['status']} and overall p99 was {scores['fault','p99_us']['status']}. The gap to the p99 censoring boundary was {abs(stop-e['rank'])} request. The same HDR bucket can therefore have different verdicts for different ranks. Check the success-only distribution alongside this result.\n\n"
        probe=read(v/'v14_redis_timeout_probe.json')
        message+=f"""The five serial pre-lock stopped-cache calls took {probe['stopped_http_us']} µs at 1 RPS, median {probe['median_us']:,} µs. These are end-to-end observations including application and DB work. The configured 10 ms penalty comes from the server flag. The probe checks that the full path paid the expected minimum, without isolating the network component.

"""
    return message+experiment(stem).replace('### Blind validation','#### Blind validation')

def report(live):
    p=Path('docs/ACCURACY_REPORT.md')
    old=p.read_text().split('## 4 —')[0].split('## 4.')[0]
    old=old.split('## 4 ')[0]
    ab=read(v/'ablation14.json')
    drift='CACHE_OFFLINE_TIMEOUT_DRIFT' in (v/'ablation14.md').read_text()
    from statistics import median
    errors=[t['fault']['error_bps'] for t in ab['trials']]
    pred=ab['prediction']['fault']['error_bps']
    def room(x):return min(1000,max(200,int(x/2+0.5)))-abs(pred-x)
    margin=min(map(room,errors+[median(errors)]))
    text=old+f"""## 4 — v1.4 preregistered matrix

The local scoring commit was `6e268d6bedd3c043395c62f7c24435fd7fff175c`. The protocol SHA-256 is `{sha(spec)}`. The model and fixture commit was `d220a78b4cde27aee4115c22df3cac8fef462548`. After freezing the experiment, the release parser gained a unitless zero spelling and zero overhead was omitted from standard simulation JSON for byte compatibility. Neither change alters request timing or scoring. The release binary replayed both locks and all saved trial scores offline. The server read each sidecar before its first holdout request. No local test has an independent public timestamp. Each configuration used a new process on the same host. A ten-trial range describes repeatability there, not variation across hosts.

Both configurations used 80, 120 and 160 RPS for calibration, 480 RPS online and offline, 25 RPS capacity steps, two DB slots, 40 service workers and a 50 ms deadline. A uses 5,800 µs work per slot, 172 IOPS per lane and a 24 ms acquisition timeout. B uses 5,000 µs, 200 IOPS per lane, 22 ms acquisition and 10 ms offline latency. The modeled injection window lasts three seconds. Requests reaching Redis after the simulated fault ends can see recovery while the server stays offline until the probe drains.

Read errors in basis points, where 100 bps equals one percentage point. Limits apply to the median and every individual trial separately. At zero observed errors the limit is 100 bps. Otherwise use half the observation rounded to the nearest integer with ties up and bounded to 200–1,000 bps. A zero prediction at 100 bps observed or more fails automatically. A censored offline p99 contributes no latency credit. A phase can still pass through successful p99 and error checks with at least 100 successes in every trial and the prediction. The allowed p99 differences are 25% at the median and 35% at worst.

{section('pool2')}

{section('redis_timeout')}

### Retrospective ablation of B

The ablation removed only offline_latency. It reused the saved low-load cohorts, reproduced the fitted profile byte for byte and issued no new HTTP requests. The zero-delay prediction was {ab['prediction']['fault']['error_bps']/100:.2f}% against the same {ab['observed_median_bps']/100:.3f}% observed. The signed error was {ab['delta_bps']/100:+.3f} pp. CACHE_OFFLINE_TIMEOUT_DRIFT {'fired' if drift else 'did not fire'}. The smallest margin against the v14 error limits was {margin/100:+.3f} pp. The change {'stayed within the error band' if margin>=0 else 'exceeded the error band'}. The drift diagnostic identifies a possible cause even when a tolerance check passes. This is a retrospective comparison separate from the blind result. Raw comparison SHA-256 `{sha(v/'ablation14.json')}`.

## 5 — Retry-storm recovery

The PR enables four retries. The fix keeps four and caps retries at 10% of primaries. The recovery verdict covers the final ten seconds only. The original v1.3 tables remain in audit/v13. The tables below are from this build.
"""
    for suffix,policy in [('', 'Four retries'),('_fixed','10% retry budget')]:
        for base,kind in [('metastable_pr','Simulation'),('live_metastable','Loopback HTTP')]:
            f=v/(base+suffix+'.md')
            text+=f"\n### {policy} · {kind}\n\n{f.read_text().strip()}\n\n{f.name} SHA-256 `{sha(f)}`\n"
    status='DOCKER_DAEMON_UNAVAILABLE. No live Docker measurements were collected. Go vet, build, Compose configuration, CLI and model checks ran.' if live is None else (v/'docker_blind_report.md').read_text()
    text+=f"""
## 6 — Docker and external validation

{status}

The Go API uses one DB connection, 35 ms acquisition, a 50 ms deadline and 10 ms Redis client timeouts by default. The harness calibrates online first. At 1 RPS it forces healthy misses and measures ten stopped-cache calls. It subtracts median Redis call durations, floors the difference at zero and rounds to microseconds. This excludes DB and application time. The harness writes the measured delay into the locked infrastructure copy. The report records supplied evidence links. It does not independently verify remote timestamps.

From a public checkout with a configured remote, use a fresh output directory.

```sh
runner=benchmarks/blind_test_stack/run_docker_blind_test.py
python3 "$runner" --phase lock --out docker-evidence
git add -- docker-evidence/
git commit -m "Precommit Docker prediction" -- docker-evidence/
git push
commit=$(git rev-parse HEAD)
```

Post docker-evidence/WITNESS_POST.md publicly as a GitHub issue comment or versioned Gist. Confirm the visible hashes, server time and edit history before measuring. Git author dates can be backdated and hosted text can be edited. Supply the actual permalink as WITNESS_URL.

```sh
python3 "$runner" --phase score --out docker-evidence --commit-ref "$commit" --witness-url "${{WITNESS_URL:?Set the published permalink}}"
```

DeathStarBench remains model-checked and simulated only. No independent production stack was measured. GC pauses, cold-cache warmup and kernel scheduler jitter remain unmodeled. The Windows executable was cross-compiled and inspected on Linux. Native Windows behavior was not exercised.
"""
    p.write_text(text)

def finish(tmp,results,live,patch=False):
    from scripts.check14 import verify,release_replay
    assert release_replay(tmp)==results
    for name in ("pool2","redis_timeout"):verify(name)
    g.say('Gate 45 | Docker evidence and Redis import round trips')
    assert '--witness-url' in g.run(sys.executable,stack/'run_docker_blind_test.py','--help')
    if not shutil.which('docker-compose'):g.run('docker','compose','-f',stack/'docker-compose.yml','config','-q',env={'BLIND_DB_PASSWORD':'fixture'})
    if live is None:g.say('DOCKER_DAEMON_UNAVAILABLE | structural checks only')
    for target,name in [('compose','docker-compose.yml'),('k8s','kubernetes.yaml')]:
        folder=tmp/('redis-'+target)
        g.cli('build',stack/'v14_unseen_redis_timeout.infra','--target',target,'--out',folder)
        imported=tmp/(target+'14.infra')
        g.cli('import','--from-'+target,folder/name,'--out',imported)
        assert 'offline_latency: 10ms' in imported.read_text()
    g.say('Gate 46 | Release and report')
    if not patch:report(live)
    for file in ['README.md','docs/ACCURACY_REPORT.md']:assert Path(file).read_text().startswith('> **Early Access')
    g.run(sys.executable,'scripts/release_bundle.py')
    version='1.4.1' if patch else '1.4.0-rc.1'
    dist=Path('dist/syssim-v'+version)
    assert g.run(dist/'syssim','--version').strip()=='syssim-cli '+version
    assert (dist/'syssim.exe').read_bytes()[:2]==b'MZ'
    hashes=(dist/'SHA256SUMS.txt').read_text().splitlines()
    for line in hashes:
        h,file=line.split('  ',1)
        assert sha(dist/file)==h
    for doc in [spec,Path('docs/ACCURACY_REPORT.md')]:assert sha(dist/doc)==sha(doc)
    frame=g.cli('tui','--snapshot','120x36')
    assert all(c=='\n' or 32<=ord(c)<127 for c in frame)
    (v/('tui_v14_1.txt' if patch else 'tui_v14.txt')).write_text(frame)
    log=Path(g.log.name).read_text()
    assert int(re.search(r'^(\d+) tests passed',log,re.M)[1])>=102
    runs=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',log)
    assert len(runs)>=2 and all(float(s)<4 and int(k)<=12288 for s,k in runs)
    g.say(len(hashes),'release digests verified, non_ascii == 0')
    missed=[i for i,ok in enumerate([*results,live],43) if ok is False]
    marker='SysSim v1.4 gates 1-46 passed (historical v1.2 FAIL and v1.3 Gate 40 INCONCLUSIVE preserved)' if not missed else f'SysSim v1.4 gates not passed {missed}. Original evidence preserved.'
    if patch:
        g.say(marker)
    else:g.package(g.root.parent/'syssim-v1.4.zip',marker,15)
    if missed:raise SystemExit(1)
