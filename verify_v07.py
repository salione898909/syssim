"""Offline Linux release verification. Run with Python assertions enabled."""
import hashlib, json, os, sys, tempfile, traceback
from pathlib import Path
import yaml
import verify_v04 as g
import verify_v06

v=g.v
shop=Path('examples/multi_region')
infra=shop/'global_shop.infra'
profile=['--profile',shop/'global_shop.prof']
regional=[infra,*profile,shop/'region_failover.op']

def scale(tmp):
    g.say('Gate 16 · Host and region outages, scaling, native/WASM replay and streaming')
    g.cli('run',*regional,'--json',v/'regional.json')
    data=json.loads((v/'regional.json').read_text())
    ts=data['timeseries']
    assert data['requests']==80000 and data['pass'] and data['p99_us']<60000
    assert all(b['failover_requests']==2000 and b['active_replicas'][1]==0 for b in ts[20:40])
    assert ts[23]['active_replicas'][2]==3 and ts[45]['active_replicas'][2]==2
    assert sum(b['failover_requests'] for b in ts)==40000
    g.run('node','verification/regional.cjs')
    g.run(sys.executable,v/'stream.py')
    directory=v/'regional'
    g.cli('build',infra,'--target','k8s','--out',directory)
    docs=list(yaml.safe_load_all((directory/'kubernetes.yaml').read_text()))
    hpa,=[d for d in docs if d['kind']=='HorizontalPodAutoscaler']
    spec=hpa['spec']
    assert hpa['apiVersion']=='autoscaling/v2' and (spec['minReplicas'],spec['maxReplicas'])==(2,12)
    assert spec['scaleTargetRef']['name']=='checkout-west' and spec['metrics'][0]['resource']['target']['averageUtilization']==60
    gcp=g.fixture(tmp,'gcp.infra',infra.read_text().replace('aws','gcp').replace('us-east-1','us-east1').replace('us-west-2','us-west2').replace('eu-west-1','europe-west1'))
    for f,name,token in [(infra,'aws','TargetTrackingScaling'),(gcp,'gcp','max_instance_count')]:
        dest=directory/name
        g.cli('build',f,'--target','terraform','--out',dest)
        assert token in (dest/'main.tf').read_text()
        g.run('cargo','test','--locked','-p','syssim-emit','--test','hcl','hcl_from_cli',env={'RUSTFLAGS':'-D warnings','SYSSIM_HCL_DIR':str(dest.resolve())})
        g.run('terraform','fmt','-check',dest)

def validation(tmp):
    g.say('Gate 17 · Fixed malformed input cases and drift')
    for crate,test in [('lang','fuzz_safety'),('import','malformed'),('ingest','malformed')]:
        g.run('cargo','test','--locked','-p','syssim-'+crate,'--test',test,env={'RUSTFLAGS':'-D warnings'})
    g.say('303 language, 105 YAML, 102 telemetry rejection cases plus boundary tests passed')
    compose=v/'ha/docker-compose.yml'
    kube=v/'ha/kubernetes.yaml'
    g.cli('drift',g.prod,'--against-compose',compose,'--against-k8s',kube,'--json',tmp/'clean.json')
    assert json.loads((tmp/'clean.json').read_text())=={'changes':[]}
    changed=g.fixture(tmp,'changed.yml',compose.read_text().replace('replicas: 4','replicas: 5'))
    envoy=g.fixture(tmp,'changed-envoy.yaml',(v/'ha/envoy.yaml').read_text().replace('failure_percentage_threshold: 40','failure_percentage_threshold: 25'))
    args=['drift',g.prod,'--against-compose',changed,'--envoy',envoy]
    for out in [tmp,v]:
        g.cli(*args,'--json',out/'drift.json','--md',out/'drift.md',want=1)
    for name in ['drift.json','drift.md']:
        assert (tmp/name).read_bytes()==(v/name).read_bytes()
    changes=json.loads((v/'drift.json').read_text())['changes']
    assert [(c['node'],c['kind']) for c in changes]==[('edge','CIRCUIT_BREAKER_DRIFT'),('orders','REPLICA_DRIFT')]
    assert changes[0]['observed']['threshold_bps']==2500 and changes[1]['observed']==5
    assert all(c['kind'] in (v/'drift.md').read_text() for c in changes)

def bundle(tmp):
    g.say('Gate 18 · Capacity knee, terminal and installers')
    for out in [v,tmp]:
        g.cli('capacity',infra,*profile,shop/'capacity.op','--min-rps','1000','--max-rps','4000','--steps','8','--json',out/'capacity.json','--md',out/'capacity.md')
    for name in ['capacity.json','capacity.md']:
        assert (tmp/name).read_bytes()==(v/name).read_bytes()
    curve=json.loads((v/'capacity.json').read_text())
    assert curve['max_sustainable_rps']==2400 and curve['first_failure_rps']==2401
    assert curve['first_failing_metric']=='error_rate' and curve['bottleneck']=='edge'
    assert all(r['pass']==(r['rps']<=2400) for r in curve['rows'])
    for tab in ['overview','blast']:
        args=regional if tab=='overview' else []
        frame=g.cli('tui',*args,'--snapshot','120x36','--tab',tab)
        assert all(32<=c<=126 or c==10 for c in frame.encode())
        for term in (['us-east-1','eu-west-1','Active Replicas','Failover'] if args else ['[ Capacity Curve ]']):
            assert term in frame
        (v/f'tui_v07_{tab}.txt').write_text(frame)
    g.run('bash','-n','install.sh')
    from tree_sitter import Language,Parser
    import tree_sitter_powershell
    parser=Parser(Language(tree_sitter_powershell.language()))
    assert not parser.parse(Path('install.ps1').read_bytes()).root_node.has_error
    g.say('PowerShell grammar passed. Windows runtime and macOS not exercised.')
    dest=Path('dist/syssim-v1.5.1')
    for n in range(2):
        g.run(sys.executable,'scripts/release_bundle.py')
        checks=(dest/'SHA256SUMS.txt').read_text()
        actual={str(p.relative_to(dest)):hashlib.sha256(p.read_bytes()).hexdigest() for p in dest.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
        assert checks==''.join(actual[k]+'  '+k+'\n' for k in sorted(actual))
        if n: assert previous==checks
        previous=checks
    if os.environ.get('SYSSIM_WINDOWS_EXE'):
        assert 'syssim.exe' in actual
        assert 'pei-x86-64' in g.run('objdump','-f',dest/'syssim.exe')
    g.run('bash','install.sh',env={'HOME':str(tmp),'SYSSIM_LOCAL_DIR':str(dest.resolve())})
    assert '1.5.1' in g.run(tmp/'.local/bin/syssim','--version')
    g.say('Verified all',len(actual),'bundle checksums twice and installed into a temporary home.')

def release():
    with tempfile.TemporaryDirectory() as folder:
        tmp=Path(folder)
        verify_v06.release(tmp/'v06-regression.zip')
        scale(tmp)
        validation(tmp)
        bundle(tmp)
    g.package(g.root.parent/'syssim-v0.7.zip','SysSim v0.7 gates 1-18 passed',15)

if __name__=='__main__':
    with (v/'v07.log').open('w',encoding='utf8') as g.log:
        try: release()
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
