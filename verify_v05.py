"""Offline SysSim v0.5 release checks, including all v0.4 regression gates."""
import subprocess
import tempfile
import traceback
from pathlib import Path

import verify_v04 as gates
from verify_v04 import run, cli, sim, say, v, root


def terminal_checks(tmp):
    say('Gate 13 · Native terminal UI and deterministic TestBackend snapshots')
    run('cargo','test','--locked','-p','syssim-tui',env={'RUSTFLAGS':'-D warnings'})
    for package in ['syssim-ir','syssim-core','syssim-lang','syssim-hunt','syssim-emit','syssim-wasm']:
        tree = run('cargo','tree','--locked','-p',package,'--edges','normal')
        assert all(dep not in tree for dep in ['syssim-tui','ratatui','crossterm'])
    say('$ syssim tui < /dev/null  (captured stdout and stderr)')
    result = subprocess.run([sim,'tui'], stdin=subprocess.DEVNULL, capture_output=True)
    say(result.stderr.decode())
    assert result.returncode==2 and not result.stdout and b'TTY' in result.stderr
    assert len(result.stderr.splitlines())==1 and b'\x1b' not in result.stderr
    assert cli('tui','--snapshot','1x1','--ascii')=='T\n'
    small=cli('tui','--snapshot','40x12')
    assert 'Terminal too small' in small and '40x12' in small
    sections = dict(overview='TOPOLOGY',blast='BLAST RADIUS',optimize='UNIFIED DIFF',
                    policy='P008',source='QUICK-TUNE',export='docker-compose.yml')
    for tab,label in sections.items():
        args=['tui','--snapshot','120x36','--tab',tab,'--ascii','--no-color']
        first=cli(*args)
        second=cli(*args)
        assert first.encode()==second.encode() and label in first
        assert all(32<=c<=126 or c==10 for c in first.encode())
        assert len(first.splitlines())==36 and all(len(l)==120 for l in first.splitlines())
        (v/f'tui_{tab}.txt').write_bytes(first.encode())
        say(tab,'120x36 byte-identical')
    args=['tui',gates.prod,*gates.rules,'--snapshot','90x24','--seed','99']
    frame=cli(*args,env={'NO_COLOR':'1'})
    assert 'Seed 99' in frame and 'POLICY FAIL' not in frame
    assert frame==cli(*args,'--no-color')
    assert 'E011' in cli('tui',tmp/'floor.infra',*gates.load,'--snapshot','90x24','--tab','source')


def release(output=root.parent/'syssim-v0.5.zip'):
    with tempfile.TemporaryDirectory() as directory:
        tmp=Path(directory)
        gates.regression(tmp)
        terminal_checks(tmp)
    say('Gate 14 · Final native release and clean archive')
    run('cargo','build','--release','--locked','-p','syssim-cli')
    assert 'tui' in cli('--help') and '--snapshot' in cli('tui','--help')
    assert 'syssim-cli' in cli('--version')
    gates.package(output,'SysSim v0.5 gates 1-14 passed',15)


if __name__=='__main__':
    with (v/'v05.log').open('w',encoding='utf8') as gates.log:
        try:
            release()
        except BaseException:
            traceback.print_exc(file=gates.log)
            raise
