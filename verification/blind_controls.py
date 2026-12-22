"""Independent negative controls. Run after a release build from the source root.
Only an ephemeral synthetic server is used, never the scored reference fixture.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import json
import subprocess
import tempfile
import threading
import time

root=Path(__file__).resolve().parents[1]
stack=root/'benchmarks/blind_test_stack'

class Control(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def log_message(self,*args):
        pass
    def reply(self,status):
        self.send_response(status)
        self.send_header('Content-Length','0')
        self.end_headers()
    def do_GET(self):
        s=self.server
        with s.mutex:
            s.count+=1
            idx=s.count
            if idx==136:
                s.lock_seen=s.lock.is_file()
                if s.mode=='modified':
                    with s.lock.open('ab') as f:
                        f.write(b' ')
        time.sleep(.004)
        down=(s.mode=='unavailable' and s.outage) or (idx>135 and idx%3==0)
        self.reply(503 if down else 200)
    def do_POST(self):
        self.server.outage=self.path=='/kill'
        self.server.transitions.append(self.path)
        self.reply(204)

def check(mode):
    with tempfile.TemporaryDirectory() as tmp,ThreadingHTTPServer(('127.0.0.1',0),Control) as s:
        s.mutex=threading.Lock()
        s.mode=mode
        s.lock=Path(tmp)/'blind_prediction.lock.json'
        s.outage=s.lock_seen=False
        s.transitions=[]
        s.count=0
        server=threading.Thread(target=s.serve_forever)
        server.start()
        base=f'http://127.0.0.1:{s.server_port}'
        try:
            result=subprocess.run([root/'target/release/syssim','blind-test',stack/'stack.infra',
                '--profile',stack/'stack.prof',stack/'blind.op','--target-url',base+'/test',
                '--low-rps','10,15,20','--high-rps','70','--max-rps','100','--fault-trigger-url',base+'/kill',
                '--fault-restore-url',base+'/restore'],cwd=tmp,capture_output=True,text=True,timeout=45)
        finally:
            s.shutdown()
            server.join()
        assert s.lock_seen and s.transitions==['/kill','/restore'] and not s.outage, result.stderr
        report=Path(tmp)/'blind_test_report.json'
        if mode=='drift':
            assert result.returncode==1 and not json.loads(report.read_text())['pass']
        else:
            assert result.returncode==2 and not report.exists(),result.stdout
            assert ('commitment changed' if mode=='modified' else 'no successful HTTP') in result.stderr
        print(mode,'exit',result.returncode,'cache restored',flush=True)
if __name__=='__main__':
    for mode in ['drift','modified','unavailable']:
        check(mode)
