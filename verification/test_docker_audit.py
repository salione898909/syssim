"""Offline, temp-only integration checks. No Docker, public witness or HTTP measurements."""
import contextlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch,MagicMock

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'benchmarks/blind_test_stack'))
import run_docker_blind_test as harness


class AuditTest(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out=Path(self.tmp.name)
        self.log=self.out/'attempt_log.jsonl'
        self.lock=self.out/'blind_prediction_docker.lock.json'
        self.phase='lock'
        self.verdict='PASS'
        self.failure=None
        self.calls=[]
        self.offline=False
        self.companion_error=False
        self.enterContext(patch.object(harness.shutil,'which',return_value='mock'))
        self.enterContext(patch.object(harness.time,'sleep'))
        self.enterContext(patch.object(harness,'ThreadingHTTPServer'))
        self.enterContext(patch.object(harness,'threading'))
        self.enterContext(patch.object(harness.urllib.request,'urlopen',side_effect=self.request))
        self.enterContext(patch.object(harness.subprocess,'run',side_effect=self.command))
        self.enterContext(patch.object(harness.subprocess,'call',side_effect=self.command))
        self.assertEqual(self.invoke('lock'),0)
        self.assertFalse(self.log.exists())
        witness=(self.out/'WITNESS_POST.md').read_text()
        self.assertIn(harness.digest(harness.ROOT/'docs/SCORING_SPEC_V14_1.md'),witness)
        self.assertIn('All `--phase score` attempts after this timestamp—including crashes, `INVALID`, and reruns—will be published in `attempt_log.jsonl`.',witness)

    def rows(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def invoke(self,phase='score',*extra):
        self.phase=phase
        self.output=io.StringIO()
        argv=['runner','--phase',phase,'--out',str(self.out),'--commit-ref','test-only','--witness-url','https://example.invalid/test',*extra]
        if '--local-experiment' in extra:argv=argv[:5]+list(extra)
        with patch.object(sys,'argv',argv),contextlib.redirect_stdout(self.output),contextlib.redirect_stderr(self.output):
            return harness.main()

    def request(self,url,**kwargs):
        if self.phase=='score':
            self.assertEqual(self.rows()[-1]['event'],'START')
            if self.failure:raise self.failure
        res=MagicMock()
        resp=res.__enter__.return_value
        if isinstance(url,str) and url.endswith('/config'):
            resp.read.return_value=json.dumps(dict(redis_client_timeout_ms=getattr(self,"delay",10),pool_max=getattr(self,"pool",1),acquire_timeout_ms=getattr(self,"acq",35),request_timeout_ms=50,workers=8,max_in_flight=40,max_retries=0,retry_budget_pct=100)).encode()
        else:
            resp.read.return_value=b'ready'
            resp.headers={'X-Cache-State':'offline' if self.offline else 'miss','X-Redis-Us':'10200' if self.offline else '200'}
            if self.offline:
                self.assertTrue(url.endswith('/probe-redis'))
                resp.headers['X-Pool-Size']='10'
            else:resp.headers['X-Db-Us']='5451'
        return res

    def command(self,cmd,**kwargs):
        def arg(flag):return cmd[cmd.index(flag)+1]
        if cmd[0]=='docker':
            if 'stop' in cmd:self.offline=True
            if 'start' in cmd:self.offline=False
            return
        if cmd[1]=='live':
            if self.companion_error:raise subprocess.TimeoutExpired('mock companion',180)
            return 1 if 'candidate' in str(cmd[2]) else 0
        self.assertEqual(arg('--scoring-profile'),'v14.1')
        if '--calibration-only' in cmd or '--lock-only' in cmd:
            self.calls.append(arg('--low-rps'))
        if '--calibration-only' in cmd:
            arg('--calibration-only').write_text('[]')
            arg('--calibrated-prof').write_text('mock')
        elif '--lock-only' in cmd:
            self.assertIn('offline_latency: 10000us',(self.out/'stack.infra').read_text())
            self.assertIn('max_iops: '+str(getattr(self,'override',183)),(self.out/'stack.infra').read_text())
            self.lock.write_text(json.dumps(dict(target=arg('--target-url'),created_utc='mock',profile_sha256=harness.digest(arg('--calibrated-prof')),scoring_policy={'spec_sha256':harness.digest(harness.ROOT/'docs/SCORING_SPEC_V14_1.md')})))
            Path(str(self.lock)+'.sha256').write_text(harness.digest(self.lock))
        else:
            self.assertEqual(self.rows()[-1]['event'],'START')
            self.assertFalse(arg('--json').exists())
            self.assertFalse(arg('--md').exists())
            data=dict(outcome=self.verdict,scoring_profile='v14.1',lock_sha256=harness.digest(self.lock),
                      live=dict(high=dict(p99_us=100),fault=dict(p99_us=150,error_bps=100)))
            arg('--json').write_text(json.dumps(data))
            arg('--md').write_text(self.verdict)
            return int(self.verdict!='PASS')

    def test_companion_failures_never_reverse_official_score(self):
        self.companion_error=True
        self.assertEqual(self.invoke(),0)
        text=self.output.getvalue()
        for label in ['OFFICIAL BLIND-TEST VERDICT: PASS','COMPANION DB-STRESS CHECK (non-verdict): NOT_STRESSED','COMPANION RETRY-STORM CHECK (non-verdict): FAILED']:
            self.assertIn(label,text)
        self.assertEqual(self.rows()[-1]['status'],'COMPLETED')
        self.assertFalse(self.rows()[-1]['retry_storm_ok'])
        original=self.log.read_bytes()
        self.companion_error=False
        for i,verdict in enumerate(['FAIL','INVALID','INCONCLUSIVE'],2):
            self.verdict=verdict
            self.assertEqual(self.invoke(),1)
            self.assertEqual(self.rows()[-1]['blind_test_verdict'],verdict)
            self.assertEqual((self.out/f'docker_blind_report_attempt_{i}.md').read_text(),verdict)
        self.assertTrue(self.log.read_bytes().startswith(original))
        self.assertEqual((self.out/'docker_blind_report.md').read_text(),'PASS')
        self.assertEqual(len(self.rows()),8)

    def test_crash_abort_timeout_then_rerun(self):
        for failure,code,status in [(RuntimeError('mock crash'),1,'CRASHED'),(KeyboardInterrupt(),130,'ABORTED'),(TimeoutError('timeout'),1,'CRASHED')]:
            self.failure=failure
            self.assertEqual(self.invoke(),code)
            start,end=self.rows()[-2:]
            self.assertEqual(start['attempt_id'],end['attempt_id'])
            self.assertEqual(start['lock_sha256'],harness.digest(self.lock))
            self.assertEqual(start['scoring_profile'],'v14.1')
            self.assertEqual(end['exit_code'],code)
            self.assertEqual(end['status'],status)
            self.assertIsNone(end['blind_test_verdict'])
            self.assertTrue(end['error_summary'])
        self.failure=None
        self.assertEqual(self.invoke(),0)
        self.assertTrue((self.out/'docker_blind_report_attempt_4.json').exists())

    def test_old_reports_and_tamper(self):
        for ext in ['md','json']:(self.out/f'docker_blind_report.{ext}').write_text('original')
        self.assertEqual(self.invoke(),0)
        (self.out/'stack.infra').write_text('changed')
        with self.assertRaises(SystemExit):self.invoke()
        self.assertEqual(self.rows()[-1]['status'],'CRASHED')
        for ext in ['md','json']:
            self.assertEqual((self.out/f'docker_blind_report.{ext}').read_text(),'original')
            self.assertTrue((self.out/f'docker_blind_report_attempt_2.{ext}').exists())


    def test_low_cohorts(self):
        self.assertEqual(self.calls,['80,120,160']*2)
        self.out=self.out/'custom'
        self.lock=self.out/self.lock.name
        self.log=self.out/'attempt_log.jsonl'
        self.assertEqual(self.invoke('lock','--low-rps','40,80,120'),0)
        self.assertEqual(self.calls[-2:],['40,80,120']*2)
        self.assertEqual(json.loads((self.out/'stack_config.json').read_bytes())['low_rps'],'40,80,120')
        self.assertIn('Low RPS 40,80,120',(self.out/'WITNESS_POST.md').read_text())
        self.assertEqual(self.invoke('score','--low-rps','40,80,120'),0)
        with self.assertRaises(SystemExit):self.invoke('score','--low-rps','80,120,160')

    def test_healthy_db_only(self):
        probe=self.out/'docker_prelock_probe.json'
        data=json.loads(probe.read_bytes())
        self.assertEqual((data['measured_db_query_ms'],data['measured_max_iops']),(5.451,183))
        self.assertTrue(all(r['db_us']==5451 for r in data['healthy_miss']))
        self.assertTrue(all('db_us' not in r for r in data['stopped']))
        self.assertEqual(harness.db_measurement([{'db_us':x} for x in [1]*5+[7999]*5])['measured_max_iops'],250)
        with self.assertRaises(ValueError):harness.db_measurement([{'db_us':0}]*10)
        for path in [probe,self.out/'stack_config.json',self.out/'stack.infra']:
            self.assertIn(harness.digest(path),(self.out/'WITNESS_POST.md').read_text())
        probe.write_bytes(probe.read_bytes()+b' ')
        with self.assertRaises(SystemExit):self.invoke()
        self.out=self.out/'override'
        self.lock=self.out/self.lock.name
        self.log=self.out/'attempt_log.jsonl'
        self.override=222
        with self.assertRaises(SystemExit):self.invoke('lock','--max-iops','0')
        with self.assertRaises(SystemExit):self.invoke('lock','--max-iops','222')
        self.assertIn('forbidden',self.output.getvalue())
        self.assertEqual(self.invoke('lock','--local-experiment','--max-iops','222'),0)
        self.assertFalse((self.out/'WITNESS_POST.md').exists())
        cfg=json.loads((self.out/'stack_config.json').read_bytes())
        self.assertEqual((cfg['measured_max_iops'],cfg['max_iops']),(183,222))
        with self.assertRaises(SystemExit):self.invoke('score')
        self.assertEqual(self.invoke('score','--local-experiment','--max-iops','222'),0)

    def test_cache_only_cold_and_fast_fail(self):
        from types import SimpleNamespace
        calls=[]
        @contextlib.contextmanager
        def request(url,timeout):
            self.assertTrue(url.endswith('/probe-redis'))
            calls.append(url)
            yield SimpleNamespace(read=lambda:b'',headers={
                'X-Cache-State':'offline','X-Pool-Size':'10',
                'X-Redis-Us':'15518' if len(calls)<=21 else '7'})
        with patch.object(harness.urllib.request,'urlopen',side_effect=request):
            data=harness.burst('http://127.0.0.1:1')
        self.assertEqual(len(calls),51)
        self.assertEqual(data['cold_dial_us'],15518)
        self.assertEqual(data['steady_state_redis_us'],7)
        self.assertEqual(len(data['stopped']),30)

    def test_v15_parameters(self):
        for name,value in [('pool-max','0'),('pool-max','65'),('acquire-timeout-ms','-1'),('redis-timeout-ms','0'),('pool-discipline','bogus'),('high-rps','900')]:
            with self.assertRaises(SystemExit) as err:self.invoke('lock','--'+name,value)
            self.assertEqual(err.exception.code,2)
        self.assertEqual(json.loads((self.out/'stack_config.json').read_bytes())['run_kind'],'retrospective')
        self.out=self.out/'synthetic'
        self.log=self.out/'attempt_log.jsonl'
        self.lock=self.out/self.lock.name
        self.pool,self.delay,self.acq=4,17,22
        flags=['--pool-max','4','--redis-timeout-ms','17','--acquire-timeout-ms','22','--high-rps','500','--model-in-flight','--pool-discipline','lifo']
        self.assertEqual(self.invoke('lock',*flags),0)
        infra=self.out/'stack.infra'
        for expected in ['pool_max: 4','pool_acquire_timeout: 22ms','pool_discipline: lifo','workers_per_replica: 8 max_in_flight: 40']:
            self.assertIn(expected,infra.read_text())
        manifest=self.out/'stack_config.json'
        data=json.loads(manifest.read_bytes())
        self.assertEqual(data['infra_sha256'],harness.digest(infra))
        self.assertEqual(data['high_rps'],500)
        witness=self.out/'WITNESS_POST.md'
        self.assertIn(harness.digest(manifest),witness.read_text())
        self.assertEqual(self.invoke('score',*flags),0)
        self.pool=5
        self.assertEqual(self.invoke('score',*flags),1)
        self.pool=4
        with self.assertRaises(SystemExit):self.invoke('score')
        for path in [manifest,witness]:
            original=path.read_bytes()
            path.write_bytes(original+b' ')
            with self.assertRaises(SystemExit):self.invoke('score',*flags)
            path.write_bytes(original)

if __name__=='__main__':unittest.main()
