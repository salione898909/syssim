"""Run the previous release checks and exercise ASCII UI behavior."""
from pathlib import Path
import tempfile
import traceback
import verify_v04 as g
import verify_v05

def release(output=g.root.parent/'syssim-v0.6.zip'):
    with tempfile.TemporaryDirectory() as tmp:
        verify_v05.release(Path(tmp)/'v05-regression.zip')
    g.say('Gate 15 · Console layouts, mouse, HA and default ASCII')
    g.run('cargo','test','--locked','-p','syssim-tui',env={'RUSTFLAGS':'-D warnings'})
    assert 'Terraform HCL' in g.cli('build','--help')
    for tab in ['overview','blast','optimize','policy','source','export']:
        frame=g.cli('tui','--tab',tab,'--snapshot','120x36')
        assert frame.isascii() and frame==(g.v/f'tui_{tab}.txt').read_text()
        assert 'q Quit' in frame.splitlines()[-1]
        if tab=='overview':
            assert 'P004' in frame and 'p99 Latency' in frame
        if tab=='optimize':
            assert 'HA Safe Mode: ON' in frame
        (g.v/f'tui_v06_{tab}.txt').write_text(frame)
    for dim in ['40x12','60x18','80x24','160x48']:
        frame=g.cli('tui','--snapshot',dim)
        assert frame.isascii()
        assert ('Terminal too small' in frame if dim=='40x12' else 'q Quit' in frame.splitlines()[-1])
        (g.v/f'tui_v06_{dim}.txt').write_text(frame)
    g.say('Headless TestBackend checks on Linux. Native Windows conhost not exercised.')
    g.package(output,'SysSim v0.6 gates 1-15 passed',15)

if __name__=='__main__':
    with (g.v/'v06.log').open('w',encoding='utf8') as g.log:
        try:
            release()
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
