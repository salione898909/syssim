"""Append both local reports to Section 7. Does not send data or modify evidence."""
from pathlib import Path
import hashlib,json,statistics

def summary(name):
    root=Path('docker-v151-'+name)
    lock=(root/'blind_prediction_docker.lock.json').read_bytes()
    digest=hashlib.sha256(lock).hexdigest()
    assert digest==(root/'blind_prediction_docker.lock.json.sha256').read_text().strip()
    assert digest in (root/'WITNESS_POST.md').read_text()
    entries=[json.loads(s) for s in (root/'attempt_log.jsonl').read_text().splitlines()]
    rows=[]
    for e in entries:
        if e['event']!='START':continue
        done=next((x for x in entries if x['event']=='FINISH' and x['attempt_id']==e['attempt_id']),{})
        result=done.get('status','UNFINISHED')
        delta='unavailable'
        if result=='COMPLETED':
            data=json.loads((root/(e['report_stem']+'.json')).read_bytes())
            assert data['lock_sha256']==digest==e['lock_sha256']
            assert data['prediction']==json.loads(lock) and data['outcome']==done['blind_test_verdict']
            result=data['outcome']
            if data.get('retrospective'):result+=' (retrospective)'
            if data.get('trials'):
                median=statistics.median(x['fault']['error_bps'] for x in data['trials'])
                delta=f"{(data['prediction']['fault']['error_bps']-median)/100:+.3f} pp"
        rows.append(f"| {name.upper()} | {e['attempt_number']} | {result} | {delta} | {e.get('witness_url')} | [All evidence](../{root}/) |")
    if not rows:raise ValueError('No scoring attempts')
    return rows

if __name__=='__main__':
    if not __debug__:raise RuntimeError('Run with assertions enabled')
    path=Path('docs/ACCURACY_REPORT.md')
    text=path.read_text(encoding='utf8')
    marker='Pending Issues #2 and #3. <!-- v151-results -->'
    if text.count(marker)!=1:raise ValueError('Check existing results before editing')
    table=['| Test | Attempt | Recorded outcome | Median error miss | Witness | Files |','|---|---:|---|---:|---|---|',*summary('a'),*summary('b')]
    path.write_text(text.replace(marker,'\n'.join(table)),encoding='utf8')
