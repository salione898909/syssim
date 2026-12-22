"""Run the 18 inherited gates followed by project, editor, TUI and bundle checks."""
import os, json, tempfile, sys, traceback, hashlib
from pathlib import Path
import verify_v04 as g
import verify_v06
import verify_v07 as prev

v=g.v
windows=Path('target/x86_64-pc-windows-gnu/release/syssim.exe')
def project(tmp):
    g.say('Gate 19 · Import composition, project templates and formatter')
    g.run('cargo','test','--locked','-p','syssim-lang','--test','project',env={'RUSTFLAGS':'-D warnings'})
    demo=Path('examples/modular')
    g.cli('check',demo/'cluster.infra',demo/'load.op')
    g.cli('run',demo/'cluster.infra',demo/'load.op')
    g.cli('build',demo/'cluster.infra','--target','terraform','--out',tmp/'tf')
    a=g.fixture(tmp,'a.infra','import "b.infra"\ncluster a {}')
    g.fixture(tmp,'b.infra','import "a.infra"')
    assert 'E013 circular import a.infra -> b.infra -> a.infra' in g.cli('check',a,want=2)
    for path in ['../outside.infra','/outside.infra','missing.infra']:
        a.write_text(f'import "{path}"\ncluster a {{}}')
        assert 'E014' in g.cli('check',a,want=2)
    for t in ['api','flash-sale','multi-region','modular']:
        d=tmp/t
        g.cli('init',d,'--template',t)
        g.cli('init',d,'--template',t,want=2)
        assert all((d/n).is_file() for n in ['README.md','policy.json','.github/workflows/syssim.yml'])
        args=[d/'cluster.infra','--profile',d/'api.prof',d/'load.op']
        g.cli('check',*args,'--policy',d/'policy.json')
        g.cli('run',*args,'--json',tmp/'before.json')
        g.cli('fmt','--check',d)
        src=d/'cluster.infra'
        src.write_text('// preserved\n'+src.read_text().replace(' {','{'))
        diff=g.cli('fmt','--check',d,want=1)
        assert '--- ' in diff and '+++ ' in diff and '@@ ' in diff
        g.cli('fmt',d)
        once=src.read_bytes()
        g.cli('fmt',d)
        assert once==src.read_bytes() and once.startswith(b'// preserved')
        g.cli('fmt','--check',d)
        g.cli('run',*args,'--json',tmp/'after.json')
        assert (tmp/'before.json').read_bytes()==(tmp/'after.json').read_bytes()
        g.cli('init',d,'--template',t,'--force')

def editor():
    g.say('Gate 20 · Offline LSP and VS Code')
    g.run('timeout','30',sys.executable,v/'editor.py')
    for crate in ['syssim-core','syssim-wasm']:
        tree=g.run('cargo','tree','--locked','-p',crate,'--edges','normal')
        assert all(p not in tree for p in ['syssim-lsp','ratatui','crossterm','syssim-tui'])
    g.run('node','--check','editors/vscode/extension.js')
    for f in ['package.json','language-configuration.json','syntaxes/syssim.tmLanguage.json']:
        json.loads((Path('editors/vscode')/f).read_text())
    g.say('Client bundle and grammar syntax checked. VS Code GUI not exercised.')

def terminal():
    g.say('Gate 21 · Windows press filtering, mouse, palette, watch, report and layout')
    g.run(sys.executable,v/"terminal_session.py")
    g.run('cargo','test','-p','syssim-tui','--locked',env={'RUSTFLAGS':'-D warnings','SYSSIM_SNAPSHOT_DIR':str(v.resolve())})
    for tab in ('overview','capacity','palette','chaos'):
        frame=(v/f'tui_v08_{tab}.txt').read_bytes()
        assert len(frame.splitlines())==36 and all(c==10 or 32<=c<=126 for c in frame)
    for dim in ['60x18','80x24','120x36','160x48']:
        frame=g.cli('tui','examples/modular/cluster.infra','--profile','examples/modular/api.prof','examples/modular/load.op','--watch','--snapshot',dim)
        assert 'Summary: PASS' in frame and '||' not in frame and '++' not in frame and frame.isascii()
        (v/f'tui_v08_{dim}.txt').write_text(frame)

def release(output=g.root.parent/'syssim-v0.8.zip'):
    if 'SYSSIM_WINDOWS_EXE' not in os.environ:
        g.run('cargo','build','--locked','--release','--target','x86_64-pc-windows-gnu','-p','syssim-cli')
        os.environ['SYSSIM_WINDOWS_EXE']=str(windows)
    with tempfile.TemporaryDirectory() as folder:
        tmp=Path(folder)
        verify_v06.release(tmp/'legacy.zip')
        prev.scale(tmp)
        prev.validation(tmp)
        prev.bundle(tmp)
        project(tmp)
        editor()
        terminal()
        g.say('Gate 22 · Cross-platform staging, executables and editor client')
        dest=Path('dist/syssim-v1.4.0-rc.1')
        g.run(sys.executable,'scripts/release_bundle.py')
        files={line.split('  ',1)[1]:line[:64] for line in (dest/'SHA256SUMS.txt').read_text().splitlines()}
        for name,sha in files.items():
            assert hashlib.sha256((dest/name).read_bytes()).hexdigest()==sha
        assert {'syssim','syssim.exe','editors/vscode/extension.js','editors/vscode/package.json','studio/index.html','install.sh','install.ps1'}<=set(files)
        assert 'pei-x86-64' in g.run('objdump','-f',dest/'syssim.exe')
        assert 'elf64-x86-64' in g.run('objdump','-f',dest/'syssim')
        assert '1.4.0-rc.1' in g.run(dest/'syssim','--version')
        g.say('Verified',len(files),'SHA256 checksums. Cross-compiled Windows binary inspected, not run.')
    g.package(output,'SysSim v1.0 gates 1-22 passed',15)

if __name__=='__main__':
    with (v/'v08.log').open('w',encoding='utf8') as g.log:
        try: release()
        except BaseException:
            traceback.print_exc(file=g.log)
            raise
