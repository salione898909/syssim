//! Bounded, local HTTP/1.1 measurements. No redirects or proxy discovery.
use hdrhistogram::Histogram;
use serde_json::json;
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use syssim_ir::*;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(clap::Args)]
pub struct Live {
    #[command(flatten)]
    pub recovery: recovery::Options,
    pub infra: String,
    #[arg(long)]
    pub profile: Option<String>,
    pub op: String,
    #[arg(long)]
    target_url: String,
    #[arg(long,default_value="GET",value_parser=["GET","POST"])]
    method: String,
    #[arg(long)]
    body_file: Option<String>,
    #[arg(long)]
    header: Vec<String>,
    #[arg(long)]
    duration: Option<String>,
    #[arg(long)]
    rps: Option<u32>,
    #[arg(long,default_value_t=8,value_parser=clap::value_parser!(u32).range(1..=32))]
    concurrency: u32,
    #[arg(long)]
    compose: Option<String>,
    #[arg(long)]
    auto_calibrate_out: Option<String>,
    #[arg(long)]
    json: Option<String>,
    #[arg(long)]
    md: Option<String>,
}
struct Stack(String);
impl Stack {
    fn command(&self) -> Command {
        let mut c = Command::new("docker");
        c.args([
            "compose",
            "-p",
            &format!("syssim{}", std::process::id()),
            "-f",
            &self.0,
        ]);
        c
    }
}
impl Drop for Stack {
    fn drop(&mut self) {
        let _ = self.command().arg("down").status();
    }
}
fn connect(addr: SocketAddr) -> io::Result<BufReader<TcpStream>> {
    let timeout = Some(Duration::from_secs(2));
    let s = TcpStream::connect_timeout(&addr, Duration::from_secs(1))?;
    s.set_read_timeout(timeout)?;
    s.set_write_timeout(timeout)?;
    s.set_nodelay(true)?;
    Ok(BufReader::new(s))
}
fn exchange(s: &mut BufReader<TcpStream>, request: &[u8]) -> io::Result<(bool, bool)> {
    s.get_mut().write_all(request)?;
    let mut size = None;
    let mut close = false;
    let mut chunked = false;
    let mut status = 0;
    let mut header = s.by_ref().take(32768);
    for j in 0..128 {
        let mut line = String::new();
        if header.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if j == 0 {
            status = line
                .split_whitespace()
                .nth(1)
                .and_then(|x| x.parse::<u16>().ok())
                .unwrap_or(0);
            close = !line.starts_with("HTTP/1.1 ")
        } else if line == "\r\n" {
            if status == 204 || status == 304 {
                chunked = false;
                size = Some(0)
            }
            if chunked {
                let mut left = 8 * 1024 * 1024;
                loop {
                    let mut line = String::new();
                    s.take(1024).read_line(&mut line)?;
                    let n = u64::from_str_radix(line.trim().split(';').next().unwrap_or(""), 16)
                        .map_err(|_| io::ErrorKind::InvalidData)?;
                    if n > left || io::copy(&mut s.take(n), &mut io::sink())? != n {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    left -= n;
                    if n == 0 {
                        let mut trailer = s.take(8192);
                        loop {
                            line.clear();
                            if trailer.read_line(&mut line)? == 0 {
                                return Err(io::ErrorKind::UnexpectedEof.into());
                            }
                            if line == "\r\n" {
                                break;
                            }
                        }
                        break;
                    }
                    let mut crlf = [0; 2];
                    s.read_exact(&mut crlf)?;
                    if crlf != *b"\r\n" {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                }
            } else if let Some(n) = size {
                if n > 8 * 1024 * 1024 || io::copy(&mut s.take(n), &mut io::sink())? != n {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            } else {
                close = true
            }
            return Ok(((200..300).contains(&status), !close));
        } else if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("transfer-encoding") {
                chunked = v.trim().eq_ignore_ascii_case("chunked")
            } else if k.eq_ignore_ascii_case("content-length") {
                size = v.trim().parse::<u64>().ok()
            } else if k.eq_ignore_ascii_case("connection") && v.trim().eq_ignore_ascii_case("close")
            {
                close = true
            }
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}
struct Client {
    addr: SocketAddr,
    request: Vec<u8>,
    stop: Arc<AtomicBool>,
}
type BenchResult = (Histogram<u64>, usize, f64, Histogram<u64>);
impl Client {
    fn once(&self, s: &mut Option<BufReader<TcpStream>>) -> bool {
        if s.is_none() {
            *s = connect(self.addr).ok()
        }
        let (ok, reuse) = s
            .as_mut()
            .and_then(|c| exchange(c, &self.request).ok())
            .unwrap_or_default();
        if !reuse {
            *s = None
        }
        ok
    }
    fn bench(&self, schedule: &[u64], workers: usize) -> Result<BenchResult> {
        let start = Instant::now() + Duration::from_millis(15);
        let mut hist = Histogram::new(3)?;
        let mut successes = Histogram::new(3)?;
        let mut errors = 0;
        thread::scope(|scope| -> Result<()> {
            let handles = (0..workers)
                .map(|j| {
                    scope.spawn(move || {
                        let mut s = None;
                        let mut h = Histogram::<u64>::new(3).expect("valid precision");
                        let mut ok = h.clone();
                        let mut bad = 0;
                        for &at in schedule.iter().skip(j).step_by(workers) {
                            let due = start + Duration::from_micros(at);
                            while due > Instant::now() && !self.stop.load(Ordering::Relaxed) {
                                thread::sleep(
                                    due.saturating_duration_since(Instant::now())
                                        .min(Duration::from_millis(50)),
                                )
                            }
                            if self.stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let t = Instant::now();
                            let passed = self.once(&mut s);
                            let us = t.elapsed().as_micros().max(1) as u64;
                            bad += usize::from(!passed);
                            let _ = h.record(us);
                            if passed {
                                let _ = ok.record(us);
                            }
                        }
                        (h, bad, ok)
                    })
                })
                .collect::<Vec<_>>();
            for h in handles {
                let (x, b, ok) = h.join().map_err(|_| "worker stopped")?;
                hist.add(x)?;
                successes.add(ok)?;
                errors += b
            }
            Ok(())
        })?;
        if self.stop.load(Ordering::Relaxed) {
            return Err("interrupted".into());
        }
        Ok((
            hist,
            errors,
            start.elapsed().as_secs_f64().max(0.000001),
            successes,
        ))
    }
}
#[cfg(windows)]
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
extern "system" fn stop(_: u32) -> i32 {
    INTERRUPTED.store(true, Ordering::Relaxed);
    1
}
pub fn run(mut ir: SysSimIr, args: Live) -> Result<()> {
    let url = args
        .target_url
        .strip_prefix("http://")
        .ok_or("use http://127.0.0.1:PORT/path")?;
    let (host, path) = url.split_once('/').unwrap_or((url, ""));
    let addr: SocketAddr = host.replace("localhost:", "127.0.0.1:").parse()?;
    if !addr.ip().is_loopback() || addr.port() == 0 || !url.bytes().all(|x| x.is_ascii_graphic()) {
        return Err("use a loopback address with an explicit port".into());
    }
    if args.auto_calibrate_out.is_some() && (args.method != "GET" || args.concurrency < 3) {
        return Err("calibration uses extra GET samples and needs concurrency >=3".into());
    }
    if ir.scenarios.len() != 1 {
        return Err("use a single live scenario".into());
    }
    let s = ir.scenarios.first_mut().ok_or("provide one workload")?;
    if s.workloads.len() != 1 {
        return Err("live requires a single workload".into());
    }
    let w = &mut s.workloads[0];
    if let Some(d) = args.duration {
        let secs = d.trim_end_matches('s').parse::<u32>()?;
        s.duration_us = u64::from(secs) * 1000000;
        w.end_us = s.duration_us
    }
    if let Some(r) = args.rps {
        w.rps = r;
        w.peak = r;
        w.pattern = Pattern::Constant
    }
    if s.duration_us > 60_000_000
        || w.start_us >= s.duration_us
        || w.rps == 0
        || w.peak.max(w.rps) > 1000
        || w.hold_us > s.duration_us - w.start_us
        || w.pattern == Pattern::Poisson
    {
        return Err("use constant/ramp/spike at 1-1000 rps for up to 60 seconds".into());
    }
    let schedule = syssim_core::schedule_times(w, s.duration_us)?;
    let duration = s.duration_us as f64 / 1e6;
    let scenario = s.clone();
    let r = syssim_core::run(&ir, &scenario, scenario.seed)?;
    let body = args
        .body_file
        .map(fs::read)
        .transpose()?
        .unwrap_or_default();
    if body.len() > 1048576 {
        return Err("body exceeds 1 MiB".into());
    }
    let mut req = format!(
        "{} /{} HTTP/1.1\r\nHost: {}\r\nConnection: keep-alive\r\nContent-Length: {}\r\n",
        args.method,
        path,
        host,
        body.len()
    );
    for h in args.header {
        let (name, _) = h.split_once(':').ok_or("invalid header")?;
        if name.is_empty()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || h.chars().any(char::is_control)
            || matches!(
                name.to_ascii_lowercase().as_str(),
                "connection" | "content-length" | "host" | "transfer-encoding" | "expect"
            )
        {
            return Err("invalid or reserved header".into());
        }
        req += &h;
        req += "\r\n"
    }
    req += "\r\n";
    let mut request = req.into_bytes();
    request.extend(body);
    let client = Client {
        addr,
        request,
        stop: Arc::new(AtomicBool::new(false)),
    };
    cancel(&client)?;
    let stack = args.compose.map(Stack);
    if let Some(c) = &stack {
        if !c
            .command()
            .args(["up", "-d", "--build"])
            .status()
            .is_ok_and(|s| s.success())
        {
            return Err("Docker Compose failed. Start Docker or omit --compose and run the local service yourself.".into());
        }
        let until = Instant::now() + Duration::from_secs(300);
        let health = Client {
            addr,
            stop: client.stop.clone(),
            request: format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n")
                .into_bytes(),
        };
        while !health.once(&mut None) {
            if Instant::now() > until || client.stop.load(Ordering::Relaxed) {
                return Err("local health check failed".into());
            }
            thread::sleep(Duration::from_millis(250))
        }
    } else {
        connect(addr).map_err(|_| "local target unreachable. Check the listening port.")?;
    }
    let (h, errors, elapsed, _) = client.bench(&schedule, args.concurrency as usize)?;
    let mut md =
        String::from("Metric | Live Real | SysSim Predicted | Delta %\n---|---:|---:|---:\n");
    let mut rows = vec![];
    for (metric, a, b) in [
        (
            "RPS",
            h.len() as f64 / elapsed.max(duration),
            r.requests as f64 / duration,
        ),
        ("p50 us", h.value_at_quantile(0.5) as f64, r.p50_us as f64),
        ("p95 us", h.value_at_quantile(0.95) as f64, r.p95_us as f64),
        ("p99 us", h.value_at_quantile(0.99) as f64, r.p99_us as f64),
        (
            "Error Rate %",
            errors as f64 * 100. / h.len().max(1) as f64,
            r.error_rate_bps as f64 / 100.,
        ),
    ] {
        let delta = (b != 0.).then(|| 100. * (a - b) / b);
        md += &format!(
            "{metric} | {a:.2} | {b:.2} | {}\n",
            delta.map_or("n/a".into(), |x| format!("{x:+.2}"))
        );
        rows.push(json!({"metric":metric,"live":a,"predicted":b,"delta_pct":delta}))
    }
    println!("{md}");
    if let Some(file) = args.json {
        fs::write(
            file,
            serde_json::to_vec_pretty(&json!({"requests":h.len(),"errors":errors,"metrics":rows}))?,
        )?
    }
    if let Some(file) = args.md {
        fs::write(file, md)?
    }
    if let Some(file) = args.auto_calibrate_out {
        if args.method != "GET" || args.concurrency < 3 {
            return Err("calibration uses extra GET samples and needs concurrency >=3".into());
        }
        let node = ir
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, NodeKindIr::Service { .. }))
            .min_by_key(|n| {
                n.engine
                    .spec
                    .as_ref()
                    .is_some_and(|e| e.category != "service")
            })
            .ok_or("calibration needs a service")?;
        let mut samples = vec![];
        for n in [1, 2, args.concurrency] {
            let (measure, bad, seconds, _) = client.bench(&[0; 24], n as usize)?;
            if bad >= 24 {
                return Err("no successful calibration samples".into());
            }
            samples.push(syssim_cal::Sample {
                concurrency: n as f64,
                rps: (24 - bad) as f64 / seconds,
                p50_us: measure.value_at_quantile(0.5) as f64,
                p99_us: measure.value_at_quantile(0.99) as f64,
                ram_mb: 0.,
                err_rate: bad as f64 / 24.,
            })
        }
        let fit = syssim_cal::fit(&samples)?;
        let mut profile = fit.profile(&node.name);
        profile.truncate(profile.rfind('}').ok_or("invalid fitted profile")?);
        for e in &ir.endpoints {
            profile+=&format!("  endpoint {} {{ cpu_cost: {}us ram_alloc: {}B ram_leak_on_err: {}B payload_in: {}B payload_out: {}B redis_ops: {} db_reads: {} db_writes: {} }}\n",e.path,e.cpu_cost_us,e.ram_alloc_bytes,e.ram_leak_on_err_bytes,e.payload_in_bytes,e.payload_out_bytes,e.redis_ops,e.db_reads,e.db_writes);
        }
        profile += "}\n";
        fs::write(file, profile)?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunked_reuse() {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut peer, _) = socket.accept().unwrap();
            for _ in 0..2 {
                let mut request = [0; 1];
                peer.read_exact(&mut request).unwrap();
                peer.write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\n",
                )
                .unwrap();
            }
        });
        let mut c = connect(addr).unwrap();
        for _ in 0..2 {
            assert_eq!(exchange(&mut c, b"x").unwrap(), (true, true))
        }
        server.join().unwrap();
    }
}

pub mod blind;
pub mod external;
pub mod recovery;
fn cancel(client: &Client) -> Result<()> {
    #[cfg(unix)]
    signal_hook::flag::register(signal_hook::consts::SIGINT, client.stop.clone())?;
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
        }
        unsafe {
            SetConsoleCtrlHandler(stop, 1);
        }
        let flag = client.stop.clone();
        thread::spawn(move || {
            while !INTERRUPTED.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(50))
            }
            flag.store(true, Ordering::Relaxed);
        });
    }
    Ok(())
}
