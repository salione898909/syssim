"""Final audit gates. All comparisons here are offline and use the original locks."""
import json,re,sys
from pathlib import Path
from verify_v11 import g,v,stack,sha

SPEC14='2391e7f86721fc3a0725e4c49d347193353eb57f14659909694ce6ed34f25962'
SPEC141='bf42916ac0ead0a674ffc11c60a191e2303b69ef5e4a0f41e80860f42fbbd103'
ARCHIVE={
    'pool2':('788a9cd7b362863ba79c6760d98f75dbe1b4b1a2291efa6f49aad41e8bc4dae3','088869785f799a7afce46b599ca37c41e3897d545e00398e70fc96b0a19eb358',2777,2968.5),
    'redis_timeout':('1ce96e894e72574b19f2e8111397bb99b82034e1ee993fab8565224cb28f1601','f32daf4f6c48e7f1364e9f8046d6e644c408dd65944e57a69026d454c9b492b6',2097,1919.5)
}

def score(name,expected):
    lock=v/f'blind_prediction_v14_{name}.lock.json'
    saved=v/f'blind_test_v14_{name}.json'
    assert (sha(lock),sha(saved))==expected[:2]
    original=json.loads(saved.read_bytes())
    assert original['outcome']=='PASS' and original['scoring_profile']=='v14'
    out=v/f'rescore_v14_1_{name}.json'
    md=out.with_suffix('.md')
    g.cli('blind-test',stack/f'v14_unseen_{name}.infra','--profile',v/f'calibrated_v14_{name}.prof',
          stack/'v14.op','--target-url',original['prediction']['target'],'--score-from-lock',lock,
          '--rescore',saved,'--scoring-profile','v14.1','--json',out,'--md',md)
    report=json.loads(out.read_bytes())
    assert report['source_sha256']==sha(saved) and report['lock_sha256']==sha(lock)
    assert report['scoring_policy']['spec_sha256']==SPEC141
    assert report['outcome']=='PASS' and report['retrospective'] and report['scoring_profile']=='v14.1'
    assert report['trials']==original['trials'] and report['prediction']==original['prediction']
    assert report['prediction']['scoring_policy']['spec_sha256']==SPEC14
    assert 'Retrospective comparison of a v14 lock under v14.1' in md.read_text()
    for phase in ['high','fault']:
        row=next(s for s in report['scores'] if s['phase']==phase and s['metric']=='error_bps')
        assert row['status']=='PASS' and row['gate']['severe_underprediction'] is False
        if phase=='fault':assert (row['prediction'],row['median'])==expected[2:]
        for obs in [row['median'],*(t[phase]['error_bps'] for t in report['trials'])]:
            assert obs<100 or row['prediction']*2>obs
    g.say(name,'historical v14 PASS preserved and retrospective v14.1 PASS',sha(out))

def audit(tmp):
    g.say('Gate 47 | Small outages, historical comparisons and dynamic TUI title')
    assert sha(Path('docs/SCORING_SPEC_V14.md'))==SPEC14
    assert sha(Path('docs/SCORING_SPEC_V14_1.md'))==SPEC141
    tests=g.run('cargo','test','--locked','-p','syssim-live','--lib','v141::',env={'RUSTFLAGS':'-D warnings'})
    for name in ['one_basis_point_fails','half_fails','above_half_passes','saved_medians','individual_outage_and_zero']:
        assert name+' ... ok' in tests
    g.say('Observed 200 bps | 1 and 100 FAIL (SEVERE_UNDERPREDICTION), 101 PASS')
    assert 'v14.1' in g.cli('blind-test','--help')
    # Generate a temporary retrospective lock from saved low-load data only.
    source=json.loads((v/'blind_prediction_v14_pool2.lock.json').read_bytes())
    low=tmp/'saved-low.json'
    low.write_text(json.dumps(source['low']))
    lock=tmp/'retrospective.lock.json'
    prof=tmp/'retrospective.prof'
    infra=stack/'v14_unseen_pool2.infra'
    op=stack/'v14.op'
    g.cli('blind-test',infra,'--profile',stack/'stack.prof',op,'--run-kind','retrospective',
          '--from-low',low,'--low-rps','80,120,160','--target-url',source['target'],
          '--high-rps','480','--lock-only','--lock-out',lock,'--calibrated-prof',prof)
    current=json.loads(lock.read_bytes())
    assert current['scoring_policy']['spec_sha256']==SPEC141 and current['scoring_policy']['profile']=='v14.1'
    assert current['high']==source['high'] and current['fault']==source['fault']
    msg=g.cli('blind-test',infra,'--profile',prof,op,'--target-url',source['target'],'--scoring-profile','v14',
              '--score-from-lock',lock,'--rescore',v/'blind_test_v14_pool2.json',want=2)
    assert 'unsupported scoring policy' in msg
    for name,expected in ARCHIVE.items():score(name,expected)
    for tab in ['overview','blast','optimize','policy','source','export','map']:
        frame=g.cli('tui','--tab',tab,'--snapshot','120x36')
        assert 'SYSSIM v1.4.1' in frame and 'v1.3' not in frame.splitlines()[0]
        assert all(c=='\n' or 32<=ord(c)<127 for c in frame)
        (v/f'tui_v14_1_{tab}.txt').write_text(frame)
    g.say('Seven TUI snapshots | SYSSIM v1.4.1 | non_ascii == 0')
    g.say('Gate 48 | Mocked Docker audit lifecycle, publication commitments and release integrity')
    g.run(sys.executable,'verification/test_docker_audit.py','-v')
    g.run(sys.executable,'scripts/release_bundle.py')
    dist=Path('dist/syssim-v1.4.1')
    assert g.run(dist/'syssim','--version').strip()=='syssim-cli 1.4.1'
    assert 'pei-x86-64' in g.run('objdump','-f',dist/'syssim.exe')
    hashes={line[66:]:line[:64] for line in (dist/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={f.relative_to(dist).as_posix():sha(f) for f in dist.rglob('*') if f.is_file() and f.name!='SHA256SUMS.txt'}
    for name in ['SCORING_SPEC_V14.md','SCORING_SPEC_V14_1.md','ACCURACY_REPORT.md','EXTERNAL_BLIND_TEST_TEMPLATE.md']:
        file=Path('docs')/name
        assert hashes[file.as_posix()]==sha(file)
        g.say(name,sha(file))
    report=Path('docs/ACCURACY_REPORT.md').read_text()
    assert all(word in report for word in ['6e268d6','d220a78',SPEC14,'16.04%','19.195%','one request','+0.192%','10.0.19045.6466','HOP INSPECTOR','attempt_log.jsonl','v14.1','SCORING_SPEC_V14_1.md'])
    log=Path(g.log.name).read_text()
    assert int(re.findall(r'^(\d+) tests passed',log,re.M)[-1])>=105
    assert '303 language, 105 YAML, 102 telemetry rejection cases' in log
    g.say(len(hashes),'verified release files. Docker lifecycle tests are mocked.')
    g.package(g.root.parent/'syssim-v1.4.1.zip','SysSim v1.4.1 gates 1-48 passed (historical v1.2 FAIL and v1.3 Gate 40 INCONCLUSIVE preserved)',15)
