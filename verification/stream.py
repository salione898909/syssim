"""Isolate peak child RSS from Cargo and the browser tests on Linux."""
import json, resource, subprocess, time
from pathlib import Path

src = Path('benchmarks/stream')
previous = None
for trial in range(2):
    dest = Path('verification/ten-million.json')
    start = time.perf_counter()
    subprocess.run(['target/release/syssim','run',src/'api.infra','--profile',src/'api.prof',
                    src/'ten.op','--seed','42','--json',dest],check=True)
    seconds = time.perf_counter()-start
    peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    print(f'Trial {trial+1} · 10M requests · {seconds:.4f} s · peak child RSS {peak} KiB',flush=True)
    raw = dest.read_bytes()
    data = json.loads(raw)
    assert data['requests']==10_000_000 and data['errors']==0 and data['pass']
    assert seconds < 3.5 and peak <= 16384
    assert previous is None or previous==raw
    previous = raw
print('10M replay byte-identical')
