"use strict";
const $ = (id) => document.getElementById(id),
  esc = (x) =>
    String(x)
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;");
const icons = {
  folder: "M3 5h7l2 3h9v12H3Z",
  play: "M6 4l13 8-13 8Z",
  pause: "M8 5v14M16 5v14",
  reset: "M3 5v6h6M4 11a8 8 0 1 1 2 7",
  code: "M7 7l-5 5 5 5M17 7l5 5-5 5M14 4l-4 16",
  graph: "M9 3h6v5H9ZM3 16h6v5H3ZM15 16h6v5h-6ZM12 8v4M6 16v-4h12v4",
  export: "M12 15V3m-5 5 5-5 5 5M4 14v6h16v-6",
  expand: "M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6",
  target: "M12 2v5m0 10v5M2 12h5m10 0h5M20 12a8 8 0 1 1-16 0 8 8 0 1 1 16 0",
  spark: "M10 3l2 7 7 2-7 2-2 7-2-7-6-2 6-2ZM19 2v5m-2.5-2.5h5",
  throughput: "M2 12h5l3-8 4 16 3-8h5",
  latency: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 6v6l4 2",
  error: "M12 3 2 20h20ZM12 9v4m0 3v.5",
  money: "M17 7c0-5-11-4-11 1s12 2 12 8-12 5-12 1M12 2v20",
  Gateway: "M4 20V6l8-3 8 3v14M9 20V9h6v11M2 15h20m-3-3 3 3-3 3",
  Service: "M12 2 3 7v10l9 5 9-5V7ZM3 7l9 5 9-5M12 12v10M7 5l9 5",
  Redis: "m2 7 10-5 10 5-10 5ZM2 12l10 5 10-5M2 17l10 5 10-5",
  PostgresCluster:
    "M3 6c0-5 18-5 18 0s-18 5-18 0v12c0 5 18 5 18 0V6M3 12c0 5 18 5 18 0",
  Queue: "M3 6h4v12H3ZM10 6h4v12h-4ZM17 6h4v12h-4Z",
  host: "M3 3h18v7H3ZM3 14h18v7H3ZM7 6.5h2m-2 11h2",
};
const path = (k) =>
  `<path d="${icons[k] || icons.Service}" stroke="currentColor" fill="${k === "play" ? "currentColor" : "none"}" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.7"/>`;
const icon = (k) => `<i><svg viewBox="0 0 24 24">${path(k)}</svg></i>`;
document
  .querySelectorAll("[data-i]")
  .forEach((el) => (el.outerHTML = icon(el.dataset.i)));
const files = ["infra", "prof", "op"],
  colors = ["#56e4c6", "#ae98ff", "#ff8979", "#efbf7a", "#70b2ff"];
const usd = (x) =>
    x.toLocaleString("en-US", { style: "currency", currency: "USD" }),
  bytes = (x) =>
    x >= 2 ** 30
      ? (x / 2 ** 30).toFixed(2) + " GiB"
      : (x / 2 ** 20).toFixed(1) + " MiB";
let worker,
  serial = 0,
  jobs = new Map(),
  ver = 0,
  sources,
  tab = 0,
  diagnostic,
  ir,
  report,
  debounce,
  timer,
  busy = false;
function call(method, ...args) {
  const id = ++serial;
  return new Promise((resolve, reject) => {
    jobs.set(id, { resolve, reject });
    worker.postMessage({ method, args, id });
  });
}
function setup() {
  worker = new Worker(
    URL.createObjectURL(new Blob([workerSource], { type: "text/javascript" })),
  );
  worker.onmessage = ({ data: { id, result, error } }) => {
    const job = jobs.get(id);
    jobs.delete(id);
    if (job) error ? job.reject(error) : job.resolve(result);
  };
  worker.onerror = (e) => {
    jobs.forEach((j) => j.reject({ msg: e.message }));
    jobs.clear();
  };
  return call(
    "init",
    Uint8Array.from(atob(binary), (c) => c.charCodeAt(0)),
  );
}
function status(text, cls = "") {
  $("status").textContent = text;
  $("status").className = cls;
}
const code = $("code");
function paint() {
  $("syntax").innerHTML =
    code.value
      .split("\n")
      .map((line, j) => {
        const error =
          diagnostic?.file === files[tab] && diagnostic.line === j + 1;
        const html = line
          .split(
            /("(?:[^"]*)"|#.*|\/\/.*|\b(?:node|link|cluster|host|route|workload|assert|scenario|chaos|profile|endpoint|usl|async|on_miss|failover|autoscale|on|for|at|kill|kill_host|kill_region|delay)\b|\b(?:true|false|\d[\d._]*[a-zA-Z%]*))/g,
          )
          .map((t, i) => {
            if (i % 2 === 0) return esc(t);
            const k = t.startsWith('"')
              ? "ins"
              : /^(#|\/\/)/.test(t)
                ? "small"
                : /^(\d|true|false)/.test(t)
                  ? "u"
                  : "b";
            return `<${k}>${esc(t)}</${k}>`;
          })
          .join("");
        return `<em>${j + 1}</em><span class="${error ? "bad" : ""}">${html || " "}</span>`;
      })
      .join("\n") + "\n ";
  code.onscroll();
}
code.onscroll = () => {
  $("syntax").scrollTop = code.scrollTop;
  $("syntax").scrollLeft = code.scrollLeft;
};
function position() {
  let a = code.value.slice(0, code.selectionStart).split("\n");
  $("pos").textContent = "Ln " + a.length + "  Col " + (a.at(-1).length + 1);
}
code.onclick = code.onkeyup = position;
function select(idx) {
  tab = idx;
  code.value = sources[tab];
  code.setSelectionRange(0, 0);
  code.scrollTop = 0;
  code.scrollLeft = 0;
  $("file").textContent =
    ($("preset").value === "imported"
      ? "imported"
      : !["compound","windows","oom_stress","flash_sale"].includes($("preset").value)
        ? ["cluster","api","load"][idx]
      : $("preset").value === "oom_stress"
        ? "stress"
        : [
            "flash_sale",
            "order_api",
            $("preset").value === "windows" ? "windows" : "black_friday",
          ][idx]) +
    "." +
    files[idx];
  document
    .querySelectorAll("[data-tab]")
    .forEach((b) =>
      b.classList.toggle("active", Number(b.dataset.tab) === idx),
    );
  paint();
  position();
}
$("tabs").onclick = (e) => {
  if (e.target.dataset.tab != null) select(+e.target.dataset.tab);
};
function showError(e) {
  diagnostic = e;
  const d = $("diagnostic");
  d.className = e ? "bad" : "";
  d.textContent = e
    ? `${e.code || "Error"}  ${e.file || ""} ${e.line || ""}:${e.col || ""}  ${e.msg || e}`
    : "✓   Compiled successfully";
  paint();
}
$("diagnostic").onclick = () => {
  if (!diagnostic?.file) return;
  select(files.indexOf(diagnostic.file));
  const p =
    code.value
      .split("\n")
      .slice(0, diagnostic.line - 1)
      .reduce((a, l) => a + l.length + 1, 0) +
    diagnostic.col -
    1;
  code.focus();
  code.setSelectionRange(p, p + 1);
  code.scrollTop = Math.max(0, diagnostic.line * 22 - 100);
};
function controls(ready) {
  for (const k of ["opt", "blast", "hunt", "export", "play", "time", "compare"])
    $(k).disabled = !ready;
}
code.oninput = () => {
  stop();
  controls(false);
  sources[tab] = code.value;
  paint();
  position();
  const v = ++ver;
  status("Edited");
  clearTimeout(debounce);
  debounce = setTimeout(async () => {
    let x = await call("compile_and_check", ...sources);
    if (v === ver) showError(x.code ? x : null);
  }, 260);
};
code.onkeydown = (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
    e.preventDefault();
    run();
  }
  if (e.key === "Tab") {
    e.preventDefault();
    code.setRangeText("  ", code.selectionStart, code.selectionEnd, "end");
    code.oninput();
  }
};
function preset() {
  sources = presets[$("preset").value].slice();
  diagnostic = null;
  select(0);
  run();
}
$("preset").onchange = $("reset").onclick = preset;
function stop() {
  clearInterval(timer);
  timer = null;
  $("play").innerHTML = icon("play");
}
function loading(b) {
  busy = b;
  $("preset").disabled = b;
  $("reset").disabled = b;
  $("import").disabled = b;
  $("run").disabled = b;
  $("run").querySelector("span").textContent = b
    ? "Simulating…"
    : "Run simulation";
}
async function run() {
  stop();
  clearTimeout(debounce);
  const v = ++ver;
  controls(false);
  loading(true);
  status("Simulating…");
  try {
    const x = await call("compile_and_check", ...sources);
    if (v !== ver) return;
    if (x.code) throw x;
    if (!x.scenarios.length)
      throw {
        file: "op",
        line: 1,
        col: 1,
        code: "E000",
        msg: "Add a scenario",
      };
    showError(null);
    const result = await call("simulate", ...sources, null, 1048576);
    if (v !== ver) return;
    report = result;
    ir = x;
    const [label,tint]=({empirical_calibrated:["CALIBRATED","#7aefa6"],telemetry_ingested:["TELEMETRY","#54dce0"]})[ir.provenance]||["ESTIMATE","#f7bd65"];
    $("confidence").textContent="["+label+"]";
    $("confidence").style.color=tint;
    status(
      result.pass ? "✓ SLA passed" : "SLA failed",
      result.pass ? "pass" : "fail",
    );
    const s = ir.scenarios[0];
    $("seed").textContent =
      `Seed ${s.seed}  ·  ${report.requests.toLocaleString("en-US")} requests`;
    const last = report.timeseries.length - 1;
    $("time").max = last;
    $("time").value = Math.min(
      last,
      Math.floor((s.chaos_events[0]?.at || 0) / 1e6) + 2,
    );
    $("zones").innerHTML = s.chaos_events
      .map(
        (f) =>
          `<span style="left:${(100 * f.at) / s.duration_us}%;width:${(100 * Math.max(0, Math.min(f.end, s.duration_us) - f.at)) / s.duration_us}%"></span>`,
      )
      .join("");
    $("ticks").innerHTML = Array.from(
      { length: 6 },
      (_, i) => `<span>${Math.round((last * i) / 5)}s</span>`,
    ).join("");
    controls(true);
    render();
  } catch (e) {
    if (v === ver) {
      status("Check input", "fail");
      showError(e);
      if (e.file) $("diagnostic").click();
    }
  } finally {
    loading(false);
  }
}
$("run").onclick = run;
$("play").onclick = () => {
  if (timer) {
    stop();
    return;
  }
  const r = $("time");
  if (r.value === r.max) r.value = 0;
  $("play").innerHTML = icon("pause");
  timer = setInterval(() => {
    r.value = +r.value + 1;
    render();
    if (r.value === r.max) stop();
  }, 220);
};
$("time").oninput = () => {
  stop();
  render();
};
$("expand").onclick = () => $("topology").classList.toggle("big");
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") $("topology").classList.remove("big");
});
const kind = (n) => Object.keys(n.kind)[0];
let layout = "route", inspectId = 0;
$("layout").onchange = (e) => { layout = e.target.value; render(); };
function architecture(b) {
  const physical=layout==="host", graph=$("graph");
  const tier=n=>({frontend:0,edge:0,gateway:1,realtime:1,service:2,ai_inference:2,broker:3})[n.engine?.spec?.category] ??
    ({Cdn:0,Gateway:1,Service:2,Queue:3})[kind(n)] ?? 4;
  const labels=physical ? ir.hosts.map(h=>h.name+' / '+h.region+' / '+h.cpu_cores+' cores') :
    ["L0   Edge & client","L1   Ingress & mesh","L2   Services & AI","L3   Streaming","L4   Data & external"];
  const positions=[],nodes=[],frames=[],edges=[];
  let y=16;
  const width=878;
  labels.forEach((label,idx)=>{
    const items=ir.nodes.filter(n=>(physical?n.host_id:tier(n))===idx);
    const height=Math.max(1,Math.ceil(items.length/4))*79+30;
    frames.push('<rect x="10" y="'+y+'" width="858" height="'+height+'" rx="9" fill="#111e30" stroke="#31425b"/><text x="26" y="'+(y+20)+'" font-size="13" fill="#98bbd8">'+esc(label)+'</text>');
    items.forEach((n,j)=>{
      const x=348+(j%4-(Math.min(4,items.length-4*Math.floor(j/4))-1)/2)*207, top=y+31+Math.floor(j/4)*79;
      positions[n.id]=[x+90,top+23];
      const label=(n.engine?.spec?.id || kind(n))+'   '+b.node_load_pct[n.id]+'%';
      nodes.push('<g tabindex="0" role="button" data-hop="'+n.id+'" transform="translate('+x+' '+top+')"><rect width="182" height="47" rx="7" fill="#172b40" stroke="'+(inspectId===n.id?'#62e8c3':'#476582')+'"/><text x="12" y="19" fill="#eef6ff" font-size="14">'+esc(n.name.slice(0,21))+'</text><text x="12" y="36" fill="#9bb9cf" font-size="12">'+esc(label.slice(0,25))+'</text></g>');
    });
    y+=height+18;
  });
  for(const l of ir.links){
    const [x,a]=positions[l.from],[z,d]=positions[l.to],dir=d>=a?1:-1;
    const start=a+dir*24,end=d-dir*24,mid=a===d?a+41:(a+d)/2;
    const skip=Math.abs(a-d)>130,side=z<439?-1:1;
    const lane=side===1 ? 859-l.id%4*4 : 18+l.id%4*3;
    const route=skip?'M'+x+' '+start+' V'+(start+dir*17)+' H'+lane+' V'+(end-dir*34)+' H'+z+' V'+end:
      'M'+x+' '+start+' V'+mid+' H'+z+' V'+(a===d?d+25:end);
    const tx=skip?lane-(side===1?7:-7):(x+z)/2+6;
    const selected=l.from===inspectId||l.to===inspectId;
    const call=ir.endpoints.flatMap(e=>e.steps).find(st=>st.link===l.id)?.call;
    const stroke=call==="Async"?"#edb775":call==="OnMiss"?"#ae90ff":"#50cebf";
    edges.push('<path fill="none" stroke="'+stroke+'" stroke-width="'+(selected?2:1.3)+'" opacity="'+(selected?1:.58)+'" marker-end="url(#tip)" d="'+route+'"/><text x="'+tx+'" text-anchor="'+(skip&&side===1?'end':'start')+'" y="'+(mid-4)+'" font-size="11" stroke="#0b111b" stroke-width="3" paint-order="stroke" fill="'+stroke+'">'+esc(l.protocol)+'</text>');
  }
  graph.setAttribute("viewBox","0 0 "+width+" "+y);
  graph.style.minWidth="730px";graph.style.minHeight=Math.max(260,y*.85)+"px";
  graph.innerHTML='<defs><marker id="tip" markerWidth="6" markerHeight="6" refX="5" refY="3" orient="auto"><path d="M0 0L6 3L0 6Z" fill="#50cebf"/></marker></defs>'+frames.join("")+edges.join("")+nodes.join("");
  graph.querySelectorAll('[data-hop]').forEach(el=>{
    el.onclick=()=>{inspectId=+el.dataset.hop;architecture(b)};
    el.onkeydown=e=>{if(e.key==="Enter")el.click()};
  });
  const n=ir.nodes[inspectId]||ir.nodes[0];
  $("hop").textContent=n ? [n.name+' · '+ir.hosts[n.host_id].name+' · '+(n.engine?.spec?.id||kind(n)),...ir.links.filter(l=>l.from===n.id||l.to===n.id).map(l=>ir.nodes[l.from].name+' → '+ir.nodes[l.to].name+' / '+l.protocol+' +'+(l.base_latency_us/1000).toFixed(2)+' ms')].join("   |   "):"";
}
function topology(b, faults) {
  $("hop").hidden=layout==="route";
  if(layout!=="route") return architecture(b);
  const nodes = ir.nodes,
    links = ir.links,
    edges = new Map();
  for (const e of ir.endpoints)
    for (const s of e.steps) if (s.link !== null) edges.set(s.link, s.call);
  if (!edges.size) links.forEach((l) => edges.set(l.id, "Sync"));
  const depth = nodes.map(() => 0);
  for (let i = 0; i < nodes.length; i++) {
    let changed = false;
    for (const [id] of edges) {
      let { from, to } = links[id];
      if (depth[to] <= depth[from]) {
        depth[to] = depth[from] + 1;
        changed = true;
      }
    }
    if (!changed) break;
  }
  const levels = [...new Set(depth)].sort((a, c) => a - c),
    cols = levels.map((d) => nodes.filter((n) => depth[n.id] === d));
  const rows = Math.max(1, ...cols.map((c) => c.length)),
    W = Math.max(820, cols.length * 257),
    H = Math.max(272, rows * 80 + 50),
    pos = [],
    width = 178;
  cols.forEach((c, i) =>
    c.forEach(
      (n, j) =>
        (pos[n.id] = [
          cols.length === 1
            ? (W - width) / 2
            : 42 + (i * (W - width - 84)) / (cols.length - 1),
          30 + ((H - 40) * (j + 0.5)) / c.length,
        ]),
    ),
  );
  let svg = `<rect x="15" y="16" width="${W - 30}" height="${H - 30}" rx="12" fill="#111d2b55" stroke="#35455a" stroke-dasharray="5 5"/>`;
  const captions = ir.hosts
    .map(
      (h) =>
        h.name +
        "  ·  " +
        h.cpu_cores +
        " vCPU  ·  " +
        (h.ram_bytes / 2 ** 30).toFixed(0) +
        " GiB",
    )
    .join("    /    ");
  svg += `<g style="color:#95abc5" transform="translate(33 25) scale(.68)">${path("host")}</g><text x="56" y="38" font-size="12" fill="#a0b1c9">${esc(captions)}</text>`;
  for (const [id, callType] of edges) {
    const l = links[id],
      a = pos[l.from],
      z = pos[l.to],
      x = a[0] + width,
      y = a[1],
      u = z[0],
      v = z[1],
      mid = (u + x) / 2;
    const col =
        callType === "Sync"
          ? colors[0]
          : callType === "Async"
            ? colors[3]
            : colors[1],
      dash = callType === "Async" ? "2 5" : callType === "Sync" ? "" : "7 5";
    const d = `M${x} ${y} C${mid + 25} ${y} ${mid - 25} ${v} ${u - 5} ${v}`;
    svg += `<path fill="none" stroke="${col}" opacity=".8" stroke-width="1.8" stroke-dasharray="${dash}" d="${d}"/><path fill="${col}" d="M${u - 8} ${v - 4}l8 4-8 4Z"/><circle r="3" cx="${x}" cy="${y}" fill="${col}"/>`;
  }
  for (const n of nodes) {
    const [x, y] = pos[n.id],
      k = kind(n),
      cfg = n.kind[k],
      util = b.node_load_pct[n.id],
      fault = faults.find(
        (f) =>
          (f.target === n.id && ["Kill", "CpuThrottle", "Leak"].includes(f.fault)) ||
          (f.fault === "KillHost" && f.target === n.host_id) ||
          (f.fault === "KillRegion" && ir.hosts[f.target].region === ir.hosts[n.host_id].region),
      );
    const accent =
      fault || util > 90
        ? colors[2]
        : {
            Service: colors[1],
            Gateway: colors[0],
            Redis: colors[2],
            PostgresCluster: colors[4],
            Queue: colors[3], Cdn:colors[0], ObjectStore:colors[4], ExternalApi:colors[2],
          }[k];
    const sub = {
      Service: "Service × " + (b.active_replicas?.[n.id] ?? cfg.replicas),
      Gateway: "Gateway",
      PostgresCluster:
        "PG " + cfg.primary_count + "P / " + cfg.replica_count + "R",
      Redis: "Redis",
      Queue: "Queue", Cdn:"CDN", ObjectStore:"Storage", ExternalApi:"API",
    }[k];
    svg += `<g transform="translate(${x} ${y - 29})"><title>${esc(n.name)} · ${sub} · ${util}% peak utilization · ${esc(ir.hosts[n.host_id].name)}</title>
 <rect width="${width}" height="58" rx="9" fill="${fault ? "#301e27" : "#172230"}" stroke="${fault ? accent : "#35465c"}"/>
 <rect x="11" y="12" width="34" height="34" rx="8" fill="${accent}" opacity=".13"/>
 <g transform="translate(17 18) scale(.92)" style="color:${accent}">${path(k)}</g>
 <text x="55" y="24" font-size="14" font-weight="600" fill="#eef4ff">${esc(n.name.slice(0, 14))}</text>
 <text x="55" y="42" font-size="11.5" fill="${fault ? accent : "#9cacc2"}">${fault ? fault.fault.toUpperCase() + (fault.count ? " × " + fault.count : "") : sub}</text>
 <circle cx="164" cy="15" r="3.5" fill="${fault || util > 90 ? colors[2] : util > 70 ? colors[3] : colors[0]}"/>
 <text x="165" y="42" text-anchor="end" fill="#b3bfd3" font-size="11" font-family="monospace">${util}%</text></g>`;
  }
  const g = $("graph");
  g.setAttribute("viewBox", `0 0 ${W} ${H}`);
  g.style.minWidth = Math.max(630, W * 0.75) + "px";
  g.style.minHeight = rows > 3 ? H * 0.8 + "px" : "";
  g.innerHTML = svg;
}

function render() {
  const sec = +$("time").value,
    ts = report.timeseries,
    b = ts[sec],
    s = ir.scenarios[0],
    faults = s.chaos_events.filter(
      (f) => f.at < (sec + 1) * 1e6 && f.end > sec * 1e6,
    );
  $("clock").textContent = sec + "s / " + (ts.length - 1) + "s";
  $("fault").className = faults.length ? "active" : "";
  $("fault").textContent =
    faults
      .map(
        (f) =>
          f.fault +
          " · " +
          (f.fault === "KillRegion" ? ir.hosts[f.target].region :
           f.fault === "KillHost" ? ir.hosts[f.target].name :
           (["Loss", "Delay", "Partition"].includes(f.fault) ? ir.links : ir.nodes)[f.target].name) +
          (f.count ? " × " + f.count : ""),
      )
      .join("  /  ") || "No active faults";
  $("zones").style.background =
    `linear-gradient(90deg,#52daba ${(sec / Math.max(1, ts.length - 1)) * 100}%,#303c50 0)`;
  const metrics = [
    ["throughput", "Throughput", b.rps.toLocaleString("en-US"), "rps"],
    ["latency", "p99 latency", b.p99_us.toLocaleString("en-US"), "µs"],
    ["error", "Error rate", (b.error_rate_bps / 100).toFixed(2), "%"],
    ["money", "Monthly cost", usd(report.cost.monthly_usd), ""],
  ];
  $("metrics").innerHTML = metrics
    .map(
      ([k, t, v, u], i) =>
        `<${i === 3 ? "button" : "div"} class="metric" style="--tone:${colors[i]}"><label>${icon(k)}${t}</label><b>${v}</b><small>${u}</small></${i === 3 ? "button" : "div"}>`,
    )
    .join("");
  $("metrics").lastChild.onclick = cost;
  let scale = document.getElementById("scale-metrics");
  if (!scale) { scale=document.createElement("div"); scale.id="scale-metrics"; $("metrics").after(scale); }
  scale.hidden = report.ttft_p99_us === undefined;
  if (!scale.hidden) scale.textContent = ["kv_transfer_p99_us","prefix_cache_saved_tokens","prefill_gpu_util_pct","decode_gpu_util_pct","wal_lag_us","rpo_lost_writes","failover_blackout_ms","reconnect_storm_errors","reconnect_handshakes","ttft_p50_us","ttft_p95_us","ttft_p99_us","tpot_p50_us","tpot_p95_us","tpot_p99_us","kv_cache_peak_pct","kv_cache_oom_rejects","output_tokens_per_sec","usd_per_1m_output_tokens","autoscale_scale_events","warming_replicas_peak","peak_replicas","overload_window_ms","impacted_tenant_pct","unaffected_tenant_p99_us","impacted_tenant_p99_us","isolation_cost_overhead_usd"].map(k=>k+" "+(report[k]==null?"n/a":Number(report[k].toFixed(3)))).join("  ·  ");
  topology(b, faults);
  const sum = (a) => a.reduce((x, y) => x + y, 0);
  const charts = [
    [
      "Latency & errors",
      ["p99", (x) => x.p99_us, (v) => v + " µs", 0],
      ["Errors", (x) => x.error_rate_bps, (v) => (v / 100).toFixed(2) + "%", 2],
    ],
    [
      "Host memory",
      ["RAM", (x) => sum(x.host_ram_bytes), bytes, 1],
      ["Swap", (x) => sum(x.host_swap_bytes), bytes, 3],
    ],
    [
      "Database",
      ["Pool", (x) => x.db_pool_pct, (v) => v + "%", 4],
      ["Lag", (x) => x.repl_lag_us, (v) => v + " µs", 0],
    ],
  ];
  const X = (i) => (i * 300) / Math.max(1, ts.length - 1);
  $("plots").innerHTML = charts
    .map(([title, ...lines], idx) => {
      let legend = "",
        svg = "";
      for (const [name, get, format, c] of lines) {
        const vals = ts.map(get),
          max = vals.reduce((a, x) => Math.max(a, x), 1),
          min = vals.reduce((a, x) => Math.min(a, x), Infinity),
          lo = min === max ? 0 : Math.max(0, min - (max - min) * 0.12);
        const Y = (v) => 76 - (66 * (v - lo)) / (max - lo),
          gradient = "fill" + idx + "_" + c;
        legend += `<span style="--tone:${colors[c]}">${name} <b>${format(vals[sec])}</b></span>`;
        const coords = vals
          .map((v, i) => X(i).toFixed(2) + "," + Y(v).toFixed(2))
          .join(" ");
        svg += `<defs><linearGradient id="${gradient}" x2="0" y2="1"><stop stop-color="${colors[c]}" stop-opacity=".2"/><stop offset="1" stop-color="${colors[c]}" stop-opacity="0"/></linearGradient></defs><polygon points="0,78 ${coords} 300,78" fill="url(#${gradient})"/><polyline points="${coords}" stroke="${colors[c]}" fill="none" stroke-linejoin="round" stroke-width="1.8" vector-effect="non-scaling-stroke"/><circle r="3.2" cx="${X(sec)}" cy="${Y(vals[sec])}" fill="${colors[c]}" stroke="#0d1219"/>`;
      }
      return `<div class="chart"><strong>${title}</strong><div>${legend}</div><svg viewBox="0 0 300 92" preserveAspectRatio="none" role="img" aria-label="${title}"><path d="M0 10H300 M0 43H300 M0 76H300" stroke="#293648" stroke-dasharray="3 4"/><path d="M${X(sec)} 1v78" stroke="#8998ad" stroke-dasharray="3 3"/>${svg}<g fill="#8293ac" font-size="10"><text y="91">0s</text><text x="300" y="91" text-anchor="end">${ts.length - 1}s</text></g></svg></div>`;
    })
    .join("");
  document.querySelectorAll(".chart svg").forEach(
    (s) =>
      (s.onclick = (e) => {
        stop();
        let r = s.getBoundingClientRect();
        $("time").value = Math.round(
          ((e.clientX - r.left) / r.width) * (ts.length - 1),
        );
        render();
      }),
  );
}
const modal = $("modal"),
  body = $("body");
function openPanel(title, html) {
  stop();
  $("modalTitle").textContent = title;
  body.innerHTML = html;
  if (!modal.open) modal.showModal();
}
$("close").onclick = () => modal.close();
function download(file, text) {
  let a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  a.download = file;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}
function cost() {
  const c = report.cost;
  openPanel(
    "Cost & optimization",
    `<h2>${usd(c.monthly_usd)} / month</h2>
 <p>Per million successful requests · ${c.usd_per_million_success == null ? "N/A" : "$" + c.usd_per_million_success.toFixed(4)}</p>
 ${ir.hosts
   .map(
     (
       h,
     ) => `<div class="row"><strong>${esc(h.name)}</strong> ${esc(h.cloud.toUpperCase())} · ${esc(h.region || "default")} <div class="spacer"></div>${usd(c.hosts[h.id])}</div>
 ${ir.nodes
   .filter((n) => n.host_id === h.id)
   .map(
     (n) =>
       `<p class="row">↳ ${esc(n.name)}<span class="spacer"></span>${usd(c.nodes[n.id])}</p>`,
   )
   .join("")}`,
   )
   .join("")}
 <hr><div class="row">Egress included in host totals <div class="spacer"></div>${usd(c.egress_usd)}</div>
 <p>Reference rates · 730 hours. Estimates include host capacity and additional service reservations.</p>
 <label class="row"><input id="ha" type="checkbox">Enforce HA (min 2 replicas + N-1 survival)</label>
 <div class="row"><button id="go"  class="primary">Find recommendations</button><select id="budget" aria-label="Optimization trials"><option value="6">6 trials</option><option value="16">16 trials</option><option value="32">32 trials</option></select></div><div id="picks"></div>`,
  );
  $("ha").onchange = () => $("picks").replaceChildren();
  $("go").onclick = async () => {
    const target = $("picks");
    $("go").disabled = true;
    target.textContent = "Running Rust simulations locally…";
    try {
      const ha = $("ha"), trials = +$("budget").value;
      ha.disabled = true;
      const standard = await call("optimize_infra", ...sources, trials);
      const res = ha.checked ? await call("optimize_ha", ...sources, trials) : standard;
      const summary = x => x.recommendations.length ? usd(x.recommendations[0].monthly_usd) + "/mo" : "No viable plan";
      target.innerHTML =
        (ha.checked ? `<div class="trade"><div>Standard<strong>${summary(standard)}</strong></div><div>${res.ha_n_minus_1_verified ? "N-1 verified" : "N-1 required"}<strong>${summary(res)}</strong></div></div>` : "") +
        `<p>${res.evaluated} candidates · ${res.frontier.length} Pareto points. Roles can share one architecture. Check replica redundancy before applying.</p>` +
        res.recommendations
          .map(
            (p, j) =>
              `<hr><div class="row"><strong>${p.label}</strong><div class="spacer"></div>${usd(p.monthly_usd)}/mo · ${p.p99_us} µs · ${p.error_rate_bps} bps<button data-pick="${j}">Apply</button></div><pre>${esc(p.diff)}</pre>`,
          )
          .join("");
      target.querySelectorAll("button").forEach(
        (btn) =>
          (btn.onclick = () => {
            sources[0] = res.recommendations[btn.dataset.pick].infra;
            modal.close();
            select(0);
            run();
          }),
      );
      target.scrollIntoView({ block: "nearest" });
    } catch (e) {
      target.textContent = e.msg || String(e);
    } finally {
      if ($("go")) $("ha").disabled = $("go").disabled = false;
    }
  };
}
$("opt").onclick = cost;
$("hunt").onclick = async () => {
  openPanel(
    "Chaos hunter",
    '<p>Testing failure thresholds in the local Rust engine…</p><div id="found"></div>',
  );
  const target = $("found");
  try {
    let hits = await call("hunt", ...sources, 17);
    target.previousSibling.textContent =
      "Single-fault trials from the clean workload. " +
      hits.length +
      " failures found.";
    target.innerHTML = hits
      .map(
        (h, i) =>
          `<hr><div class="row"><b>${esc(h.fault)}</b> Seed ${h.seed} <div class="spacer"></div><button data-id="${i}">Save .op</button></div><p>${h.adjacent_pass ? "Next lower value passed" : "Upper bound only"}</p>`,
      )
      .join("");
    target
      .querySelectorAll("button")
      .forEach(
        (b) =>
          (b.onclick = () => download("fail.op", hits[b.dataset.id].scenario)),
      );
  } catch (e) {
    target.previousSibling.textContent = e.msg || String(e);
  }
};
$("export").onclick = () => {
  const names = {
    docker: "docker-compose.yml",
    envoy: "envoy.yaml",
    k8s: "kubernetes.yaml", terraform: "syssim.tf",
  };
  openPanel(
    "Infrastructure export",
    `<div class="row"><select id="format" aria-label="Manifest">${Object.entries(
      names,
    )
      .map(([k, v]) => `<option value="${k}">${k==="terraform"?"Terraform (.tf)":v}</option>`)
      .join(
        "",
      )}</select><div class="spacer"></div><button id="copy">Copy</button><button class="primary" id="download">Download</button></div><p>For Compose, save the Envoy file in the same folder.</p><pre id="manifest"></pre>`,
  );
  const fmt = $("format"),
    view = $("manifest");
  fmt.onchange = async () => {
    let k = fmt.value;
    $("copy").disabled = $("download").disabled = true;
    try {
      const yaml = await call("emit_manifest", sources[0], k);
      if (k === fmt.value) {
        if(k==="terraform") view.innerHTML = esc(yaml).replace(/^(resource|variable|output|provider|terraform)\b/gm,'<b style="color:#59e7ce">$1</b>');
        else view.textContent = yaml;
        $("copy").disabled = $("download").disabled = false;
      }
    } catch (e) {
      view.textContent = e.msg || String(e);
    }
  };
  fmt.onchange();
  $("copy").onclick = async () => {
    try {
      await navigator.clipboard.writeText(view.textContent);
      $("copy").textContent = "Copied";
    } catch {
      const r = document.createRange();
      r.selectNodeContents(view);
      getSelection().removeAllRanges();
      getSelection().addRange(r);
      $("copy").textContent = "Press Ctrl+C";
    }
  };
  $("download").onclick = () => download(names[fmt.value], view.textContent);
};
controls(false);
const studioReady=setup()
  .then(preset)
  .catch((e) => status(e.msg || String(e), "fail"));

function inputPane(compare) {
  const title = compare ? "Compare architecture" : "Import infrastructure";
  const help = compare
    ? "Use your current architecture as the base. Paste a candidate .infra to compare both using the same profile, operation and seed."
    : "Choose a manifest or paste YAML. Review the generated infrastructure before replacing the editor contents. Files stay in this browser.";
  openPanel(
    title,
    "<p>" +
      help +
      '</p><div class="row">' +
      (compare
        ? ""
        : '<select id="origin"><option>Docker Compose</option><option>Kubernetes</option></select>') +
      '<input type="file" id="localFile" aria-label="Choose source file"></div><textarea id="inputData" spellcheck="false" aria-label="Input source"></textarea><div class="row"><button id="process" class="primary">' +
      (compare ? "Compare now" : "Generate .infra") +
      '</button></div><div id="output"></div>',
  );
  const data = $("inputData"),
    target = $("output"),
    process = $("process");
  if (compare) data.value = sources[0];
  $("localFile").onchange = async (e) => {
    const f = e.target.files[0];
    if (f) data.value = await f.text();
  };
  process.onclick = async () => {
    process.disabled = true;
    target.textContent = "Working locally…";
    try {
      const src = data.value;
      const result = compare
        ? await call("compare_infra", sources[0], src, sources[1], sources[2])
        : await call("import_manifest", src, $("origin").selectedIndex === 1);
      target.innerHTML =
        "<pre>" +
        esc(result) +
        '</pre><div class="row"><button id="saveOutput">Download</button><button class="primary" id="applyOutput">' +
        (compare ? "Apply candidate" : "Replace editor & run") +
        "</button></div>";
      $("saveOutput").onclick = () =>
        download(compare ? "pr_report.md" : "imported.infra", result);
      $("applyOutput").onclick = () => {
        if (compare) sources[0] = src;
        else {
          sources = [
            result,
            "profile imported { endpoint / { cpu_cost: 500us } }",
            "scenario imported { duration: 30s seed: 42 workload / constant 1000rps assert error_rate < 1% }",
          ];
          presets.imported = sources.slice();
          if (!$("preset").querySelector("[value=imported]"))
            $("preset").add(new Option("Imported", "imported"));
          $("preset").value = "imported";
        }
        modal.close();
        select(0);
        run();
      };
      target.scrollIntoView({ block: "nearest" });
    } catch (e) {
      target.textContent = e.msg || String(e);
    } finally {
      process.disabled = false;
    }
  };
}
$("import").onclick = () => inputPane(false);
$("compare").onclick = () => inputPane(true);
$("status").title = "Inspect scenario assertions";
$("status").onclick = () => {
  if (report && !$("time").disabled)
    openPanel(
      "Scenario assertions",
      report.assertions
        .map(
          ([k, v, ok]) =>
            '<div class="row"><strong style="color:' +
            (ok ? "var(--mint)" : "var(--coral)") +
            '">' +
            (ok ? "PASS" : "FAIL") +
            "</strong>" +
            esc(k) +
            '<span class="spacer"></span>Actual ' +
            v +
            "</div>",
        )
        .join("") +
        '<p>Durations in µs, costs in cents, rates in basis points and memory in bytes.</p><button id="saveReport">Download report</button>',
    );
  if ($("saveReport"))
    $("saveReport").onclick = () =>
      download("report.json", JSON.stringify(report, null, 2));
};

$("blast").onclick = async () => {
  openPanel("Blast radius", '<div id="matrix"><p>Testing each applicable fault in the local engine…</p></div>');
  const target = $("matrix");
  try {
    const m = await call("blast_radius", ...sources, 0);
    const cell = (node, fault) => {
      const j = m.cells.findIndex(c => c.node === node && c.fault === fault);
      if (j < 0) return '<td class="empty">—</td>';
      const c = m.cells[j], p = (c.p99_us / 1000).toFixed(2), e = (c.error_rate_bps / 100).toFixed(2);
      const info = `${c.severity} · p99 ${p} ms · ${e}% errors · ${c.sla_pass ? "SLA passed" : "SLA failed"}`;
      return `<td><button class="${c.risk_level}" title="${info}" data-cell="${j}">${p}<small>${e}%</small></button></td>`;
    };
    target.innerHTML = `<div class="row"><strong>${m.cells.length} single faults</strong><div class="spacer"></div><span class="green">Low</span><span class="amber">Elevated</span><span class="red">SLA fail / OOM</span></div>
      <p>Each cell shows p99 in milliseconds and error rate. Select one to replace the scenario and replay the fault.</p>
      <div class="scroll"><table><thead><tr><th>Node</th>${m.faults.map(f => `<th>${esc(f)}</th>`).join("")}</tr></thead>
      <tbody>${m.nodes.map(n => `<tr><th>${esc(n)}</th>${m.faults.map(f => cell(n,f)).join("")}</tr>`).join("")}</tbody></table></div>
      <p>Seed ${ir.scenarios[0].seed} · Faults run from 20% to 60% of the first scenario, with existing faults removed. Dashes mark unavailable tests.</p>`;
    target.querySelectorAll("[data-cell]").forEach(btn => {
      btn.onclick = async () => {
        sources[2] = m.cells[btn.dataset.cell].replay_op;
        modal.close();
        select(2);
        await run();
        const start = ir.scenarios[0].chaos_events[0]?.at || 0;
        $("time").value = Math.floor(start / 1e6);
        render();
      };
    });
  } catch (e) { target.textContent = e.msg || String(e); }
};
$("ingest").onclick = () => {
  openPanel("Ingest telemetry", `<div class="row">Local JSON exports<div class="spacer"></div><button id="sample">Load sample telemetry</button></div>
  <p>Paste or select one or both exports. The sample uses the Flash sale /order route. Data stays in this browser.</p>
  ${["OTLP traces", "Prometheus range query"].map((title,k) => `<label class="row">${title}<div class="spacer"></div><input type="file" accept=".json" id="file${k}"></label><textarea class="json" aria-label="${title}" id="json${k}" spellcheck="false" placeholder="Paste JSON here"></textarea>`).join("")}
  <p id="ingestError" role="alert"></p><button id="derive" class="primary">Replace .prof and .op &amp; run</button>`);
  const boxes = [$("json0"), $("json1")];
  boxes.forEach((box,k) => {
    $("file"+k).onchange = async e => {
      const file = e.target.files[0];
      if (file) box.value = await file.text();
    };
  });
  $("sample").onclick = () => boxes.forEach((b,k) => b.value = samples[k]);
  $("derive").onclick = async () => {
    const msg = $("ingestError");
    try {
      const result = await call("ingest_telemetry", sources[0], ...boxes.map(b => b.value));
      if(!msg.isConnected) return;
      sources[1] = result.profile;
      sources[2] = result.operation;
      modal.close();
      select(1);
      await run();
    } catch (e) { msg.textContent = e.msg || String(e); }
  };
};
