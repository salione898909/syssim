"""Check the single-DB, no-retry v1.2 experiment. 34 ms is a reference annotation only."""
from pathlib import Path
from collections import Counter
import csv,json,statistics
root=Path(__file__).resolve().parent
report=json.loads((root/'rescore.json').read_text())
events=[json.loads(line) for line in (root/'events.jsonl').read_text().splitlines()]
results={}
for phase in ('high','fault'):
    groups={}
    for rec in events:
        if rec['phase']!=phase:continue
        e=rec['event']
        assert e['attempt']==0
        key=(e['slot'],e['start_us'])
        row=groups.setdefault(key,dict(start_us=e['start_us'],slot=e['slot']))
        name=e['event']
        assert name not in row
        row[name]=e['at_us']
        row['deadline_us']=e['deadline_us']
        if name=='acquire':row['required_us']=e['required_us']
    rows=sorted(groups.values(),key=lambda x:x['start_us'])
    assert len(rows)==report['deadline_evidence'][phase]['requests']
    for r in rows:
        assert ('acquire' in r)==('release' in r)
        assert sum(k in r for k in ['success','deadline','other_error'])==1
        if 'enqueue' in r:
            assert ('acquire' in r)!=('queue_expired' in r)
            r['wait_us']=r.get('acquire',r.get('queue_expired'))-r['enqueue']
        if 'acquire' in r:
            r['slack_us']=r['deadline_us']-r['acquire']
            r['held_us']=r['release']-r['acquire']
            r['doomed']=r['required_us']>r['slack_us']
            assert r['held_us']==min(r['required_us'],r['slack_us'])
            assert r['doomed']==('deadline' in r)
        if 'deadline' in r:
            assert r['deadline']==r['deadline_us']
            r['outcome']='expired_waiting' if 'queue_expired' in r else 'expired_holding'
        else:r['outcome']='success' if 'success' in r else 'other_error'
    with (root/(phase+'.csv')).open('w',newline='') as f:
        w=csv.DictWriter(f,fieldnames=['start_us','slot','enqueue','wait_us','acquire','deadline_us','slack_us','required_us','held_us','release','queue_expired','success','deadline','other_error','doomed','outcome'])
        w.writeheader();w.writerows(rows)
    held=sorted([r for r in rows if 'acquire' in r],key=lambda x:x['acquire'])
    assert all(a['release']<=b['acquire'] for a,b in zip(held,held[1:]))
    doomed=[r for r in held if r['doomed']]
    busy=sum(r['held_us'] for r in held)
    wasted=sum(r['held_us'] for r in doomed)
    late=[r for r in held if r.get('wait_us',0)>34000]
    results[phase]=dict(outcomes=Counter(r['outcome'] for r in rows),queued=sum('enqueue' in r for r in rows),
        admitted=len(held),doomed=len(doomed),after_34ms=len(late),doomed_after_34ms=sum(r['doomed'] for r in late),
        busy_us=busy,doomed_us=wasted,doomed_pct=100*wasted/busy,
        median_doomed_slack_us=statistics.median(r['slack_us'] for r in doomed) if doomed else None,
        median_doomed_wait_us=statistics.median(r['wait_us'] for r in doomed) if doomed else None,
        required_us=sorted(set(r['required_us'] for r in held)))
    if doomed:print(doomed[len(doomed)//2])
print(json.dumps(results,indent=2))
(root/'summary.json').write_text(json.dumps(results,indent=2)+'\n')
