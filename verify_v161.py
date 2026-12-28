"""Run the 74 inherited gates and four v2.2.0 checks without publishing anything."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import traceback
from zipfile import ZipFile
from verify_v16 import g, v, regress, complete, launch
from scripts.audit151 import check
from scripts.replay161 import replay

FROZEN = ['docker-evidence','docker-v151-b','docker-v160-c','third-party-bench/evidence','third-party-bench/evidence-v161']
DIST = Path('dist/syssim-v2.2.0')


def checkout(tmp):
    # Works in a source ZIP too. Test the actual files and attributes in a new repository.
    src = tmp/'audit-source'
    dst = tmp/'autocrlf'
    for folder in [*FROZEN, 'crates/syssim-tui/src']:
        shutil.copytree(folder,src/folder)
    for name in ['.gitattributes','scripts/audit151.py','scripts/witness16.sh','scripts/witness16.ps1',
                 'scripts/witness16.py','docs/EXTERNAL_SCORING_PROTOCOL.md','docs/SCORING_SPEC_V14_1.md']:
        (src/name).parent.mkdir(parents=True,exist_ok=True)
        shutil.copyfile(name,src/name)
    def git(*args):
        g.run('git','-C',src,*args)
    git('init','-q')
    git('add','.')
    git('add','--renormalize','.')
    git('-c','user.name=Audit','-c','user.email=offline@invalid.test','commit','-qm','Test checkout')
    g.run('git','clone','--no-hardlinks','-q','-c','core.autocrlf=true',src,dst)
    assert g.run('git','-C',dst,'config','core.autocrlf').strip()=='true'
    g.run(sys.executable,dst/'scripts/audit151.py','--check')
    for folder in FROZEN:
        for file in Path(folder).rglob('*'):
            if file.is_file():
                assert file.read_bytes()==(dst/file).read_bytes(),file
    return dst


def additions(tmp):
    g.say('Gate 75 | fresh core.autocrlf=true clone, evidence trees and scoring policy')
    check()
    dst=checkout(tmp)
    g.say('Gate 76 | connection limit, execution cores, partial failure and occupancy')
    log=g.run('cargo','test','--locked','-p','syssim-core','--test','physics161','--','--nocapture')
    assert '3 passed' in log and '0 failed' in log
    g.say('Gate 77 | offline parallel replay with original locks and profiles')
    result=replay()
    assert result==json.loads((v/'retro161.json').read_bytes())
    g.say(result)
    g.say('Gate 78 | witness launchers abort on a pre-existing Git index lock')
    lock=dst/'.git/index.lock'
    lock.write_bytes(b'stale-lock-fixture')
    commands=[['bash','scripts/witness16.sh'],[sys.executable,'scripts/witness16.py'],
              ['pwsh','-NoProfile','-NonInteractive','-File','scripts/witness16.ps1']]
    for cmd in commands:
        for phase in ['lock','score']:
            p=subprocess.run([*cmd,'kutt',phase],cwd=dst,capture_output=True,timeout=20)
            assert p.returncode!=0 and b'index.lock' in p.stderr and lock.read_bytes()==b'stale-lock-fixture',p
            g.say(cmd[0],phase,'blocked before publishing, lock intact')
    dest=tmp/'inherited.zip'
    g.package(dest,'v2.2.0 candidate | all local gates executed, hosted jobs and new trials pending',15)
    with ZipFile(dest) as z:
        for folder in FROZEN:
            for path in Path(folder).rglob('*'):
                if path.is_file():assert path.read_bytes()==z.read('syssim/'+path.as_posix())
        lines=(DIST/'SHA256SUMS.txt').read_text().splitlines()
        for line in lines:
            digest,name=line.split('  ',1)
            assert hashlib.sha256(z.read('syssim/'+DIST.as_posix()+'/'+name)).hexdigest()==digest
        assert 'syssim/verify_v161.py' in z.namelist()
    g.say('78/78 engineering gates passed |',len(lines),'of',len(lines),'digests verified | no public trial or hosted CI claim')


if __name__=='__main__':
    if not __debug__:sys.exit('Assertions required')
    with (v/'v161.log').open('w',encoding='utf8') as g.log:
        try:
            with tempfile.TemporaryDirectory() as folder:
                tmp=Path(folder)
                regress(tmp)
                complete(tmp)
                launch(tmp)
                additions(tmp)
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
