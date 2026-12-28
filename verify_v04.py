"""Run from a provisioned Linux workspace. No network or credentials needed."""
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import traceback
from zipfile import ZipFile, ZIP_DEFLATED

if not __debug__:
    raise RuntimeError('Run with Python assertions enabled')
root = Path(__file__).resolve().parent
os.chdir(root)
os.environ.update(CARGO_NET_OFFLINE='true', CHECKPOINT_DISABLE='1', POST_PR_COMMENT='false')
v = Path('verification')
v.mkdir(exist_ok=True)
log = None
sim = 'target/release/syssim'
ex = Path('examples/flash_sale')
i, p, op = ex/'flash_sale.infra', ex/'order_api.prof', ex/'black_friday.op'
pol = Path('examples/policy')
prod, policy, lab = pol/'production.infra', pol/'production_policy.json', pol/'compound.op'
load = ['--profile', p, lab]
rules = [*load, '--policy', policy]

def say(*a):
    print(*a, flush=True)
    print(*a, file=log, flush=True)

def run(*args, want=0, env=None):
    cmd = list(map(str, args))
    say('$', shlex.join(cmd))
    proc = subprocess.run(cmd, env={**os.environ, **(env or {})}, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, text=True)
    print(proc.stdout, file=log, flush=True)
    if proc.returncode != want:
        print(proc.stdout[-2200:])
        raise RuntimeError(f'{cmd[0]} returned {proc.returncode}, expected {want}')
    if want:
        say('Expected exit', want)
    return proc.stdout

def cli(*args, **kwargs):
    return run(sim, *args, **kwargs)

def fixture(tmp, name, text):
    path = tmp/name
    path.write_text(text)
    return path

def verify(tmp):
    say('Gate 1 · Formatting and lint')
    run('cargo','fmt','--all','--check')
    run('cargo','clippy','--workspace','--all-targets','--locked','--','-D','warnings')
    say('Gate 2 · Rust suite')
    tests = run('cargo','test','--workspace','--locked',env={'RUSTFLAGS':'-D warnings'})
    count = sum(map(int,re.findall(r'test result: ok\. (\d+) passed',tests)))
    assert count >= 52
    say(count,'tests passed')
    say('Gate 3 · Release determinism, speed and peak child RSS')
    run('cargo','build','--release','--locked','-p','syssim-cli')
    assert 'size_of::<Event>() == 32' in Path('crates/syssim-core/src/lib.rs').read_text()
    say('Event size 32 B asserted by compiler')
    run(sys.executable,v/'performance.py')
    stress = Path('examples/oom_stress')
    assert 'FAIL' in cli('run',stress/'stress.infra','--profile',stress/'stress.prof',stress/'stress.op',want=1)
    say('Gate 4 · HA floor and N-1 verification')
    bad = fixture(tmp,'floor.infra',prod.read_text().replace('replicas: 4','replicas: 1'))
    assert ':22:15 E011' in cli('check',bad,want=2)
    for scenario, trials, result in [(op,3,'production-ha.json'),(lab,4,'ha.json')]:
        out = v/result
        best = v/'optimized.infra' if scenario==op else tmp/'short.infra'
        cli('optimize',i,'--profile',p,scenario,'--trials',trials,'--min-replicas',2,
            '--ha-n-minus-1','--write-best',best,'--json',out)
        data = json.loads(out.read_text())
        assert data['ha_n_minus_1_verified'] and data['frontier']
        for item in data['frontier']:
            assert int(re.search(r'\breplicas:\s*(\d+)',item['infra'])[1])>=2
        cli('check',best)
        cli('run',best,'--profile',p,scenario)
    say('Gate 5 · Compose, Kubernetes, mounted, adjacent and explicit Envoy')
    d = v/'ha'
    for target, name, output in [('compose','docker-compose.yml',v/'imported_with_envoy.infra'),('k8s','kubernetes.yaml',d/'k.infra')]:
        cli('build',prod,'--target',target,'--out',d)
        flag = '--from-'+target
        src = d/name
        cli('import',flag,src,'--out',output)
        cli('check',output)
        for expected in ['timeout: 250000us','max_rps: 2048rps','circuit_breaker: true','cb_err_threshold: 40%',
                         'cb_open_duration: 400000us','maxmemory: 2147483648B','eviction_lru: true','primary_count: 1',
                         'replica_count: 2','pool_max: 80','replicas: 4','min_replicas: 2','ghcr.io/syssim-app/orders:latest']:
            assert expected in output.read_text(),expected
        copy = tmp/'round.infra'
        cli('import',flag,src,'--envoy',d/'envoy.yaml','--out',copy)
        assert copy.read_bytes()==output.read_bytes()
        text = src.read_text()
        if target=='compose':
            (tmp/'configs').mkdir()
            shutil.copy(d/'envoy.yaml',tmp/'configs/custom.yaml')
            text = text.replace('./envoy.yaml:', './configs/custom.yaml:')
            assert 'custom.yaml' in text
        cli('import',flag,fixture(tmp,name,text),'--out',copy)
        assert copy.read_bytes()==output.read_bytes()
    say('Gate 6 · Offline telemetry')
    tele = Path('examples/telemetry')
    cli('ingest','--infra',i,'--from-otel',tele/'otel_flash_sale.json','--from-prom',tele/'prom_flash_sale.json',
        '--out-prof',v/'ingested.prof','--out-op',v/'ingested.op')
    for cmd in ['check','run']:
        cli(cmd,i,'--profile',v/'ingested.prof',v/'ingested.op')
    say('Gate 7 · Terraform syntax, references and determinism')
    run('cargo','test','--locked','-p','syssim-emit','--test','hcl',env={'RUSTFLAGS':'-D warnings'})
    gcp = fixture(tmp,'gcp.infra',prod.read_text().replace('aws','gcp').replace('us-east-1','us-central1'))
    for source, directory in [(i,v/'terraform'),(gcp,v/'terraform-gcp')]:
        for dest in (directory,tmp/'second'):
            cli('build',source,'--target','terraform','--out',dest)
        assert {x.name for x in directory.glob('*.tf')}=={'main.tf','outputs.tf','providers.tf','variables.tf'}
        for file in directory.glob('*.tf'):
            assert file.read_bytes()==(tmp/'second'/file.name).read_bytes()
        run('cargo','test','--locked','-p','syssim-emit','--test','hcl','hcl_from_cli',env={'RUSTFLAGS':'-D warnings','SYSSIM_HCL_DIR':str(directory.resolve())})
        if shutil.which('terraform'):
            run('terraform','fmt','-check',directory)
        else:
            say('Terraform CLI absent. Rust HCL parser and reference validator passed.')
    say('Gate 8 · Synergistic pair, bounded search and exact replay')
    matrix = v/'blast_radius.json'
    pair = v/'compound_fail.op'
    cli('hunt',i,*load,'--compound','--budget',80,'--matrix',matrix,'--out-counterexample',pair)
    m = json.loads(matrix.read_text())
    assert 0<m['pairs_tested']<=80 and len(m['cells'])==15 and pair.read_text().count('chaos at')==2
    synergy = m['synergy']
    for n,f in zip(synergy['node'].split(' + '),synergy['fault'].split(' + ')):
        cell = next(c for c in m['cells'] if c['node']==n and c['fault']==f)
        assert cell['sla_pass']
        cli('run',i,'--profile',p,fixture(tmp,'single.op',cell['replay_op']))
    cli('run',i,'--profile',p,pair,'--json',tmp/'pair.json',want=1)
    assert json.loads((tmp/'pair.json').read_text())['p99_us']==synergy['p99_us']
    say('Gate 9 · Policy decisions P001 through P008')
    cli('check',prod,*rules)
    cli('diff',prod,prod,*rules,'--md',v/'pr_report.md','--json',v/'pr_report.json')
    invalid = fixture(tmp,'unsafe.infra',i.read_text().replace('replicas: 4','replicas: 1').replace('1000GB','3000GB')
                      .replace('80us','2ms').replace('circuit_breaker: true','circuit_breaker: false')
                      .replace('exponential_backoff: true','exponential_backoff: false'))
    result = cli('check',invalid,*rules,want=2)
    assert set(re.findall(r'P00\d',result))=={'P001','P002','P003','P004','P005'}
    result = cli('diff',prod,invalid,*rules,want=2)
    assert {'P007','P008'}<=set(re.findall(r'P00\d',result))
    assert 'P006' in cli('check',stress/'stress.infra','--profile',stress/'stress.prof',stress/'stress.op','--policy',policy,want=2)
    say('Gate 10 · Composite action local dry runs')
    regression = fixture(tmp,'regression.infra',prod.read_text().replace('latency: 80us','loss: 1% latency: 80us'))
    run('bash','-n','action/entrypoint.sh')
    for status,candidate in enumerate([prod,regression,i]):
        summary = tmp/f'summary-{status}'
        run('bash','action/entrypoint.sh',want=status,env=dict(SYSSIM_BIN=sim,BASE_INFRA=str(prod),
            CANDIDATE_INFRA=str(candidate),PROFILE=str(p),OP=str(lab),POLICY=str(policy),
            GITHUB_STEP_SUMMARY=str(summary),HUNT_BUDGET='6' if status==0 else '0'))
        say(summary.read_text())
        assert ['PASS','REGRESSION','P004'][status] in summary.read_text()
    say('Gate 11 · Rebuild, WASM parity and offline Chromium')
    run('sh','studio/build.sh')
    run('node','studio/smoke.cjs')
    run(sys.executable,'studio/browser_test.py')
    assert (v/'studio_v04.png').stat().st_size>10000

def package(destination, marker, crate_count):
    logfile = Path(log.name)
    temp = destination.with_suffix('.tmp')
    with ZipFile(temp,'w',compression=ZIP_DEFLATED) as z:
        for f in sorted(Path('.').rglob('*')):
            if set(f.parts)&{'target','node_modules','.git','__pycache__','.pytest_cache','.terraform'} or f.suffix in {'.pyc','.tmp'}:
                continue
            if f.parts[:1]==('dist',) and f.parts[1:2] not in [('syssim-v2.2.0',),('syssim-v1.3.0',)]: continue
            if f.is_file() and f!=logfile and not f.is_symlink():
                z.write(f,'syssim/'+f.as_posix())
        z.writestr('syssim/'+logfile.as_posix(),logfile.read_bytes()+(marker+'\n').encode())
    with ZipFile(temp) as z:
        assert z.testzip() is None
        assert len([n for n in z.namelist() if n.startswith('syssim/crates/') and n.endswith('/Cargo.toml')])==crate_count
        assert 'syssim/.github/workflows/syssim-ci.yml' in z.namelist()
    temp.replace(destination)
    say(marker)

def regression(directory):
    verify(directory)
    say('Gate 12 · Release archive and CRC check')
    count = 15 if Path('crates/syssim-tui').is_dir() else 11
    package(directory/'regression.zip', 'SysSim v0.4 gates 1-12 passed', count)

if __name__ == '__main__':
    with (v/'v04-regression.log').open('w', encoding='utf8') as log:
        try:
            with tempfile.TemporaryDirectory() as directory:
                regression(Path(directory))
        except BaseException:
            traceback.print_exc(file=log)
            raise
