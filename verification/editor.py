"""Drive the release executable over framed stdio, with imported and unsaved sources."""
from pathlib import Path
import json, subprocess, tempfile

with tempfile.TemporaryDirectory(prefix='syssim editor ') as tmp:
    root=Path(tmp)
    exe=Path('target/release/syssim')
    child=subprocess.Popen([exe,'lsp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def send(method,params=None,request=False):
        msg={'jsonrpc':'2.0','method':method,'params':params or {}}
        if request: msg['id']=7
        data=json.dumps(msg,ensure_ascii=False).encode()
        child.stdin.write(f'Content-Length: {len(data)}\r\n\r\n'.encode()+data)
        child.stdin.flush()
        if request: return read()['result']
    def read():
        head=child.stdout.readline()
        assert head.startswith(b'Content-Length: '),head
        n=int(head.split(b':')[1])
        assert child.stdout.readline()==b'\r\n'
        return json.loads(child.stdout.read(n))
    def edit(event,uri,text):
        p={'textDocument':{'uri':uri,'version':1,'languageId':'syssim'}}
        if event=='didOpen': p['textDocument']['text']=text
        if event=='didChange': p['contentChanges']=[{'text':text}]
        if event=='didSave': p['text']=text
        send('textDocument/'+event,p)
        notification=read()
        assert notification['method']=='textDocument/publishDiagnostics'
        assert notification['params']['uri']==uri,notification
        return notification['params']['diagnostics']
    def query(name,row,col):
        return send('textDocument/'+name,{'textDocument':{'uri':uri},'position':{'line':row,'character':col}},True)
    try:
        caps=send('initialize',{},True)['capabilities']
        assert caps['hoverProvider'] and caps['definitionProvider']
        send('initialized')
        uri=(root/'cluster.infra').as_uri()
        (root/'hosts.infra').write_text('host linux {ram:4GB}\n')
        src='cluster demo{\nimport "hosts.infra"\nnode api service on linux{replicas:3 min_replicas:2}\nroute /buy: api\n}'
        assert not edit('didOpen',uri,src)
        hover=query('hover',2,6)['contents']['value']
        assert all(t in hover for t in ['api','linux','replicas 3','min_replicas 2','/month','USL']),hover
        assert query('definition',3,13)['range']['start']=={'line':2,'character':5}
        host=query('definition',2,21)
        assert host['uri']==(root/'hosts.infra').as_uri() and host['range']['start']=={'line':0,'character':5}
        assert {'replicas','autoscale','api','linux','kafka','vllm','rust_axum'} <= {c['label'] for c in query('completion',2,35)}
        formatted=query('formatting',0,0)[0]['newText']
        assert '  node api service on linux {' in formatted and formatted.endswith('\n')
        configured=src.replace('min_replicas:2','min_replicas:2 max_in_flight:40').replace('route /buy: api','node db postgres on linux { pool_discipline: random }\nroute /buy: api')
        assert not edit('didChange',uri,configured)
        for row,field,expected in [(2,'max_in_flight','Per-replica'),(3,'pool_discipline','Go database/sql')]:
            pos=configured.splitlines()[row].index(field)+2
            assert expected in query('hover',row,pos)['contents']['value']
            assert field in {c['label'] for c in query('completion',row,pos)}
        bad=src.replace('replicas:3','replicas:1')
        diag=edit('didChange',uri,bad)[0]
        assert diag['code']=='E011' and diag['range']['start']=={'line':2,'character':bad.splitlines()[2].index('1')},diag
        assert not edit('didSave',uri,src)
        cycle='import "cluster.infra"\ncluster demo {}'
        assert edit('didOpen',uri,cycle)[0]['code']=='E013'
        assert edit('didChange',uri,'import "../outside.infra"')[0]['code']=='E014'
        assert not edit('didChange',uri,src)
        assert not edit('didOpen',(root/'load.op').as_uri(),'scenario s {duration:2s workload /buy constant 100rps}')
        assert send('shutdown',{},True) is None
        send('exit')
        assert child.wait(timeout=5)==0
        print('LSP lifecycle, diagnostics, hover, imported definition, completion and formatting passed.')
    finally:
        if child.poll() is None: child.kill()
