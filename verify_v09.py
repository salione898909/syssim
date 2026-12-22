"""Run v1.0 regression, cloud, import, IDE and packaging checks."""
import json, tempfile, traceback
from pathlib import Path
import verify_v04 as g
import verify_v08 as prev

def terraform(source,dest):
    g.cli('build',source,'--target','terraform','--out',dest)
    g.run('terraform','fmt','-check',dest)
    g.run('cargo','test','--locked','-p','syssim-emit','--test','hcl','hcl_from_cli',env={'RUSTFLAGS':'-D warnings','SYSSIM_HCL_DIR':str(dest.resolve())})
def release(output=g.root.parent/'syssim-v1.4.0-rc.1.zip'):
    with tempfile.TemporaryDirectory() as folder:
        tmp=Path(folder)
        prev.release(tmp/'prev.zip')
        g.say('Gate 23 | Cloud dependencies and progressive delivery')
        root=Path('examples/real_world')
        for d,t in zip(['ecommerce_payments','ai_inference_pipeline','fintech_ledger'],['ecommerce','ai-pipeline','fintech']):
            p=root/d
            src=p/'cluster.infra'
            args=[src,'--profile',p/'api.prof',p/'load.op']
            g.cli('check',*args)
            g.cli('run',*args)
            terraform(src,tmp/d)
            g.cli('init',tmp/t,'--template',t)
            g.cli('check',tmp/t/'cluster.infra','--profile',tmp/t/'api.prof',tmp/t/'load.op')
        bad=tmp/'bad.infra'
        bad.write_text((root/'ecommerce_payments/cluster.infra').read_text().replace('10%','100%'))
        assert 'E015' in g.cli('check',bad,want=2)
        g.say('Gate 24 | Terraform state and scenario discovery')
        f=tmp/'import.infra'
        g.cli('import','--from-tfstate',root/'sample.tfstate','--out',f)
        g.cli('check',f)
        g.cli('run',f)
        report=g.v/'scenarios.json'
        assert 'PASS' in g.cli('test',root,'--json',report)
        rows=json.loads(report.read_text())
        assert len(rows)==3 and all(r['pass'] for r in rows)
        g.say('Gate 25 | Terminal editing, packets, themes, printable snapshots')
        g.run('cargo','test','--locked','-p','syssim-tui',env={'RUSTFLAGS':'-D warnings'})
        for tab in ['source','overview']:
            text=g.cli('tui','--snapshot','120x36','--tab',tab)
            assert text==g.cli('tui','--snapshot','120x36','--tab',tab,'--no-fx')
            assert all(c=='\n' or 32<=ord(c)<=126 for c in text)
            (g.v/f'tui_v09_{tab}.txt').write_text(text)
        g.say('Gate 26 | Verify release checksums')
        dest=Path('dist/syssim-v1.4.0-rc.1')
        for line in (dest/'SHA256SUMS.txt').read_text().splitlines():
            sha,name=line.split('  ',1)
            assert prev.hashlib.sha256((dest/name).read_bytes()).hexdigest()==sha
    g.package(output,'SysSim v1.0 gates 1-26 passed',15)
if __name__=='__main__':
    with (g.v/'v09.log').open('w',encoding='utf8') as g.log:
        try: release()
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
