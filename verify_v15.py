"""Offline release gates, using the frozen observations for all historical comparisons."""
from pathlib import Path
import tempfile,traceback
from verify_v14 import g,v,regress,inherited

def complete(tmp):
    from scripts.matrix14 import matrix
    from scripts.finish14 import finish
    live=inherited(tmp)
    results=matrix(tmp)
    finish(tmp,results,live,patch=True)
    from scripts.audit141 import audit
    audit(tmp)
    from scripts.audit15 import verify
    verify(tmp)
    from scripts.audit151 import production
    production(tmp)

def main():
    with (v/'v151.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                complete(tmp)
        except Exception:
            traceback.print_exc(file=g.log)
            raise
if __name__=='__main__':main()
