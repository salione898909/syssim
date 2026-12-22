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
        self.enterContext(patch.object(harness.threading,'Thread'))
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

    def invoke(self,phase='score'):
        self.phase=phase
        self.output=io.StringIO()
        argv=['runner','--phase',phase,'--out',str(self.out),'--commit-ref','test-only','--witness-url','https://example.invalid/test']
        with patch.object(sys,'argv',argv),contextlib.redirect_stdout(self.output),contextlib.redirect_stderr(self.output):
            return harness.main()

    def request(self,url,**kwargs):
        if self.phase=='score':
            self.assertEqual(self.rows()[-1]['event'],'START')
            if self.failure:raise self.failure
        res=MagicMock()
        resp=res.__enter__.return_value
        if isinstance(url,str) and url.endswith('/config'):
            resp.read.return_value=json.dumps(dict(redis_client_timeout_ms=10,pool_max=1,acquire_timeout_ms=35,request_timeout_ms=50,max_retries=0,retry_budget_pct=100)).encode()
        else:
            resp.read.return_value=b'ready'
            resp.headers={'X-Cache-State':'offline' if self.offline else 'miss','X-Redis-Us':'10200' if self.offline else '200'}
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
        if '--calibration-only' in cmd:
            arg('--calibration-only').write_text('[]')
            arg('--calibrated-prof').write_text('mock')
        elif '--lock-only' in cmd:
            self.assertIn('offline_latency: 10000us',(self.out/'stack.infra').read_text())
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


if __name__=='__main__':unittest.main()
