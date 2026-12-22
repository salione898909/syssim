"""Run the inherited gates and immutable first-attempt v14 experiments."""
from pathlib import Path
import tempfile,sys,os,json,traceback
from verify_v13 import regress,g,v,stack,sha

def inherited(tmp):
    from scripts.validate13 import experiment
    from scripts.trace13 import replay
    from scripts.report13 import docker
    assert experiment(False,tmp)
    assert not experiment(True,tmp)
    for name in ('blind_test_v13_unseen','retrospective_v13'):
        file=v/(name+'.json')
        assert sha(file)==sha(Path('audit/v13')/file.name)
        assert json.loads(file.read_bytes())['outcome']=='INCONCLUSIVE'
    replay(tmp,False)
    replay(tmp,True)
    g.say('Gate 39 PASS (Gate 39 criteria only; CLI verdict INCONCLUSIVE)')
    g.say('Gate 40 historical INCONCLUSIVE reproduced')
    live=docker(tmp)
    g.say('Gate 42 | Historical checksums and original report')
    orig=Path('dist/syssim-v1.3.0')
    hashes=Path('audit/v13/SHA256SUMS.txt').read_text().splitlines()
    assert len(hashes)==89
    for line in hashes:
        h,file=line.split('  ',1)
        assert sha(orig/file)==h
    assert sha(orig/'docs/ACCURACY_REPORT.md')==sha(Path('audit/v13/ACCURACY_REPORT.md'))
    return live

def complete(tmp):
    live=inherited(tmp)
    from scripts.matrix14 import matrix
    results=matrix(tmp)
    from scripts.finish14 import finish
    finish(tmp,results,live)

def main():
    with (v/'v14.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                complete(tmp)
        except Exception:
            traceback.print_exc(file=g.log)
            raise
if __name__=='__main__':main()
