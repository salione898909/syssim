"""Record actual loopback HTTP arrival times from a generated burst workload.
Run manually to create a fresh sample on stdout. Verification uses the saved fixture.
"""
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, HTTPServer
from http.client import HTTPConnection
import json,threading,time

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        print(json.dumps(dict(timestamp_us=time.time_ns()//1000,endpoint=self.path,response_bytes=2)))
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'OK')
    def log_message(self,*args):
        pass

class Local(HTTPServer):
    request_queue_size=100

with Local(('127.0.0.1',0),Handler) as server:
    threading.Thread(target=server.serve_forever,daemon=True).start()
    def request(i):
        c=HTTPConnection(*server.server_address,timeout=4)
        c.request('GET','/buy' if i%3 else '/cart')
        assert c.getresponse().read()==b'OK'
        c.close()
    with ThreadPoolExecutor(8) as pool:
        for count,gap in [(2,.12),(18,.26),(16,.32),(4,0)]:
            list(pool.map(request,range(count)))
            time.sleep(gap)
    server.shutdown()
