"""Run all gates, or --check for cross-platform source integrity."""
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import sys
from zipfile import ZipFile

ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT))
SPEC='bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103'
EVIDENCE='dc6ccecc9c3920a309600f1ae4d4650a1696ee652597e51450010db1c66aba17'
REPO='https://github.com/salione898909/syssim'

def check():
    if not __debug__:raise RuntimeError('Enable assertions')
    assert hashlib.sha256(Path('docs/SCORING_SPEC_V14_1.md').read_bytes()).hexdigest()==SPEC
    files=list(Path('crates/syssim-tui/src').rglob('*.rs'))
    assert files and all(all(b in (10,13) or 32<=b<=126 for b in p.read_bytes()) for p in files)
    digest=hashlib.sha256()
    for p in sorted(Path('docker-evidence').rglob('*'), key=lambda p: p.as_posix()):
        if p.is_file():digest.update(p.as_posix().encode()+b'\0'+hashlib.sha256(p.read_bytes()).digest())
    assert digest.hexdigest()==EVIDENCE,f"Original Docker evidence changed: expected {EVIDENCE}, got {digest.hexdigest()}"
    for directory, expected in {'third-party-bench/evidence-v161':'5367ac16ec57de18445715deabd5199cbf98861802192871f57f0c606f97f7eb','docker-v151-b': 'e8b47b35802ceab8e56cecce7bd1edc5fa49fb236555f7af82266f3f0ee407a0', 'docker-v160-c': '9c712d7a41db2b76b1dee7afcbf6945ebae54a5b431ac7f23d4dd5cd4d807ae6', 'third-party-bench/evidence': '52f44c7e1bc3bc345522e3bf197c9a93f128006e44ca32c89d3b019665ca2998'}.items():
        tree=hashlib.sha256()
        for p in sorted(Path(directory).rglob('*'),key=lambda p:p.as_posix()):
            if p.is_file():tree.update(p.as_posix().encode()+b'\0'+hashlib.sha256(p.read_bytes()).digest())
        assert tree.hexdigest()==expected,f"{directory}: expected {expected}, got {tree.hexdigest()}"
    print('non_ascii == 0 | original evidence intact | scoring SHA-256',SPEC)

def replay(tmp):
    from scripts.audit15 import evidence,infra,profile,read,stack,v,g,sha,commitment
    probe=evidence/'docker_prelock_probe.json'
    healthy=read(probe)['healthy_miss']
    residual=statistics.median(x['http_us'] for x in healthy)-12000-statistics.median(x['redis_us'] for x in healthy)
    iops=round(1_000_000/residual)
    assert (residual,iops)==(5451,183)
    model=tmp/'residual.infra'
    model.write_text(infra.read_text().replace('pool_max:','pool_discipline: random pool_max:').replace('max_iops: 300',f'max_iops: {iops}'))
    op=tmp/'outage.op'
    op.write_text((stack/'blind.op').read_text().replace('450rps','480rps\n chaos at 0s kill hot for 3s'))
    dest=tmp/'retro151'
    g.cli('external-test','lock',model,'--profile',profile,op,'--alias','fixture','--event-type','cache_outage','--consent-recorded','--out',dest)
    prediction=read(dest/'external_lock.json')['prediction']
    assert [prediction[k] for k in ['error_bps','ok_p50_us','ok_p99_us','ok_count','db_zombie_slot_us','db_busy_us','p99_censored']]==[6500,38655,49855,504,285535,3007105,True]
    median=statistics.median(x['fault']['error_bps'] for x in read(evidence/'docker_blind_report.json')['trials'])
    delta=(prediction['error_bps']-median)/100
    result=dict(label='RETROSPECTIVE — NOT A BLIND PASS',original_lock=commitment,healthy_probe_sha256=sha(probe),
                healthy_residual_us=residual,max_iops=iops,pool_discipline='random',seed=577,prediction=prediction,median_error_delta_pp=delta)
    (v/'retrospective_v151.json').write_text(json.dumps(result,indent=2)+'\n')
    doc=Path('docs/ACCURACY_REPORT.md').read_text().split('## 7 —')[1]
    assert all(x in doc for x in [result['label'],'183 IOPS','38.655 ms','49.855 ms','504','65.00%',f'{delta:+.3f} pp'])
    for block in re.findall(r'```bash\n(.*?)```',doc,re.S):
        script=tmp/'launch.sh'
        script.write_text(block)
        g.run('bash','-n',script)
    g.say(result)

def installer(tmp):
    from scripts.audit15 import g,sha
    g.run('bash','-n','install.sh')
    for name in ('install.sh','install.ps1'):
        s=Path(name).read_text()
        assert REPO+'/releases/latest/download' in s and 'SYSSIM_VERSION' in s and 'SHA256SUMS.txt' in s
        if name.endswith('ps1'):assert s.index('Get-FileHash -Algorithm SHA256')<s.index('Expand-Archive')
    # Exercise both download paths without accessing a live release.
    mock=tmp/'mock-bin'
    mock.mkdir()
    curl=mock/'curl'
    curl.write_text('''#!/usr/bin/env bash
set -eu
while [[ "$1" != https://* ]]; do shift; done
[[ "$1" == "$EXPECTED_BASE/"* && "$2" == "-o" ]]
cp "$FIXTURE/${1##*/}" "$3"
''')
    curl.chmod(0o755)
    archive=tmp/'syssim-linux-x86_64.tar.gz'
    g.run('tar','-czf',archive,'-C','target/release','syssim')
    (tmp/'SHA256SUMS.txt').write_text(sha(archive)+'  '+archive.name+'\n')
    home=tmp/'user'
    env=dict(PATH=str(mock)+':'+os.environ['PATH'],HOME=str(home),FIXTURE=str(tmp),SYSSIM_LOCAL_DIR='')
    for version,path in [('', 'latest/download'),('v2.2.0','download/v2.2.0')]:
        env.update(SYSSIM_VERSION=version,EXPECTED_BASE=REPO+'/releases/'+path)
        g.run('bash','install.sh',env=env)
        assert sha(home/'.local/bin/syssim')==sha(Path(g.sim))
    archive.write_bytes(b'invalid')
    assert 'Checksum mismatch' in g.run('bash','install.sh',env=env,want=1)
    assert sha(home/'.local/bin/syssim')==sha(Path(g.sim))

def production(tmp):
    import yaml
    from scripts.audit15 import g,sha,v,stack
    g.say('Gate 59 | package metadata, legal and trust documents')
    check()
    packages=json.loads(g.run('cargo','metadata','--no-deps','--locked','--format-version','1'))['packages']
    assert len(packages)==15 and all(p['version']=='2.2.0' and p['license']=='MIT' and p['repository']==REPO and p['homepage'] is None for p in packages)
    for file in ['LICENSE','CONTRIBUTING.md','SECURITY.md']:assert Path(file).stat().st_size>100
    g.cli('init',tmp/'quickstart')
    demo=tmp/'quickstart'
    g.cli('sim',demo/'cluster.infra','--profile',demo/'api.prof',demo/'load.op')
    g.say('Gate 60 | direct DB header, healthy-only median, explicit override and witness integrity')
    src=(stack/'go_api/main.go').read_text()
    assert src.index('dbStart = time.Now()')<src.index('conn.QueryRowContext')<src.index('if probe && err == nil')<src.index('Set("X-Db-Us"')<src.index('"/api/storm"')
    g.run(sys.executable,'verification/test_docker_audit.py','-v')
    g.say('Gate 61 | pre-lock residual replay')
    replay(tmp)
    g.say('Gate 62 | workflow structure and native packaging')
    ci,release=[yaml.load(Path('.github/workflows/'+name+'.yml').read_text(),Loader=yaml.BaseLoader) for name in ('ci','release')]
    assert 'pull_request' in ci['on'] and 'main' in ci['on']['push']['branches']
    os_set=set(ci['jobs']['workspace']['strategy']['matrix']['os']); assert {'ubuntu-latest','windows-latest'}<=os_set and bool(os_set&{'macos-latest','macos-15','macos-15-intel'}) and len(os_set)==3
    assert 'workflow_dispatch' in release['on'] and 'v*.*.*' in release['on']['push']['tags']
    targets=release['jobs']['build']['strategy']['matrix']['include']
    assert {x['target'] for x in targets}=={'x86_64-unknown-linux-gnu','x86_64-pc-windows-msvc','aarch64-apple-darwin','x86_64-apple-darwin','aarch64-unknown-linux-gnu'}
    pub=release['jobs']['publish']
    assert pub['permissions']['contents']=='write' and 'softprops/action-gh-release@v2' in str(pub)
    assert all(x['asset'] in str(pub) for x in targets) and 'sha256sum -c SHA256SUMS.txt' in str(pub)
    g.say('Gate 63 | verified installer, mock downloads and corrupt archive rejection')
    installer(tmp)
    g.say('Gate 64 | final archive, cross-build, memory and time')
    dist=Path('dist/syssim-v2.2.0')
    hashes={s[66:]:s[:64] for s in (dist/'SHA256SUMS.txt').read_text().splitlines()}
    assert {'syssim','syssim.exe','LICENSE','CONTRIBUTING.md','SECURITY.md'}<=hashes.keys()
    assert hashes['docs/SCORING_SPEC_V14_1.md']==SPEC
    assert hashes=={p.relative_to(dist).as_posix():sha(p) for p in dist.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    results=g.run(sys.executable,v/'stream.py')
    runs=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',results)
    assert len(runs)==2 and all(float(t)<3.5 and int(m)<=16384 for t,m in runs)
    check()
    g.say(len(hashes),'checksums verified | non_ascii == 0 | 10M seconds and KiB',runs)
    dest=tmp/'inherited64.zip'
    g.package(dest,'SysSim v2.2.0 | 64/64 engineering gates passed | fresh v2.2.0 witnesses pending',15)
    with ZipFile(dest) as z:
        assert not any({'target','.git','__pycache__','node_modules'}&set(Path(f).parts) for f in z.namelist())
        for file,digest in hashes.items():assert hashlib.sha256(z.read('syssim/'+dist.as_posix()+'/'+file)).hexdigest()==digest

if __name__=='__main__':
    os.chdir(ROOT)
    check()
    if sys.argv[1:]!=['--check']:
        if len(sys.argv)>1:raise SystemExit('Use --check or no arguments')
        from verify_v15 import main
        main()
