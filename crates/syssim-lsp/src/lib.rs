//! Synchronous LSP (full document synchronization, UTF-16 positions).
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
};
use syssim_ir::{NodeKindIr::*, SysSimIr, INPUT_LIMIT};
use syssim_lang::{resolve, words, Document, FileResolver};
type V = Value;
type R<T> = Result<T, String>;
fn decode(uri: &str) -> Option<PathBuf> {
    let raw = uri.strip_prefix("file://")?;
    if !raw.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::new();
    let mut chars = raw.bytes();
    while let Some(c) = chars.next() {
        bytes.push(if c == b'%' {
            let a = (chars.next()? as char).to_digit(16)?;
            let b = (chars.next()? as char).to_digit(16)?;
            (a * 16 + b) as u8
        } else {
            c
        })
    }
    let path = String::from_utf8(bytes).ok()?;
    #[cfg(windows)]
    let path = path.strip_prefix('/').unwrap_or(&path);
    let p = PathBuf::from(path);
    (p.is_absolute() && !p.components().any(|x| x == std::path::Component::ParentDir)).then_some(p)
}
fn uri(path: &Path) -> String {
    let mut out = String::from(if cfg!(windows) { "file:///" } else { "file://" });
    for b in path.to_string_lossy().replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char)
        } else {
            out += &format!("%{b:02X}")
        }
    }
    out
}
fn pos(row: usize, col: usize) -> V {
    json!({"line":row,"character":col})
}
fn range(row: usize, col: usize, len: usize) -> V {
    json!({"start":pos(row,col),"end":pos(row,col+len)})
}
fn offset(text: &str, p: &V) -> Option<usize> {
    let row = p["line"].as_u64()? as usize;
    let col = p["character"].as_u64()? as usize;
    let start = text
        .split_inclusive('\n')
        .take(row)
        .map(str::len)
        .sum::<usize>();
    let mut units = 0;
    for (i, c) in text.get(start..)?.char_indices() {
        if units >= col || c == '\n' {
            return Some(start + i);
        }
        units += c.len_utf16()
    }
    Some(text.len())
}
fn column(text: &str, row: usize, col: usize) -> usize {
    text.lines().nth(row).map_or(col, |line| {
        line.chars().take(col).map(char::len_utf16).sum()
    })
}
#[derive(Default)]
struct Server {
    buffers: BTreeMap<PathBuf, String>,
    published: BTreeMap<PathBuf, PathBuf>,
}
struct Overlay<'a> {
    server: &'a Server,
    dir: &'a Path,
}
impl FileResolver for Overlay<'_> {
    fn read(&self, p: &Path) -> R<String> {
        if let Some(t) = self.server.buffers.get(&self.dir.join(p)) {
            return Ok(t.clone());
        }
        syssim_lang::Disk(self.dir.into()).read(p)
    }
}
struct Project {
    dir: PathBuf,
    docs: [Option<Document>; 3],
    ir: R<SysSimIr>,
}
impl Server {
    fn project(&self, path: &Path) -> R<Project> {
        let dir = path.parent().ok_or("missing parent")?;
        let mut dir = dir.to_owned();
        for (root, text) in &self.buffers {
            if root.extension().is_some_and(|x| x == "infra")
                && text.contains("import")
                && text.contains("cluster ")
                && root.parent().is_some_and(|d| path.starts_with(d))
            {
                dir = root.parent().unwrap_or(&dir).to_owned();
                break;
            }
        }
        let overlay = Overlay {
            server: self,
            dir: &dir,
        };
        let select = |ext: &str, default: &str| -> R<Option<Document>> {
            let current = path.extension().is_some_and(|x| x == ext);
            let typical = dir.join(default);
            let open = self.buffers.keys().find(|p| {
                p.parent() == Some(&dir) && p.extension().is_some_and(|x| x == ext) && *p != path
            });
            let has_root = |p: &Path| {
                self.buffers.get(p).is_some_and(|t| match ext {
                    "infra" => t.contains("cluster ") || t.contains("cluster\t"),
                    "prof" => t.contains("profile "),
                    _ => t.contains("scenario "),
                })
            };
            let root = if current
                && (has_root(path)
                    || path == typical
                    || self
                        .buffers
                        .get(path)
                        .is_some_and(|t| t.trim_start().starts_with("import ")))
            {
                path
            } else if self.buffers.contains_key(&typical) || typical.is_file() {
                &typical
            } else if let Some(p) = open.filter(|p| has_root(p)) {
                p
            } else if current {
                path
            } else {
                return Ok(None);
            };
            let file = root
                .strip_prefix(&dir)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            resolve(&overlay, &file).map(Some)
        };
        let docs = [
            select("infra", "cluster.infra")?,
            select("prof", "api.prof")?,
            select("op", "load.op")?,
        ];
        let ir = if let Some(i) = &docs[0] {
            syssim_lang::compile_documents(i, docs[1].as_ref(), docs[2].as_ref())
        } else {
            Err("Open cluster.infra to validate companion files".into())
        };
        Ok(Project { dir, docs, ir })
    }
    fn notify(&mut self, path: &Path, raw: &str, out: &mut impl Write) -> io::Result<()> {
        let mut owner = path.to_owned();
        let mut items = vec![];
        let result = self.project(path).and_then(|p| {
            p.ir.map(|ir| syssim_cost::estimate(&ir, 1, 0, &[]))
                .inspect_err(|e| {
                    if let Some((name, _)) = e.split_once(':') {
                        let dest = p.dir.join(name);
                        if dest.starts_with(&p.dir) && dest.extension().is_some() {
                            owner = dest
                        }
                    }
                })
        });
        if let Err(e) = result {
            let line = e.lines().next().unwrap_or("");
            let (prefix, msg) = line.split_once(" E").unwrap_or(("", line));
            let mut loc = prefix.rsplit(':');
            let mut num = || {
                loc.next()
                    .and_then(|x| x.parse::<usize>().ok())
                    .unwrap_or(1)
                    .saturating_sub(1)
            };
            let c = num();
            let l = num();
            let code = if prefix.is_empty() {
                msg.split_whitespace().next().unwrap_or("E000").to_owned()
            } else {
                format!("E{}", msg.split_whitespace().next().unwrap_or("000"))
            };
            if code.starts_with('E') {
                let col = self
                    .buffers
                    .get(&owner)
                    .map_or(c, |text| column(text, l, c));
                items.push(json!({"severity":1,"source":"syssim","code":code,"range":range(l,col,1),"message":line}))
            }
        }
        let prev = self.published.insert(path.into(), owner.clone());
        if let Some(old) = prev.filter(|p| p != &owner && p != path) {
            publish(out, &uri(&old), vec![])?
        }
        if owner != path {
            publish(out, &uri(&owner), items)?;
            items = vec![]
        }
        publish(out, raw, items)
    }
    fn query(&self, path: &Path, method: &str, p: &V) -> V {
        let Some(text) = self.buffers.get(path) else {
            return V::Null;
        };
        if method == "textDocument/formatting" {
            let Ok(new) = syssim_lang::format_source(text) else {
                return json!([]);
            };
            let end = pos(
                text.matches('\n').count(),
                text.rsplit('\n')
                    .next()
                    .unwrap_or("")
                    .encode_utf16()
                    .count(),
            );
            return json!([{"range":{"start":pos(0,0),"end":end},"newText":new}]);
        }
        let at = offset(text, &p["position"]).unwrap_or(0);
        let project = self.project(path).ok();
        let ir = project.as_ref().and_then(|p| p.ir.as_ref().ok());
        if method == "textDocument/completion" {
            let mut labels = BTreeSet::new();
            let before = &text[..at];
            let context = before.rsplit(['{', '}']).nth(1).unwrap_or("");
            let keywords=match path.extension().and_then(|x|x.to_str()){
 Some("op")=>"scenario seed duration workload constant ramp spike chaos at kill delay kill_host kill_region for assert error_rate p99",
 Some("prof")=>"profile endpoint usl cpu_cost ram_alloc db_reads alpha beta",
 _ if context.contains("redis")=>"outage_mode fail_open fail_closed offline_latency client_timeout hit_rate base_latency maxmemory max_clients eviction_lru",
 _ if context.contains("postgres")=>"pool_max pool_discipline pool_acquire_timeout max_iops primary_count replica_count lock_contention",
 _ if context.contains("gateway")=>"circuit_breaker max_rps timeout cb_open_duration cb_err_threshold",
 _ if context.contains("service")=>"replicas min_replicas autoscale workers_per_replica max_in_flight base_mem timeout max_retries retry_budget",
 _ if context.contains("route")=>"failover async on_miss",
 _=>"cluster host node link route service gateway replicas min_replicas autoscale circuit_breaker failover kill_region"
 };
            labels.extend(keywords.split_whitespace());
            labels.insert("import");
            labels.extend("engine frontend runtime framework database cache broker mesh cdn object_store external_api canary shadow ai_inference".split_whitespace());
            labels.extend(syssim_catalog::all().iter().map(|x| x.id.as_str()));
            if let Some(i) = ir {
                labels.extend(i.nodes.iter().map(|n| n.name.as_str()));
                labels.extend(i.hosts.iter().map(|h| h.name.as_str()));
                labels.extend(i.links.iter().map(|l| l.name.as_str()));
                labels.extend(i.endpoints.iter().map(|e| e.path.as_str()));
            }
            if let Ok(w) = words(text) {
                for x in w.windows(2) {
                    if matches!(x[0].1, "node" | "host" | "link") {
                        labels.insert(x[1].1);
                    }
                }
            }
            return V::Array(
                labels
                    .into_iter()
                    .map(|label| json!({"label":label}))
                    .collect(),
            );
        }
        let Some(project) = project.as_ref() else {
            return V::Null;
        };
        let tokens = words(text).unwrap_or_default();
        let Some(k) = tokens
            .iter()
            .position(|(pos, w)| *pos <= at && at <= pos + w.len())
        else {
            return V::Null;
        };
        let mut key = tokens[k].1;
        if matches!(key, "host" | "node" | "link" | "route" | "endpoint") {
            key = tokens.get(k + 1).map_or(key, |x| x.1)
        }
        let key = key.split('.').next().unwrap_or(key);
        if method == "textDocument/definition" {
            for d in project.docs.iter().flatten() {
                for pair in words(&d.text).unwrap_or_default().windows(2) {
                    if pair[1].1 == key
                        && matches!(pair[0].1, "host" | "node" | "link" | "route" | "endpoint")
                    {
                        if let Some((f, row, col)) = d.origin(pair[1].0) {
                            let full = project.dir.join(f);
                            let col = self.buffers.get(&full).map_or(col, |s| column(s, row, col));
                            return json!({"uri":uri(&full),"range":range(row,col,key.encode_utf16().count())});
                        }
                    }
                }
            }
            return V::Null;
        }
        if matches!(key, "offline_latency" | "client_timeout") {
            return json!({"contents":{"kind":"plaintext","value":"Redis offline failure delay before fallback, e.g. 10ms. Defaults to zero."}});
        }
        if key == "pool_discipline" {
            return json!({"contents":{"kind":"plaintext","value":"Go database/sql uses random. Model HikariCP / sqlx / PgBouncer with fifo (default), CoDel / load-shedding pools with lifo. Check actual runtime behavior."}});
        }
        if key == "max_in_flight" {
            return json!({"contents":{"kind":"plaintext","value":"Per-replica cap across workers and downstream calls. Zero disables admission shedding."}});
        }
        if key == "pool_acquire_timeout" {
            return json!({"contents":{"kind":"plaintext","value":"Postgres connection wait limit, e.g. 34ms. Zero uses the request deadline."}});
        }
        if key == "retry_budget" {
            return json!({"contents":{"kind":"plaintext","value":"retry_budget: 10% permits one retry per ten primary requests in a rolling second. 100% disables the cap."}});
        }
        let Some(i) = ir else { return V::Null };
        if let Some(e) = syssim_catalog::get(key) {
            return json!({"contents":{"kind":"plaintext","value":format!("{} | {} | {} us | {} | {}",e.id,e.family,e.base_latency_us,e.concurrency_model,e.default_image)}});
        }
        let cost = syssim_cost::estimate(i, 1, 0, &[]);
        let info = if let Some(n) = i.nodes.iter().find(|n| n.name == key) {
            let detail = match n.kind {
                Cdn { .. } => "cdn".into(),
                ExternalApi { .. } => "external_api".into(),
                ObjectStore { .. } => "object_store".into(),
                Service {
                    replicas,
                    min_replicas,
                    ..
                } => format!(
                    "service · replicas {replicas}, min_replicas {}",
                    min_replicas.unwrap_or(1)
                ),
                Gateway { .. } => "gateway".into(),
                Redis { .. } => "redis".into(),
                PostgresCluster {
                    primary_count,
                    replica_count,
                    ..
                } => format!("postgres · {} instances", primary_count + replica_count),
                Queue { .. } => "queue".into(),
            };
            format!(
                "{detail} on {} · estimated ${:.2}/month · USL alpha {}, beta {}",
                i.hosts[n.host_id as usize].name,
                cost.nodes[n.id as usize],
                n.usl_alpha,
                n.usl_beta
            )
        } else if let Some(h) = i.hosts.iter().find(|h| h.name == key) {
            format!(
                "host · {} {} · {} cores · estimated ${:.2}/month",
                h.cloud, h.region, h.cpu_cores, cost.hosts[h.id as usize]
            )
        } else if let Some(l) = i.links.iter().find(|l| l.name == key) {
            format!(
                "link · {} to {} · {} us · cluster ${:.2}/month",
                i.nodes[l.from as usize].name,
                i.nodes[l.to as usize].name,
                l.base_latency_us,
                cost.monthly_usd
            )
        } else if let Some(e) = i.endpoints.iter().find(|e| e.path == key) {
            format!(
                "endpoint · {} steps · CPU {} us · cluster ${:.2}/month",
                e.steps.len(),
                e.cpu_cost_us,
                cost.monthly_usd
            )
        } else {
            return V::Null;
        };
        json!({"contents":{"kind":"plaintext","value":format!("{key} · {info}")}})
    }
}
fn publish(out: &mut impl Write, uri: &str, diagnostics: Vec<V>) -> io::Result<()> {
    send(
        out,
        json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":diagnostics}}),
    )
}
fn send(out: &mut impl Write, v: V) -> io::Result<()> {
    let s = v.to_string();
    write!(out, "Content-Length: {}\r\n\r\n{}", s.len(), s)?;
    out.flush()
}
pub fn serve(mut input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    use std::io::Read;
    let mut server = Server::default();
    let mut shutdown = false;
    loop {
        let mut len = None;
        let mut headers = 0;
        loop {
            let mut line = String::new();
            let n = input.by_ref().take(8193).read_line(&mut line)?;
            if n == 0 {
                return Ok(());
            }
            headers += n;
            if headers > 8192 {
                return Err(io::Error::other("LSP headers too large"));
            }
            if line.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                if k.eq_ignore_ascii_case("Content-Length") {
                    len = v.trim().parse::<usize>().ok()
                }
            }
        }
        let size = len
            .filter(|&x| x <= INPUT_LIMIT * 2)
            .ok_or_else(|| io::Error::other("invalid LSP length"))?;
        let mut buf = vec![0; size];
        input.read_exact(&mut buf)?;
        let Ok(msg) = serde_json::from_slice::<V>(&buf) else {
            send(
                &mut out,
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            )?;
            continue;
        };
        let method = msg["method"].as_str().unwrap_or("");
        let p = &msg["params"];
        let td = &p["textDocument"];
        let raw = td["uri"].as_str().unwrap_or("");
        let path = decode(raw);
        let id = &msg["id"];
        if method == "exit" {
            return Ok(());
        }
        if shutdown {
            if msg.get("id").is_some() {
                send(
                    &mut out,
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32600,"message":"Server shut down"}}),
                )?
            }
            continue;
        }
        let result = match method {
            "initialize" => {
                json!({"capabilities":{"textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":true}},"hoverProvider":true,"definitionProvider":true,"completionProvider":{"triggerCharacters":[" ",":"]},"documentFormattingProvider":true}})
            }
            "shutdown" => {
                shutdown = true;
                V::Null
            }
            "textDocument/didClose" => {
                if let Some(path) = path {
                    server.buffers.remove(&path);
                    server.published.remove(&path);
                    publish(&mut out, raw, vec![])?
                }
                continue;
            }
            "textDocument/didOpen" | "textDocument/didChange" | "textDocument/didSave" => {
                if let Some(path) = path {
                    let text = td["text"]
                        .as_str()
                        .or(p["text"].as_str())
                        .or_else(|| p["contentChanges"].as_array()?.last()?["text"].as_str());
                    if let Some(text) = text {
                        server.buffers.insert(path.clone(), text.into());
                    }
                    server.notify(&path, raw, &mut out)?;
                }
                continue;
            }
            "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/completion"
            | "textDocument/formatting" => {
                path.map_or(V::Null, |path| server.query(&path, method, p))
            }
            _ => {
                if msg.get("id").is_some() {
                    send(
                        &mut out,
                        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}}),
                    )?
                }
                continue;
            }
        };
        if msg.get("id").is_some() {
            send(&mut out, json!({"jsonrpc":"2.0","id":id,"result":result}))?
        }
    }
}
