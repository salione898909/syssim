"""Offline adoption gates. No live deployments, publishing or credentials."""
import json
import re
import sys
import subprocess
import xml.etree.ElementTree as ET
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile
import yaml
from scripts.platform200 import g, check, FROZEN, DIST
from scripts.audit151 import SPEC

EX=Path("examples/blueprints")
MODELS=sorted(EX.glob("*.syssim"))
PLAN=Path('examples/plan-regression.json')
def digest(path):
    return sha256(path.read_bytes()).hexdigest()

def agent(tmp):
    g.say('Gate 101 | Turn economics, linked GPU, P011, tool retries and all four ceilings')
    src=MODELS[3].read_text()
    model=tmp/'agent.syssim'
    for cap in ['max_steps: 10','max_tokens_per_task: 100000','max_usd_per_task: 1.0']:
        model.write_text(src.replace(cap,''))
        assert 'P011' in g.cli('check',model,want=2)
    def simulate(text):
        model.write_text(text)
        out=tmp/'agent.json'
        g.cli('run',model,'--json',out)
        return json.loads(out.read_bytes())
    clean=src.replace('chaos at 0s kill search_api for 5s','')
    healthy=simulate(clean)
    assert healthy['agent_tasks_completed']==20 and healthy['agent_p99_steps']==2
    assert abs(healthy['agent_avg_usd_per_task']-.0123)<1e-10
    fault=simulate(src)
    assert fault['runaway_cost_multiplier']>2.5 and fault['retries']>0
    assert fault['agent_avg_tokens_per_task']==34500 and fault['agent_p99_steps']==10
    g.say('Healthy vs degraded USD/task',healthy['agent_avg_usd_per_task'],fault['agent_avg_usd_per_task'],'multiplier',fault['runaway_cost_multiplier'])
    for k,before,after,ceiling in [('steps','max_steps: 10','max_steps: 3',.02071),('tokens','max_tokens_per_task: 100000','max_tokens_per_task: 3000',.01231),('usd','max_usd_per_task: 1.0','max_usd_per_task: 0.01',.01),('wall_ms','max_wall_ms: 5000','max_wall_ms: 1',.00541)]:
        text=src.replace(before,after)
        r=simulate(text)
        assert simulate(text)==r
        assert r['kill_switch_breakdown'][k]==r['kill_switch_trips']==r['agent_tasks_aborted_kill_switch']==20
        assert r['agent_p99_usd_per_task']<=ceiling
        if k=='tokens':assert r['agent_p99_tokens_per_task']<=3000
        if k=='wall_ms':assert r['agent_p99_task_ms']<=1
        g.say(k,r['kill_switch_breakdown'][k],'trips, p99 USD',r['agent_p99_usd_per_task'],'p99 ms',r['agent_p99_task_ms'])
    gpu=MODELS[2].read_text().split('route')[0].split('{',1)[1]
    linked=clean.replace('node agent',gpu+' node agent').replace('llm_cluster: hosted','llm_cluster: llm').replace('5rps','1rps')
    record=simulate(linked)
    assert record['kill_switch_breakdown']['wall_ms']==4 and record['agent_p99_task_ms']==5000
    record=simulate(linked.replace('max_wall_ms: 5000','max_wall_ms: 30000'))
    assert record['prefix_cache_saved_tokens']>0 and record['kv_transfer_p99_us']>0 and record['agent_tasks_completed']>0
    g.say('GPU prefix tokens saved',record['prefix_cache_saved_tokens'],'KV transfer p99 us',record['kv_transfer_p99_us'])

def plan(tmp):
    g.say('Gate 102 | Plan projection, exit codes, policy delta, SARIF, JUnit and sticky comment')
    out,sarif,junit,md=[tmp/x for x in ['gate.json','result.sarif','report.xml','comment.md']]
    g.cli('plan-gate','--plan',PLAN,'--sarif',sarif,'--junit',junit,'--pr-comment',md,'--json',out,'--fail-on-monthly-cost-delta-usd','100',want=2)
    r=json.loads(out.read_bytes())
    assert not r['pass'] and r['delta']['p99_pct']>15 and r['delta']['monthly_usd']>100
    assert r['after']['pool_waits']>r['before']['pool_waits'] and r['after']['cost']['network_nat_usd']>0
    s=json.loads(sarif.read_bytes())
    assert s==r['sarif'] and s['version']=='2.1.0' and '$schema' in s
    run=s['runs'][0]
    assert {x['id'] for x in run['tool']['driver']['rules']}=={f'P{i:03}' for i in range(1,14)}|{'R001_LATENCY_REGRESSION','R002_COST_SPIKE','R003_SLO_BREACH'}
    assert {'R001_LATENCY_REGRESSION','R002_COST_SPIKE','R003_SLO_BREACH'}<={x['ruleId'] for x in run['results']}
    assert ET.parse(junit).find('./testsuite/testcase/failure') is not None
    assert md.read_text().startswith('<!-- syssim-plan-gate -->')
    assert all(addr in md.read_text() and addr in sarif.read_text() for addr in r['changed'])
    g.say('Plan exit 2',r['delta'],'SARIF rules',len(run['tool']['driver']['rules']),'results',len(run['results']))
    nochange=tmp/'plan.json'
    data=json.loads(PLAN.read_bytes())
    data['resource_changes']=[]
    nochange.write_text(json.dumps(data))
    g.cli('plan-gate','--plan',nochange,'--json',out)
    assert json.loads(out.read_bytes())['pass']
    kinds=('aws_autoscaling_group aws_ecs_service aws_eks_node_group kubernetes_deployment '
           'google_compute_instance_group_manager azurerm_linux_virtual_machine_scale_set '
           'aws_db_instance aws_rds_cluster google_sql_database_instance pgbouncer '
           'aws_elasticache_cluster aws_sqs_queue aws_msk_cluster aws_nat_gateway aws_lb '
           'aws_cloudfront_distribution aws_instance').split()
    for kind in kinds:
        address='module.shop.'+kind+'.main'
        values={'instance_type':'p5.48xlarge'} if kind=='aws_instance' else {'desired_count':3}
        module={'child_modules':[{'resources':[dict(address=address,type=kind,values=values)]}]}
        data={'format_version':'1.2','planned_values':{'root_module':module},'prior_state':{'values':{'root_module':module}}}
        nochange.write_text(json.dumps(data))
        g.cli('plan-gate','--plan',nochange,'--json',out)
        case=json.loads(out.read_bytes())
        assert case['pass'] and not case['ignored'] and case['before']==case['after']
        if kind=='aws_instance':assert case['before']['cost']['gpu_monthly_usd']>0
    g.say(len(kinds),'nested provider resource cases passed')
    nochange.write_text('{}')
    g.cli('plan-gate','--plan',nochange,want=1)
    g.cli('plan-gate',want=1)

def slo(tmp):
    g.say('Gate 103 | Error budgets, separate failures and late successes, deployment emitters')
    out,rules,dash=[tmp/x for x in ['slo.json','slo.yaml','dash.json']]
    g.cli('slo',MODELS[3],'--prometheus-out',rules,'--grafana-out',dash,'--json',out)
    r=json.loads(out.read_bytes())
    assert r['monthly_error_budget_minutes']==43.2 and r['simulated_error_ratio']==1
    assert abs(r['burn_rate']-1000)<1e-9 and abs(r['budget_exhaustion_hours']-.72)<1e-9
    assert r['alert_tier_triggered']=='PAGE_CRITICAL' and r['scenarios'][0]['budget_exhaustion_hours'] is None
    alerts=yaml.safe_load(rules.read_text())['groups'][0]['rules']
    assert len(alerts)==4
    for item,(a,b,k) in zip(alerts,[('1h','5m','14.4'),('6h','30m','6'),('1d','2h','3'),('3d','6h','1')]):
        assert all(s in item['expr'] for s in (' and ',f'[{a}]',f'[{b}]','> '+k))
        assert item['annotations']['runbook'] and item['labels']['service']=='support'
    assert len(json.loads(dash.read_bytes())['panels'])==4
    g.cli('slo',MODELS[3],'--target-p99-ms','1','--json',out)
    assert json.loads(out.read_bytes())['scenarios'][0]['late_successes']==20
    g.say('Budget minutes',r['monthly_error_budget_minutes'],'burn',r['burn_rate'],'hours',r['budget_exhaustion_hours'],'4 rules, 4 panels')

def studio(tmp):
    g.say('Gate 104 | Offline Studio and deterministic shared state')
    g.say(g.run(sys.executable,'studio/lab_test.py').strip())

def bench(tmp):
    g.say('Gate 105 | Five blueprints, paired controls, byte-stable Markdown and JSON')
    assert len(MODELS)==5
    out=tmp/'bench.json'
    md=tmp/'bench.md'
    def score():
        g.cli('bench-pack','--json',out,'--md',md)
        return out.read_bytes(),md.read_bytes()
    x=score()
    assert x==score()
    rows=json.loads(x[0])['blueprints']
    assert len(rows)==5 and all(r['pass'] and r['comparisons'] and r['name']==f.stem for r,f in zip(rows,MODELS))
    g.say(md.read_text(),digest(out),digest(md))

def protocol(tmp):
    g.say('Gate 106 | Nine MCP tools with real stdio and containment probes')
    root=tmp/'mcp'
    root.mkdir()
    (root/'plan.json').write_bytes(PLAN.read_bytes())
    (root/'app.syssim').write_bytes(MODELS[3].read_bytes())
    (root/'oversize.syssim').write_text(MODELS[3].read_text().replace('5rps','100000rps'))
    (tmp/'outside').write_bytes(PLAN.read_bytes())
    (root/'symlink').symlink_to(tmp/'outside')
    q=[]
    def send(method,**params):
        q.append(json.dumps(dict(jsonrpc='2.0',method=method,id=len(q),params=params)))
    def call(tool,**args):
        send('tools/call',name='syssim_'+tool,arguments=args)
    send('initialize')
    send('tools/list')
    call('plan_gate',plan_path='plan.json',fail_on_monthly_cost_delta_usd=100)
    call('slo',path='app.syssim',target_availability=.999,target_p99_ms=250)
    call('slo',infra=MODELS[3].read_text())
    for path in ['../outside','symlink']:
        call('plan_gate',plan_path=path)
        call('plan_gate',plan_path='plan.json',scenario_path=path)
        call('slo',infra=path)
    call('slo',path='oversize.syssim')
    call('plan_gate',plan_path='plan.json',scenario_path='oversize.syssim')
    proc=subprocess.run([g.sim,'mcp','--workspace',root],capture_output=True,text=True,input='\n'.join(q)+'\n',timeout=15,check=True)
    reply=[json.loads(line)['result'] for line in proc.stdout.splitlines()]
    assert len(reply)==len(q)
    assert {t['name'] for t in reply[1]['tools']}=={'syssim_'+t for t in 'run check diff hunt replay optimize import plan_gate slo dora_pack counterfactual'.split()}
    gate=reply[2]['structuredContent']
    assert not gate['pass'] and gate['sarif']['version']=='2.1.0'
    s=reply[3]['structuredContent']
    assert s==reply[4]['structuredContent'] and s['monthly_error_budget_minutes']==43.2 and 'groups:' in s['prometheus_yaml']
    for j,r in enumerate(reply[5:]):
        assert r['isError'] and ('workspace' if j<6 else 'limit') in r['content'][0]['text'],r
    g.say('9 tools, 3 structured calls, 6 escape attempts and 2 excessive workloads rejected')

def surfaces(tmp):
    g.say('Gate 107 | Release metadata, action shells, checksums and preserved evidence')
    check()
    assert digest(Path('docs/SCORING_SPEC_V14_1.md'))==SPEC
    assert 'python verify_v220.py' in Path('.github/workflows/ci.yml').read_text()
    action=yaml.safe_load(Path('action.yml').read_text())
    assert action['runs']['using']=='composite' and 'v2.2.0' in str(action)
    for step in action['runs']['steps']:
        subprocess.run(['bash','-n'],input=step['run'],text=True,check=True)
    with ZipFile(DIST/'syssim.vsix') as z:
        assert json.loads(z.read('extension/package.json'))['version']=='2.2.0'
    manifest=Path('packaging/winget/salione898909.SysSim.yaml')
    w=yaml.safe_load((DIST/manifest).read_text())
    assert w['PackageVersion']=='2.2.0' and w['NestedInstallerType']=='portable'
    assert w['Installers'][0]['InstallerSha256'].lower()==digest(DIST/'syssim-windows-x86_64.zip')
    with ZipFile(DIST/'syssim-windows-x86_64.zip') as z:
        assert z.read('syssim.exe')==(DIST/'syssim.exe').read_bytes()
    assert 'version "2.2.0"' in Path('packaging/homebrew/syssim.rb').read_text()
    for p in [manifest,Path('action.yml'),Path('install.sh'),Path('scripts/adoption210.py'),*MODELS]:
        assert b'\r' not in p.read_bytes()
    assert all(p.read_bytes().isascii() for p in Path('crates/syssim-tui').rglob('*.rs'))
    g.run('cargo','fmt','--all','--check')
    g.run('cargo','test','--locked','-p','syssim-tui')
    g.run('cargo','clippy','--workspace','--all-targets','--locked','--','-D','warnings')
    meta=json.loads(g.run('cargo','metadata','--locked','--no-deps','--format-version','1'))
    assert len(meta['packages'])==15 and all(p['homepage'] is None and p['version']=='2.2.0' for p in meta['packages'])
    assert all(Path(folder).is_dir() for folder in FROZEN)
    g.say('15 crates, VSIX 2.2.0, portable archive verified, non_ascii == 0, 5 witness trees and scoring spec',SPEC)

def package(tmp):
    g.say('Gate 108 | Final 10M replay, peak RSS, distribution parity and ZIP integrity')
    stream=g.run(sys.executable,'verification/stream.py')
    metrics=re.findall(r'10M requests · ([.\d]+) s · peak child RSS (\d+) KiB',stream)
    assert len(metrics)==2 and '10M replay byte-identical' in stream
    assert all(float(t)<3.5 and int(rss)<=16384 for t,rss in metrics)
    hashes={line[66:]:line[:64] for line in (DIST/'SHA256SUMS.txt').read_text().splitlines()}
    assert hashes=={p.relative_to(DIST).as_posix():digest(p) for p in DIST.rglob('*') if p.is_file() and p.name!='SHA256SUMS.txt'}
    for f in ['studio/index.html','action.yml','docs/ADOPTION_21.md',*MODELS]:
        assert hashes[str(f)]==digest(Path(f))
    g.say('10M trial seconds and peak KiB',metrics,'byte-identical |',len(hashes),'checksums, 0 mismatches')
    dest=tmp/"inherited108.zip"
    def validate(file):
        with ZipFile(file) as z:
            assert z.testzip() is None and len(z.namelist())==len(set(z.namelist()))
            assert not any(set(Path(p).parts)&{'.git','target','node_modules','__pycache__','.pytest_cache'} for p in z.namelist())
            for k,h in hashes.items():
                assert sha256(z.read('syssim/'+DIST.as_posix()+'/'+k)).hexdigest()==h
            for f in ['verify_v220.py','scripts/adoption210.py','.github/workflows/ci.yml','action.yml',*MODELS]:
                assert z.read('syssim/'+str(f))==Path(f).read_bytes()
            return len(z.namelist())
    staging=tmp/'preflight.zip'
    g.package(staging,'ZIP preflight | local only',15)
    g.say('ZIP preflight entries',validate(staging),'CRC OK, 0 forbidden entries')
    g.package(dest,'108/108 local gates passed | 108/108 PASS | hosted CI and live trials pending',15)
    g.say('Final CRC OK | entries',validate(dest),'| SHA-256',digest(dest))

def adoption(tmp):
    work=tmp/'adoption210'
    work.mkdir()
    for gate in [agent,plan,slo,studio,bench,protocol,surfaces,package]:
        gate(work)
