//! Independent loopback fixture. No simulator, profile or predicted values are read.
use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex,
    },
    thread,
    time::Duration,
};
struct Pool {
    available: Mutex<usize>,
    ready: Condvar,
}
struct Slot<'a>(&'a Pool);
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.0.available.lock().unwrap() += 1;
        self.0.ready.notify_one()
    }
}
impl Pool {
    fn new(slots: usize) -> Self {
        Self {
            available: Mutex::new(slots),
            ready: Condvar::new(),
        }
    }
    fn take(&self, ms: u64) -> Option<Slot<'_>> {
        self.take_for(Duration::from_millis(ms))
    }
    fn take_for(&self, timeout: Duration) -> Option<Slot<'_>> {
        let (mut n, _) = self
            .ready
            .wait_timeout_while(self.available.lock().unwrap(), timeout, |n| *n == 0)
            .unwrap();
        if *n == 0 {
            return None;
        }
        *n -= 1;
        Some(Slot(self))
    }
}
#[derive(clap::Parser)]
struct Args {
    #[arg(long)]
    hard: bool,
    #[arg(long,value_parser=clap::value_parser!(u32).range(1..=4096))]
    pool_max: Option<u32>,
    #[arg(long,value_parser=clap::value_parser!(u64).range(0..=60000))]
    acquire_timeout_ms: Option<u64>,
    #[arg(long,default_value_t=3000,value_parser=clap::value_parser!(u64).range(1..=60000000))]
    db_work_us: u64,
    #[arg(long,value_parser=clap::value_parser!(u64).range(1..=60000))]
    req_timeout_ms: Option<u64>,
    #[arg(long,default_value_t=150,value_parser=clap::value_parser!(u64).range(0..=60000000))]
    ledger_sleep_us: u64,
    #[arg(long,default_value_t=0,value_parser=clap::value_parser!(u64).range(0..=60000))]
    cache_fail_ms: u64,
}
struct Server {
    config: String,
    acquire: u64,
    work: u64,
    ledger_delay: u64,
    cache_fail: u64,
    witness_at: u64,
    request: Option<Duration>,
    storm: bool,
    workers: Pool,
    queue: Pool,
    db: Pool,
    cache: Mutex<VecDeque<u64>>,
    outage: AtomicBool,
    sequence: AtomicU64,
    ledger: Mutex<u64>,
}
impl Server {
    fn order(&self) -> Option<()> {
        let start = std::time::Instant::now();
        let _admission = self.queue.take(0)?;
        let worker = self.workers.take(if self.storm { 80 } else { 25 })?;
        let i = self.sequence.fetch_add(1, Ordering::Relaxed);
        // Optional independent CI witness. Read only the commitment, never the predictions.
        if i == self.witness_at {
            if let Ok(path) = std::env::var("SYSSIM_WITNESS") {
                println!(
                    "before holdout request {}: {}",
                    i + 1,
                    std::fs::read_to_string(path)
                        .unwrap_or_else(|_| "missing".into())
                        .trim()
                );
            }
        }
        let mut value = i.wrapping_add(1);
        for _ in 0..4096 {
            value = value.wrapping_mul(6364136223846793005).wrapping_add(1);
            value ^= value >> 23
        }
        thread::sleep(Duration::from_micros(11000 + value % 2001));
        drop(worker);
        if self.storm {
            return Some(());
        }
        // Nineteen popular keys and a stream of distinct cold keys.
        let offline = self.outage.load(Ordering::Acquire);
        if !offline {
            let key = if i % 20 == 0 { 1000 + i } else { i % 20 };
            let mut cache = self.cache.lock().unwrap();
            if let Some(j) = cache.iter().position(|x| *x == key) {
                cache.remove(j);
                cache.push_front(key);
                return Some(());
            }
            if cache.len() >= 64 {
                cache.pop_back();
            }
            cache.push_front(key);
        }
        let remaining = || {
            self.request
                .map_or(Duration::MAX, |limit| limit.saturating_sub(start.elapsed()))
        };
        if offline && self.cache_fail > 0 {
            thread::sleep(Duration::from_millis(self.cache_fail).min(remaining()));
            if remaining().is_zero() {
                return None;
            }
        }
        let wait = Duration::from_millis(self.acquire).min(remaining());
        let _conn = self.db.take_for(wait)?;
        if remaining().is_zero() {
            return None;
        }
        thread::sleep(Duration::from_micros(self.work).min(remaining()));
        if remaining().is_zero() {
            return None;
        }
        let mut row = self.ledger.lock().unwrap();
        *row = row.wrapping_add(value);
        if self.ledger_delay > 0 {
            thread::sleep(Duration::from_micros(self.ledger_delay).min(remaining()));
        }
        (!remaining().is_zero()).then_some(())
    }
    fn serve(&self, s: TcpStream) -> io::Result<()> {
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut stream = BufReader::new(s);
        loop {
            let mut first = String::new();
            if stream.read_line(&mut first)? == 0 {
                return Ok(());
            }
            let mut header = String::new();
            loop {
                header.clear();
                if stream.read_line(&mut header)? == 0 {
                    return Ok(());
                }
                if header == "\r\n" {
                    break;
                }
            }
            let code = match first.trim_end() {
                "GET /api/order HTTP/1.1" => {
                    if self.order().is_some() {
                        200
                    } else {
                        503
                    }
                }
                "POST /admin/kill-cache HTTP/1.1" => {
                    self.outage.store(true, Ordering::Release);
                    200
                }
                "POST /admin/restore-cache HTTP/1.1" => {
                    self.outage.store(false, Ordering::Release);
                    200
                }
                "GET /health HTTP/1.1" | "GET /config HTTP/1.1" => 200,
                _ => 404,
            };
            let body = if first.trim_end() == "GET /config HTTP/1.1" {
                self.config.as_str()
            } else if self.outage.load(Ordering::Acquire) {
                "off"
            } else {
                "on"
            };
            write!(
                stream.get_mut(),
                "HTTP/1.1 {code} {}\r\nContent-Length: {}\r\n\r\n{body}",
                if code == 200 { "OK" } else { "Error" },
                body.len()
            )?
        }
    }
}
fn main() -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    use clap::Parser;
    let args = Args::parse();
    let hard = args.hard || std::env::var_os("SYSSIM_HARD").is_some();
    let storm = std::env::var_os("SYSSIM_STORM").is_some();
    let pool = args.pool_max.unwrap_or(if hard { 1 } else { 4 });
    let acquire = args
        .acquire_timeout_ms
        .unwrap_or(if hard { 34 } else { 12 });
    let config=serde_json::json!({"ledger_sleep_us":args.ledger_sleep_us,"cache_fail_ms":args.cache_fail_ms,"pool_max":pool,"hard":hard,"acquire_timeout_ms":acquire,"db_work_us":args.db_work_us,"request_timeout_ms":args.req_timeout_ms.unwrap_or(50),"enforce_request_deadline":args.req_timeout_ms.is_some(),"storm":storm}).to_string();
    eprintln!("{config}");
    let server = Arc::new(Server {
        config,
        acquire,
        work: args.db_work_us,
        ledger_delay: args.ledger_sleep_us,
        cache_fail: args.cache_fail_ms,
        witness_at: std::env::var("SYSSIM_WITNESS_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1080),
        request: args.req_timeout_ms.map(Duration::from_millis),
        storm,
        workers: Pool::new(8),
        queue: Pool::new(if storm {
            24
        } else if hard {
            40
        } else {
            16
        }),
        db: Pool::new(pool as usize),
        cache: Mutex::new((1..20).collect()),
        outage: AtomicBool::new(false),
        sequence: AtomicU64::new(0),
        ledger: Mutex::new(0),
    });
    println!("http://{}", listener.local_addr()?);
    io::stdout().flush()?;
    for stream in listener.incoming() {
        let s = server.clone();
        let sock = stream?;
        thread::spawn(move || {
            let _ = s.serve(sock);
        });
    }
    Ok(())
}
