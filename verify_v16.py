"""Run all inherited verification and v1.6 engineering gates. No public deployments."""
import sys,traceback,tempfile,json,hashlib,shutil,statistics,os
from pathlib import Path
from zipfile import ZipFile
from verify_v15 import g,v,regress,complete
from scripts.audit151 import check,SPEC
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def launch(tmp):
    g.say('Gate 65 | frozen protocol, exploit, missing latencies and max-iops')
    g.run(sys.executable,'verification/p0_16.py')
    check()
    g.say('Gate 66 | preserved Docker history and commitments')
    assert not Path('docker-v151-a/stack.infra').exists()
    assert sha('docker-v151-b/attempt_log.jsonl')=='e338ea09bd165a99820418496fc9b756fb792a5285bf6a469ca5661682eeaf14'
    for folder in map(Path,['docker-evidence','docker-v151-b']):
        data=json.loads((folder/'docker_blind_report.json').read_bytes())
        assert data['outcome']=='FAIL' and data['lock_sha256']==sha(folder/'blind_prediction_docker.lock.json')
        assert data['lock_sha256'] in (folder/'WITNESS_POST.md').read_text()
    g.say('Gate 67 | raw cancellation evidence and opt-in cost')
    records=list(map(json.loads,(v/'pq_audit16.jsonl').read_text().splitlines()))
    for name,n,expected in [('control',0,93),('queued',0,372.5),('running',20,2770)]:
        rows=[r for r in records if r['case']==name]
        assert len(rows)==20 and sum(r['before_pid']!=r['after_pid'] for r in rows)==n
        assert statistics.median(r['next_select_us'] for r in rows)==expected
    assert 'reconnect_after_cancel ... ok' in g.run('cargo','test','-p','syssim-core','--locked','--test','physics15')
    g.say('Gate 68 | cache-only burst and local experiment isolation')
    g.run(sys.executable,'verification/test_docker_audit.py','-v')
    g.say('Gate 69 | all presets, Compose, doctor, diff and check including rejection')
    g.run(sys.executable,'verification/cli16.py')
    g.say('Gate 70 | public witness staging only, no live verdict')
    g.run('bash','-n','scripts/witness16.sh')
    g.run(sys.executable,'-m','py_compile','third-party-bench/run.py')
    pin=json.loads(Path('third-party-bench/UPSTREAM_PIN.json').read_bytes())
    assert len(pin['commit'])==40 and pin['repository']+'.git#'+pin['commit'] in Path('third-party-bench/compose.yml').read_text()
    cmd=['docker-compose'] if shutil.which('docker-compose') else ['docker','compose']
    g.run(*cmd,'-f','third-party-bench/compose.yml','config','-q',env=dict(BENCH_DB_PASSWORD='test',BENCH_JWT='test'))
    g.say('Gate 71 | offline VSIX and Studio')
    from xml.etree import ElementTree as ET
    d=Path('dist/syssim-v1.6.0')
    with ZipFile(d/'syssim.vsix') as z:
        assert z.testzip() is None
        for xml in ['extension.vsixmanifest','[Content_Types].xml']:ET.fromstring(z.read(xml))
        assert json.loads(z.read('extension/package.json'))['version']=='1.6.0'
        assert z.read('extension/extension.js')==Path('editors/vscode/extension.js').read_bytes()
    assert (d/'studio/index.html').stat().st_size>1000000
    g.say('Gate 72 | installer, platforms, workflow and release assets')
    import yaml
    for file in Path('.github/workflows').glob('*.yml'):yaml.safe_load(file.read_text())
    workflow=Path('.github/workflows/release.yml').read_text()
    for asset in ['linux-x86_64','linux-aarch64','windows-x86_64','macos-aarch64','syssim.vsix','SysSim-Studio.html','syssim.rb','SHA256SUMS']:assert asset in workflow
    g.run('bash','-n','install.sh')
    g.say('Gate 73 | archive digest coverage and release evidence')
    hashes={s[66:]:s[:64] for s in (d/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(d).as_posix():sha(p) for p in d.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    assert hashes['docs/SCORING_SPEC_V14_1.md']==SPEC
    for doc in ['docs/WITNESS_16.md','docs/LAUNCH_POSTS.md','docs/ACCURACY_REPORT.md','docs/EXTERNAL_SCORING_PROTOCOL.md']:assert hashes[doc]==sha(doc)
    g.say('Verified',len(hashes),'of',len(hashes),'SHA256SUMS entries')
    g.say('Gate 74 | ZIP CRC, source, both native binaries and history')
    dest=g.root.parent/'syssim-v1.6.0.zip'
    g.package(dest,'SysSim 1.6.0 candidate | archive staged | public trials pending',15)
    with ZipFile(dest) as z:
        for f,h in hashes.items():assert hashlib.sha256(z.read('syssim/'+d.as_posix()+'/'+f)).hexdigest()==h
        for f in ['verify_v16.py','third-party-bench/run.py','docker-v151-b/attempt_log.jsonl','docker-evidence/attempt_log.jsonl']:assert z.read('syssim/'+f)==Path(f).read_bytes()
    g.say('74/74 engineering gates passed | no live Docker or upstream accuracy claim')
if __name__=='__main__':
    if not __debug__:sys.exit('Assertions required')
    with (v/'v16.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                complete(tmp)
                launch(tmp)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
