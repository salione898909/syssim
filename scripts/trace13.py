"""Replay the two saved locks offline. Reconcile per-request intervals with core counters."""
from collections import Counter
import json
from verify_v11 import g,stack,sha,v

def replay(tmp,fresh):
    prefix='v13_unseen' if fresh else 'v13_retro'
    source=v/('blind_test_v13_unseen.json' if fresh else 'retrospective_v13.json')
    report=json.loads(source.read_bytes())
    infra=stack/('unseen_pool3.infra' if fresh else 'hard_with_timeout.infra')
    events=v/(prefix+'_events.jsonl')
    out=tmp/(prefix+'.json')
    g.cli('blind-test','--scoring-profile','v13-audit',infra,'--profile',v/('calibrated_'+prefix+'.prof'),
          stack/('unseen.op' if fresh else 'blind.op'),'--target-url',report['prediction']['target'],
          '--score-from-lock',v/('blind_prediction_'+prefix+'.lock.json'),'--rescore',source,
          '--trace-timeouts',events,'--json',out,'--md',tmp/(prefix+'.md'),want=int(not report['pass']))
    check=json.loads(out.read_bytes())
    assert check['source_sha256']==sha(source)
    for key in ('prediction','trials','scores','outcome','deadline_evidence'):
        assert check[key]==report[key],key
    rows={}
    for line in events.read_text().splitlines():
        entry=json.loads(line)
        if entry['phase']!='fault':continue
        e=entry['event']
        assert e['attempt']==0
        row=rows.setdefault((e['slot'],e['start_us']),{})
        assert e['event'] not in row
        row[e['event']]=e['at_us']
    assert len(rows)==1440
    totals=Counter()
    active=[]
    for r in rows.values():
        assert sum(k in r for k in ('deadline','other_error','success'))==1
        if 'enqueue' in r:
            assert ('acquire' in r)!=('queue_expired' in r)
            wait=r.get('acquire',r.get('queue_expired'))-r['enqueue']
            limit=28000 if fresh else 34000
            assert 0<=wait<=limit
            if 'acquire' in r:assert wait<limit
        if 'acquire' in r:
            held=r['release']-r['acquire']
            active.extend([(r['acquire'],1),(r['release'],-1)])
            totals['db_busy_us']+=held
            if 'success' not in r:
                totals['expired_holding']+=1
                totals['db_zombie_slot_us']+=held
        if 'queue_expired' in r:totals['expired_waiting']+=1
        if 'success' in r:totals['ok_count']+=1
    n=0
    for _,change in sorted(active):
        n+=change
        assert 0<=n<=(3 if fresh else 1)
    assert n==0
    for key in ['db_busy_us','db_zombie_slot_us','ok_count']:
        assert totals[key]==report['prediction']['fault'][key]
    assert totals['ok_count']+totals['expired_holding']+totals['expired_waiting']==len(rows)
    g.say(prefix,'outage intervals reconciled',dict(totals),'trace SHA-256',sha(events))
    return f"Offline replay accounted for all 1,440 simulated outage requests. {totals['ok_count']:,} succeeded, {totals['expired_waiting']:,} expired waiting and {totals['expired_holding']:,} expired holding a connection. The trace in verification/{events.name} has SHA-256 `{sha(events)}`."
