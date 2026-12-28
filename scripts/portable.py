"""Generate a reproducible local Windows asset. Hosted release uses the MSVC archive digest."""
from pathlib import Path
import hashlib, zipfile
def package(stage):
    with zipfile.ZipFile(stage/'syssim-windows-x86_64.zip','w') as z:
        for name in ('syssim.exe','LICENSE','README.md'):
            z.writestr(zipfile.ZipInfo(name),(stage/name).read_bytes(),compress_type=zipfile.ZIP_DEFLATED)
    manifest=stage/'packaging/winget/salione898909.SysSim.yaml'
    digest=hashlib.sha256(Path(z.filename).read_bytes()).hexdigest().upper()
    lines=['    InstallerSha256: '+digest if 'InstallerSha256:' in line else line for line in manifest.read_text().splitlines()]
    manifest.write_text('\n'.join(lines)+'\n')
