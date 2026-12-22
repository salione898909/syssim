"""Offline v1.0 release verification. No external targets or Docker required."""
import json, sys, tempfile, traceback, threading, time, socket
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import verify_v04 as g
import verify_v09 as prev

def args(p):
    return [p/'cluster.infra','--profile',p/'api.prof',p/'load.op']
class Server(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    lock=threading.Lock()
    count=0
    def log_message(self,*a): pass
    def do_GET(self):
        assert self.path=='/api/order'
        with Server.lock:
            Server.count+=1
            status=503 if Server.count%10==0 else 200
        time.sleep(0.004)
        self.send_response(status)
        self.send_header('Content-Length','0')
        self.end_headers()
    def do_POST(self):
        assert self.headers['X-Test']=='demo' and self.rfile.read(int(self.headers['Content-Length']))==b'{}'
        self.do_GET()
def live(tmp,p):
    with ThreadingHTTPServer(('127.0.0.1',0),Server) as http:
        thread=threading.Thread(target=http.serve_forever,daemon=True)
        thread.start()
        try:
            url=f'http://127.0.0.1:{http.server_port}/api/order'
            prof=g.v/'live_calibrated.prof'
            data=g.v/'live_report.json'
            report=g.cli('live',*args(p),'--target-url',url,'--duration','1s','--rps','40','--concurrency','4','--auto-calibrate-out',prof,'--json',data,'--md',g.v/'live_report.md')
            assert 'Live Real | SysSim Predicted | Delta %' in report
            d=json.loads(data.read_text())
            assert d['requests']==40 and d['errors']==4 and d['metrics'][3]['live']>=3000
            body=tmp/'body.json'
            body.write_text('{}')
            g.cli('live',*args(p),'--target-url',url,'--duration','1s','--rps','3','--method','POST','--body-file',body,'--header','X-Test: demo')
            assert Server.count==115
            assert 'usl orders' in prof.read_text() and 'payload_out: 256B' in prof.read_text()
            for c in ['check','run']:
                g.cli(c,p/'cluster.infra','--profile',prof,p/'load.op')
        finally:
            http.shutdown()
            thread.join()
def extra(tmp):
    g.say('Gate 27 | Embedded registry and custom engine')
    lines=g.cli('catalog','list').splitlines()
    assert len(lines)>=100 and len(set(x.split('|')[0] for x in lines))==len(lines)
    assert 'kafka' in g.cli('catalog','search','kafka')
    assert 'qdrant' in g.cli('catalog','search','vector')
    assert 'async_epoll' in g.cli('catalog','inspect','rust_axum')
    p=Path('examples/fullstack_vite_go_kafka')
    custom=tmp/'custom.json'
    engine=json.loads(Path('crates/syssim-catalog/engines.json').read_text())[0]
    engine.update(id='my_edge',base_latency_us=99)
    custom.write_text(json.dumps([engine]))
    src=tmp/'custom.infra'
    src.write_text((p/'cluster.infra').read_text().replace('cloudflare_workers','my_edge'))
    g.cli('run',src,*args(p)[1:],'--catalog',custom)
    g.say('Gate 28 | Polyglot blueprints, manifests, LSP')
    for d,t,images in [('fullstack_vite_go_kafka','fullstack-go-kafka',['apache/kafka','postgres:16']),('polyglot_microservices','polyglot-microservices',['mysql:8','mongo:7','valkey/valkey','clickhouse/clickhouse-server']),('edge_ai_realtime','edge-ai-realtime',['vllm/vllm-openai'])]:
        folder=Path('examples')/d
        g.cli('init',tmp/t,'--template',t)
        g.cli('check',*args(tmp/t))
        g.cli('run',*args(folder))
        g.cli('capacity',*args(folder),'--min-rps','5','--max-rps','40','--steps','4')
        for target,name in [('compose','docker-compose.yml'),('k8s','kubernetes.yaml')]:
            g.cli('build',folder/'cluster.infra','--target',target,'--out',tmp/d)
            text=(tmp/d/name).read_text()
            assert all(x in text for x in images)
        prev.terraform(folder/'cluster.infra',tmp/(d+'-tf'))
    g.run(sys.executable,g.v/'editor.py')
    g.say('Gate 29 | Logical, physical and protocol views')
    for j,name in enumerate(['logical','machines','protocols']):
        text=g.cli('tui',*args(p),'--tab','map','--snapshot','120x36','--map-view',str(j))
        assert ['L4 DATA','HOST compute','postgres_wire'][j] in text and 'HOP INSPECTOR' in text and all(c=='\n' or 32<=ord(c)<=126 for c in text)
        (g.v/f'tui_v10_map_{name}.txt').write_text(text)
    g.run(sys.executable,'studio/browser_test.py')
    g.say('Gate 30 | Loopback HTTP/1.1, errors, USL fitting and replay')
    live(tmp,p)
    g.say('Gate 31 | Catalog rejection and unreachable target')
    for text in ['{','null','[0]','{}','[]',json.dumps([engine,engine]),json.dumps(dict(engine,workers=0))]:
        custom.write_text(text)
        assert 'panicked' not in g.cli('catalog','list','--catalog',custom,want=2)
    src.write_text((p/'cluster.infra').read_text().replace('kafka','kafak'))
    err=g.cli('check',src,want=2)
    assert 'E016' in err and 'Did you mean kafka' in err
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0))
        assert 'unreachable' in g.cli('live',*args(p),'--target-url',f'http://127.0.0.1:{sock.getsockname()[1]}/',want=2)
    g.say('Gate 32 | Bundle version and integrity')
    assert '1.4.0-rc.1' in g.cli('--version')
    g.run('sha256sum','--version')
    dest=Path('dist/syssim-v1.4.0-rc.1')
    for line in (dest/'SHA256SUMS.txt').read_text().splitlines():
        sha,name=line.split('  ',1)
        assert prev.prev.hashlib.sha256((dest/name).read_bytes()).hexdigest()==sha
if __name__=='__main__':
    with (g.v/'v10.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                prev.release(tmp/'v09.zip')
                extra(tmp)
            g.package(g.root.parent/'syssim-v1.0.zip','SysSim v1.0 gates 1-32 passed',15)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
