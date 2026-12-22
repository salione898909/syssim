"""Standalone Linux timing process so Cargo RSS does not affect measurements."""
import resource
from pathlib import Path
import subprocess
from time import perf_counter
import json
ex=Path('examples/flash_sale')
sim='target/release/syssim'
for letter in ['a','b']:
    path=Path('verification')/(letter+'.json')
    start=perf_counter()
    subprocess.run([sim,'run',ex/'flash_sale.infra','--profile',ex/'order_api.prof',ex/'black_friday.op','--seed','42','--json',path,'--timeseries','verification/ts.json'],check=True)
    elapsed=perf_counter()-start
    peak=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    print(f'{path} {elapsed:.4f} s · peak child RSS {peak} KiB',flush=True)
    data=json.loads(path.read_text())
    assert data['requests']==1000000 and data['pass']
    assert elapsed<1.0 and peak<16384
    assert data['timeseries']==json.loads(Path('verification/ts.json').read_text())
subprocess.run(['diff','verification/a.json','verification/b.json'],check=True)
print('PASS 1M requests · byte-identical replay · performance and memory')
