"""Build a local release, optionally including a cross-compiled Windows CLI."""
from pathlib import Path
import hashlib, os, shutil, subprocess, tempfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
subprocess.run(['cargo','build','--release','--locked','-p','syssim-cli'],check=True)
name = 'syssim.exe' if os.name=='nt' else 'syssim'
dest = root/'dist/syssim-v2.2.0'
dest.parent.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
    stage = Path(tmp)/dest.name
    stage.mkdir()
    shutil.copy2(root/'target/release'/name,stage/name)
    if os.environ.get('SYSSIM_WINDOWS_EXE') and name!='syssim.exe':
        win = Path(os.environ['SYSSIM_WINDOWS_EXE'])
        if win.read_bytes()[:2]!=b'MZ':
            raise ValueError('Expected a Windows executable')
        shutil.copy2(win,stage/'syssim.exe')
    for src in ('examples','action','editors/vscode','benchmarks/blind_test_stack','benchmarks/third_party'):
        shutil.copytree(src,stage/src,ignore=shutil.ignore_patterns('node_modules','__pycache__','.git','results-*'))
    for src in ('LICENSE','SECURITY.md','CONTRIBUTING.md','docs/EXTERNAL_TRIALS_LEDGER.md','docs/EXTERNAL_SCORING_PROTOCOL.md','docs/SCORING_SPEC_V14_1.md','docs/EXTERNAL_BLIND_TEST_TEMPLATE.md','docs/SCORING_SPEC_V14.md','docs/ACCURACY_REPORT.md','README.md','studio/index.html','install.sh','install.ps1'):
        (stage/src).parent.mkdir(exist_ok=True)
        shutil.copy2(src, stage/src)
    from vsix import build
    build(stage/'syssim.vsix')
    for src in ('docs/CLI_REFERENCE.md','docs/SCALE_18.md','docs/PLATFORM_20.md','docs/ADOPTION_21.md','docs/ENTERPRISE_22.md','action.yml','packaging/winget/salione898909.SysSim.yaml','docs/MCP_SERVER.md','docs/LAUNCH_POSTS.md','packaging/homebrew/syssim.rb','docs/WITNESS_16.md'):
        (stage/src).parent.mkdir(exist_ok=True,parents=True)
        shutil.copy2(src,stage/src)
    if (stage/'syssim.exe').exists():
        import portable
        portable.package(stage)
    lines=[]
    for path in sorted(stage.rglob('*'),key=lambda p:p.as_posix()):
        if path.is_file():
            lines.append(hashlib.sha256(path.read_bytes()).hexdigest()+'  '+path.relative_to(stage).as_posix()+'\n')
    (stage/'SHA256SUMS.txt').write_bytes(''.join(lines).encode())
    if dest.exists():
        if not (dest/'SHA256SUMS.txt').is_file():
            raise ValueError('Unrecognized destination, move it before rebuilding')
        dest.rename(Path(tmp)/'old')
    stage.rename(dest)
print(f'Staged {len(lines)} files in {dest.relative_to(root)}')
