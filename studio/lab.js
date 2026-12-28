(() => {
 const el=id=>document.getElementById('lab'+id), dlg=el('');
 const names=['Flash sale','SaaS cells','GPU inference','Agent workflow','Fintech','LLM gateway','Spot pool'];
 const defs=[
  [['replicas',1,16,2],['pool_max',1,32,3],['max_inflight',5,300,120]],
  [['cells',2,100,25]],
  [['prefill_nodes',2,12,2],['decode_nodes',2,16,4],['prefix_cache_hit_rate',0,100,60]],
  [['max_steps',1,32,10],['max_usd_per_task',.01,1,1,.01]],
  [['pool_max',1,64,12]],
  [['interactive_reserve_pct',0,100,70],['semantic_cache_hit_rate',0,1,0,.05]],
  [['spot_ratio',0,1,1,.1],['node_provision_ms',5000,150000,45000,5000],['pdb_min_available',0,10,0],['on_demand_fallback',0,1,0]]
 ];
 const faults=[['Kill Redis (Fail-Closed)',0,'kill cache'],['Kill Primary DB (Failover + RPO)',4,'kill primary'],['25x Noisy Neighbor',1,'noisy_neighbor'],['5x Flash Traffic Spike',0,'window 2s'],['Runaway Agent Tool Loop',3,'kill search_api'],['LLM Gateway 429 Storm',5,'workload /batch'],['Spot Reclaim Wave',6,'spot_reclaim_wave']];
 let p=0, values={}, active=[], ticket=0, timer;
 const encode=()=>btoa(JSON.stringify([p,values,active])).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 function restore(){
  if(!location.hash.startsWith('#lab='))return;
  try{
   const [idx,settings,flips]=JSON.parse(atob(location.hash.slice(5).replaceAll('-','+').replaceAll('_','/')));
   if(!Number.isInteger(idx)||!defs[idx]||!Array.isArray(flips))throw Error();
   const next={};
   for(const [key,min,max,d,step=1] of defs[idx]){
    const n=settings[key]??d;
    if(!Number.isFinite(n)||n<min||n>max||Math.abs(n/step-Math.round(n/step))>1e-6)throw Error();
    next[key]=n;
   }
   p=idx;values=next;active=faults.flatMap(([,i],j)=>i===p&&flips.includes(j)?[j]:[]);
   openLab();
  }catch{el('Open').title='Invalid share state'}
 }
 function openLab(){if(!dlg.open)dlg.showModal();render()}
 function choose(i){p=i;active=[];values={};render()}
 function buttons(parent,items,pressed,click){
  el(parent).replaceChildren(...items.map((name,i)=>{
   const b=document.createElement('button');b.textContent=name;b.setAttribute('aria-pressed',pressed(i));b.onclick=()=>click(i);return b
  }))
 }
 function render(){
  buttons('Tabs',names,i=>i===p,choose);
  buttons('Faults',faults.map(f=>f[0]),i=>active.includes(i),i=>{
   if(p!==faults[i][1]){p=faults[i][1];values={};active=[]}
   active=active.includes(i)?active.filter(j=>j!==i):[...active,i];render();
  });
  el('Controls').replaceChildren(...defs[p].map(([key,min,max,d,step=1])=>{
   const label=document.createElement('label'),input=document.createElement('input'),out=document.createElement('output');
   label.textContent=key.replaceAll('_',' ');values[key]??=d;out.value=values[key];
   Object.assign(input,{type:'range',id:'lab_'+key,min,max,step,value:values[key]});
   input.oninput=()=>{values[key]=input.valueAsNumber;out.value=input.value;update()};
   label.append(out,input);return label;
  }));update()
 }
 function source(v){
  let src=labSources[p].split('\n').filter(line=>!faults.some(([,i,word],j)=>i===p&&!active.includes(j)&&line.includes(word))).join('\n');
  for(const [key,n] of Object.entries(v)){
   if(key==='on_demand_fallback'){src=src.replace('on_demand_fallback: false','on_demand_fallback: '+Boolean(n));continue}
   const field=key.replace('_nodes','_gpus');
   src=src.replace(new RegExp('\\b'+field+': [0-9.]+'),field+': '+n)
  }
  if(p===0)src=src.replace('min: 2','min: '+v.replicas);
  return src
 }
 function update(){
  const rev=++ticket;clearTimeout(timer);
  history.replaceState(null,'','#lab='+encode());el('Share').textContent='Copy Share Link';
  el('Note').textContent='Simulating…';el('Read').removeAttribute('data-result');
  timer=setTimeout(async()=>{
   try{
    await studioReady;if(rev!==ticket)return;
    const [key,min,max,,step=1]=defs[p][0],points=[];
    for(const n of new Set([values[key],min,...[.25,.5,.75,1].map(x=>Math.round((min+x*(max-min))/step)*step)])){
     const q=await call('playground',source({...values,[key]:n}));if(rev!==ticket)return;
     points.push({...q,n})
    }
    const r=points[0],m=r.metrics;
    el('Read').innerHTML=['p99 · ms','Errors','USD / month','30d burn'].map((k,j)=>'<div>'+k+'<b>'+[(r.p99/1000).toFixed(3),(100*r.errors/r.requests).toFixed(2)+'%',r.cost.toFixed(2),r.burn.toFixed(2)+'×'][j]+'</b></div>').join('');
    const front=points.filter(a=>!points.some(b=>b.cost<=a.cost&&b.p99<=a.p99&&(b.cost<a.cost||b.p99<a.p99))).sort((a,b)=>a.cost-b.cost);
    const scale=(key,base,width)=>{const vals=points.map(x=>x[key]),lo=Math.min(...vals),span=Math.max(...vals)-lo;return a=>base+width*(span?(a[key]-lo)/span:.5)};
    const X=scale('cost',72,435),Y=scale('p99',150,-127);
    const line=front.map(a=>X(a)+','+Y(a)).join(' ');
    el('Plot').innerHTML='<path d="M50 8V164H529 M50 83H529" stroke="#34495e" fill="none"/><g fill="#99acc4"><text x="4" y="17">ms ↑</text><text x="365" y="187">USD / month →</text><text x="55" y="187">● active configuration</text></g><polyline fill="none" stroke="#57e4c5" stroke-width="2" points="'+line+'"/>'+points.slice().reverse().map(a=>'<circle cx="'+X(a)+'" cy="'+Y(a)+'" r="'+(a===r?8:5)+'" fill="'+(a===r?'#ff986e':front.includes(a)?'#57e4c5':'#94a9ca')+'"><title>'+key+' '+a.n+' · $'+a.cost.toFixed(2)+' · '+a.p99/1000+' ms</title></circle>').join('');
    el('Note').textContent=points.length+' configurations varying '+key+' · '+front.length+' on frontier · '+[r.waits+' DB waits',m.impacted_tenant_pct+'% tenants affected',m.kv_transfer_p99_us+' µs KV transfer p99',r.agent?.kill_switch_trips+' trips · $'+r.agent?.agent_avg_usd_per_task.toFixed(4)+' per task',m.rpo_lost_writes+' lost writes · '+m.reconnect_handshakes+' reconnects',r.gateway?.gateway_429_throttles+' throttles · '+r.gateway?.gateway_fallback_routed+' fallbacks · '+r.gateway?.gateway_interactive_p99_ms+' ms chat p99',r.spot?.spot_blackout_ms+' ms blackout · $'+r.spot?.spot_monthly_savings_usd+' saved per month'][p];
    el('Read').dataset.result=JSON.stringify(r);
   }catch(e){if(rev===ticket)el('Note').textContent=e.msg||String(e)}
  },80)
 }
 el('Open').onclick=openLab;el('Exit').onclick=()=>dlg.close();
 dlg.onclose=()=>{ticket++;history.replaceState(null,'',location.href.split('#')[0])};
 el('Reset').onclick=()=>choose(p);
 el('Share').onclick=async()=>{try{await navigator.clipboard.writeText(location.href);el('Share').textContent='Link copied'}catch{prompt('Copy this local link',location.href)}};
 addEventListener('hashchange',restore);restore();
})();
