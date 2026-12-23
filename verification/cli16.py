import json,subprocess,tempfile,time,os
from pathlib import Path
def test():
    with tempfile.TemporaryDirectory() as tmp:
        exe=Path('target/release/syssim'+('.exe' if os.name=='nt' else '')).resolve()
        def run(*args,code=0):
            r=subprocess.run([exe,*args],cwd=tmp,text=True,capture_output=True)
            assert r.returncode==code,(args,r.stdout,r.stderr)
            return r.stdout
        for p in ['node-pg-redis','java-hikari-redis','py-sqlalchemy-redis','minimal','go-redis-pg']:
            if p=='go-redis-pg':
                run('init','--preset',p)
                p='syssim'
            else:run('init',p,'--preset',p)
            assert 'ASCII true' in run('doctor',p)
            assert 'RECOVERED' in run('diff',p+'/stack.infra',p+'/candidate.infra')
        run('init','--preset','minimal',code=2)
        doc=Path(tmp)/'services.yml'
        doc.write_text('services: {web: {ports: ["8000:80"], environment: [POOL_MAX=4, REDIS_TIMEOUT=7ms, SECRET=hidden]}, data: {image: mariadb}, hot: {image: valkey}}')
        run('init','project','--from-compose',doc)
        src=Path(tmp)/'project/stack.infra'
        s=src.read_text()
        assert all(w in s for w in ['[TODO: verify]','8000:80','pool_max: 4','offline_latency: 7ms','database "data"','cache "hot"']) and 'hidden' not in s
        src.write_text(s.replace('pool_discipline: fifo','').replace('35ms','50ms').replace('max_retries: 0 retry_budget: 10%','max_retries: 2'))
        warnings=run('doctor','project')
        assert all(k in warnings for k in ['metastability','doomed','FIFO'])
        before='syssim/stack.infra'
        after='syssim/candidate.infra'
        args=['--prof','syssim/traffic.prof','--op','syssim/outage.op']
        t=time.monotonic()
        table=run('diff',before,after,*args,'--html','report.html')
        elapsed=time.monotonic()-t
        print(table,elapsed)
        assert table.isascii() and elapsed<1 and 'ok_p99' in table
        html=Path(tmp,'report.html').read_text()
        assert html.count('<svg')==6 and 'https://' not in html and 'syssim ' in html and 'Copy changes' in html
        limits=['--max-error-bps','100','--max-ok-p99-ms','50','--max-doomed-db-pct','10','--require-recovery']
        for path,code in [(before,1),(after,0)]:
            assert json.loads(run('check',path,*args,*limits,'--json',code=code))['pass']==(code==0)
        assert 'FAIL' in run('check',after,*args,'--max-ok-p99-ms','1','--github-comment',code=1)
        run('check',after,*args,'--max-doomed-db-pct','101',code=2)
if __name__=='__main__':test()
