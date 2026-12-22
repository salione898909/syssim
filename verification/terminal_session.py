"""Exercise real raw mode and watch reloads in an isolated Linux pseudoterminal."""
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

exe=Path('target/release/syssim').resolve()
with tempfile.TemporaryDirectory() as folder:
    project=Path(folder)
    subprocess.run([exe,'init',project,'--template','modular'],check=True)
    fd,tty=pty.openpty()
    fcntl.ioctl(tty,termios.TIOCSWINSZ,struct.pack('HHHH',36,120,0,0))
    proc=subprocess.Popen([exe,'tui','cluster.infra','--profile','api.prof','load.op','--watch'],
                          cwd=project,stdin=tty,stdout=tty,stderr=tty,env={**os.environ,'TERM':'xterm-256color'})
    os.close(tty)
    def collect(seconds,keys=b''):
        if keys:
            os.write(fd,keys)
        until=time.monotonic()+seconds
        out=b''
        while time.monotonic()<until:
            if select.select([fd],[],[],.04)[0]:
                try:
                    out+=os.read(fd,65536)
                except OSError:
                    break
        return out
    try:
        collect(.6)
        assert proc.poll() is None
        collect(.3,b'\x10')
        collect(.3,b'chaos\r')
        collect(.4,b'\r')
        collect(1.1,b'S')
        report=project/'syssim_report.json'
        data=json.loads(report.read_text())
        assert data['verdict']=='FAIL' and data['errors']==1000 and data['second']==4
        print('Injected gateway fault at 4s, 1000 errors in 5000 requests')
        source=project/'services.infra'
        good=source.read_text()
        source.write_text(good.replace('replicas: 3','replicas: 1'))
        assert b'E011' in collect(1.2)
        source.write_text(good)
        collect(1.2)
        collect(1.1,b'S')
        data=json.loads(report.read_text())
        assert data['errors']==0 and data['verdict']=='PASS'
        collect(.2,b'q')
        assert proc.wait(timeout=3)==0
        print('120x36 raw terminal, Ctrl+P, report overwrite and recovery after an imported file change passed')
    finally:
        if proc.poll() is None:
            proc.kill()
        os.close(fd)
