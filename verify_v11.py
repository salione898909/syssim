"""Run the inherited release suite and an independent loopback holdout."""
import ast, hashlib, json, os, subprocess, tempfile, traceback, urllib.request
from pathlib import Path
import yaml
import verify_v04 as g
import verify_v10 as old

v=g.v
stack=Path('benchmarks/blind_test_stack')
infra,prof,op=[stack/x for x in ('legacy.infra','stack.prof','blind.op')]
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def badges(tmp):
    g.say('Gate 33 | Neutral defaults, seeded quantiles, confidence and Markdown')
    g.run('cargo','test','--locked','-p','syssim-core','lognormal_quantiles_and_neutral_rng',env={'RUSTFLAGS':'-D warnings'})
    for label,badge in [('catalog_estimate','ESTIMATE'),('telemetry_ingested','TELEMETRY'),('empirical_calibrated','CALIBRATED')]:
        p=tmp/(label+'.prof')
        p.write_text(prof.read_text().replace('catalog_estimate',label))
        args=[infra,'--profile',p,op]
        confidence='INGESTED_TELEMETRY' if badge=='TELEMETRY' else badge
        assert 'Confidence: '+confidence in g.cli('run',*args)
        assert 'Confidence: '+confidence in g.cli('capacity',*args,'--min-rps','100','--max-rps','500','--steps','4')
        md=tmp/'diff.md'
        assert 'Confidence: '+confidence in g.cli('diff',infra,*args,'--md',md)
        assert '**Model confidence** ['+badge+']' in md.read_text()
        text=g.cli('tui',*args,'--snapshot','120x36')
        assert '['+badge+']' in text and all(ch=='\n' or 32<=ord(ch)<=126 for ch in text)
        (v/f'tui_v11_{badge.lower()}.txt').write_text(text)
    g.say('Studio badge assertions ran in the inherited offline Chromium tests.')
def blind():
    g.say('Gate 34 | Fresh loopback process, precommit, holdouts and recovery')
    g.run('cargo','build','--locked','--release','-p','syssim-live','--bin','ref_server')
    lock=v/'blind_prediction.lock.json'
    digest=Path(str(lock)+'.sha256')
    fitted=v/'blind_calibrated.prof'
    report=v/'blind_test_report.json'
    md=v/'blind_test_report.md'
    for p in (lock,digest,fitted,report,md): p.unlink(missing_ok=True)
    server=subprocess.Popen(['target/release/ref_server'],stdout=subprocess.PIPE,text=True,env={**os.environ,'SYSSIM_WITNESS':str(digest.resolve())})
    try:
        url=server.stdout.readline().strip()
        assert url.startswith('http://127.0.0.1:')
        args=['blind-test','--scoring-profile','v13-audit',infra,'--profile',prof,op,'--target-url',url+'/api/order','--low-rps','80,120,160','--high-rps','480','--max-rps','900','--fault-trigger-url',url+'/admin/kill-cache','--fault-restore-url',url+'/admin/restore-cache','--lock-out',lock,'--calibrated-prof',fitted,'--json',report,'--md',md]
        g.cli(*args)
        with urllib.request.urlopen(url+'/health',timeout=3) as response: assert response.read()==b'on'
    finally:
        server.terminate()
        witness=server.communicate(timeout=5)[0].strip()
    g.say('Server witness',witness)
    data=json.loads(report.read_text())
    pred=json.loads(lock.read_text())
    assert pred==data['prediction'] and data['verified'] and data['pass'] and data['valid']
    assert sha(lock)==digest.read_text().strip()==data['lock_sha256']
    assert witness=='before holdout request 1101: '+sha(lock)
    assert sha(fitted)==pred['profile_sha256']
    assert [p['rps'] for p in pred['low']]==[80,120,160]
    live=data['live']
    assert 160<=live['max_sustainable_rps']*.35
    for group in [pred,live]:
        assert group['sweep'][-1]['rps']>group['max_sustainable_rps']
        assert group['high']['rps']==group['fault']['rps']==480
    for name in ('high','fault'):
        assert abs(pred[name]['p99_us']/live[name]['p99_us']-1)<.25
    assert abs(pred['max_sustainable_rps']/live['max_sustainable_rps']-1)<.2
    g.cli('run',infra,'--profile',fitted,op)
    g.say(md.read_text())
def bundle(tmp):
    g.say('Gate 35 | Go syntax, Compose structure, Python and artifact checks')
    services=yaml.safe_load((stack/'docker-compose.yml').read_text())['services']
    assert services['redis']['image']=='redis:7-alpine' and services['postgres']['image']=='postgres:16-alpine'
    assert services['api']['ports']==['127.0.0.1::8080']
    ast.parse((stack/'run_docker_blind_test.py').read_text())
    assert not g.run('gofmt','-l',stack/'go_api/main.go').strip()
    assert '2.2.0' in g.cli('--version')
    dest=Path('dist/syssim-v2.2.0')
    sums={line.split('  ',1)[1]:line[:64] for line in (dest/'SHA256SUMS.txt').read_text().splitlines()}
    assert {'syssim','syssim.exe','studio/index.html','editors/vscode/package.json','benchmarks/blind_test_stack/go_api/main.go'}<=set(sums)
    for name,digest in sums.items(): assert sha(dest/name)==digest
    g.say(len(sums),'release hashes verified. Windows, Docker and cloud deployment were not exercised.')
if __name__=='__main__':
    with (v/'v11.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                old.prev.release(tmp/'legacy.zip')
                old.extra(tmp)
                badges(tmp)
                blind()
                bundle(tmp)
            g.package(g.root.parent/'syssim-v1.1.zip','SysSim v1.1 gates 1-35 passed',15)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
