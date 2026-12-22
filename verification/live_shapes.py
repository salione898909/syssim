"""Check HTTP chunked responses and schedule parity. Run from the workspace root after a release build."""
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
import subprocess,threading,json,tempfile
class Handler(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def log_message(self,*args): pass
    def do_GET(self):
        self.send_response(200)
        self.send_header('Transfer-Encoding','chunked')
        self.end_headers()
        self.wfile.write(b"2\r\nok\r\n0\r\n\r\n")
with ThreadingHTTPServer(('127.0.0.1',0),Handler) as server, tempfile.TemporaryDirectory() as tmp:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    app=Path('examples/fullstack_vite_go_kafka')
    url=f'http://127.0.0.1:{server.server_port}/api/order'
    for pattern in ['ramp 10rps 25rps','spike 10rps 40rps hold 500ms']:
        op=Path(tmp)/'test.op'
        op.write_text('scenario demo { duration: 2s workload /api/order '+pattern+' }')
        live=Path(tmp)/'live.json'
        sim=Path(tmp)/'sim.json'
        args=[app/'cluster.infra','--profile',app/'api.prof',op]
        subprocess.run(['target/release/syssim','live',*args,'--target-url',url,'--json',live,'--concurrency','4'],check=True)
        subprocess.run(['target/release/syssim','run',*args,'--json',sim],check=True,stdout=subprocess.DEVNULL)
        data=json.loads(live.read_text())
        assert data['requests']==json.loads(sim.read_text())['requests'] and not data['errors']
        print(pattern,data['requests'],'requests, equal simulated and actual count')
    server.shutdown()
