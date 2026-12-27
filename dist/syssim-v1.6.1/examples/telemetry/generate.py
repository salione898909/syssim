"""Rebuild synthetic OTLP and range-query fixtures."""
from pathlib import Path
import json
root=Path(__file__).resolve().parent
def attrs(**kw):
    return [{"key":k,"value":{"stringValue":v} if isinstance(v,str) else {"intValue":str(v)}} for k,v in kw.items()]
groups={"edge":[],"orders":[]}
for j in range(16):
    t=1735689600000000000+j*8000000
    def span(n,parent,name,start,end,kind,**kw):
        sid=lambda x:f"{(j+1)*100+x:016x}"
        s=dict(traceId=f"{j+1:032x}",spanId=sid(n),name=name,startTimeUnixNano=str(t+start*1000),endTimeUnixNano=str(t+end*1000),kind=kind,status={"code":1},attributes=attrs(**kw))
        if parent:s["parentSpanId"]=sid(parent)
        groups["edge" if n<=2 else "orders"].append(s)
    span(1,0,"POST /order",0,2100+j*5,2,**{"http.route":"/order","http.request.body.size":1024,"http.response.body.size":2048,"http.request.method":"POST"})
    span(2,1,"POST orders",100,1950,3,**{"peer.service":"orders"})
    span(3,2,"POST /order",150,1890,2,**{"http.route":"/order"})
    span(4,3,"GET",300,580,3,**{"peer.service":"cache","db.system":"redis","db.operation":"GET"})
    if j%4:span(5,3,"SELECT orders",600,1100,3,**{"server.address":"db","db.system":"postgresql","db.operation":"SELECT"})
    span(6,3,"INSERT orders",1150,1750,3,**{"peer.service":"db","db.system":"postgresql","db.operation":"INSERT"})
    span(7,3,"publish",1600,2010,4,**{"messaging.destination.name":"events_queue"})
resources=[dict(resource={"attributes":attrs(**{"service.name":k})},scopeSpans=[dict(scope={"name":"syssim.fixture"},spans=v)]) for k,v in groups.items()]
(root/'otel_flash_sale.json').write_text(json.dumps({"resourceSpans":resources},indent=2))
rows=[]
ns=[1,2,3,4,5,6,10,16,16,10,6,5,4,3,2,1]
for name,values in {"http_requests_rps":[600]*6+[3600]*4+[600]*6,"concurrency":ns,"throughput_rps":[round(300*n/(1+(.002+.00001*n)*(n-1)),5) for n in ns],"http_p99_seconds":[.012+.0003*n for n in ns],"http_error_rate":[.0004*n for n in ns]}.items():
    rows.append(dict(metric={"__name__":name,"service":"orders","route":"/order"},values=[[1735689600+j*2,str(x)] for j,x in enumerate(values)]))
(root/'prom_flash_sale.json').write_text(json.dumps({"status":"success","data":{"resultType":"matrix","result":rows}},indent=2))
