"""Offline release checks. Public witnesses require a separate operator."""
from verify_v161 import g, v, regress, complete, launch, additions
from pathlib import Path
import sys, tempfile, traceback

def main():
    if not __debug__:
        sys.exit("Enable assertions")
    with (v/'v220.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                complete(tmp)
                launch(tmp)
                additions(tmp)
                from scripts.production170 import verify
                staging = tmp/'production170'
                staging.mkdir()
                verify(staging)
                from scripts.scale180 import gates
                gates(tmp)
                from scripts.platform200 import platform_gates
                platform_gates(tmp)
                from scripts.adoption210 import adoption
                adoption(tmp)
                from scripts.enterprise220 import enterprise
                enterprise(tmp)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise

if __name__=='__main__':
    main()
