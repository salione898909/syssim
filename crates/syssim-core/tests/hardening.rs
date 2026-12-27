use syssim_core::*;
use syssim_lang::compile;
fn sim(infra: &str, profile: &str, op: &str) -> Report {
    let i = compile(
        ("test.infra", infra),
        Some(("test.prof", profile)),
        Some(("test.op", op)),
    )
    .unwrap();
    run(&i, &i.scenarios[0], 42).unwrap()
}
const GRAPH: &str = r#"cluster dag {
host h {ram:4GB}
node app service on h {image:"example.org/api:v1" workers_per_replica:1000}
node cache redis on h {hit_rate:100%}
node db postgres on h {pool_max:1 max_iops:1000 replica_count:2}
node q queue on h {ack_latency:1s max_depth:1}
link a app -> cache {}
link b app -> db {latency:10ms}
link c app -> q {latency:100ms}
route /x {app -> cache; async app -> q; on_miss app -> db}
}"#;
const READ: &str = "profile p {endpoint /x {cpu_cost:0us}}";
const ONE: &str = "scenario s {duration:1s workload /x constant 100rps}";
#[test]
fn dag_hit_miss_write_and_async() {
    let a = sim(GRAPH, READ, ONE);
    assert_eq!(
        (a.db_reads, a.hits, a.async_accepted, a.async_dropped),
        (0, 100, 1, 99)
    );
    assert!(a.p99_us < 1000);
    let b = sim(
        GRAPH,
        READ,
        &ONE.replace("100rps", "100rps chaos at 0s kill cache"),
    );
    assert_eq!(b.db_reads, 100);
    assert!(b.p99_us > 10000);
    let c = sim(GRAPH, "profile p { endpoint /x {db_writes:1}}", ONE);
    assert_eq!((c.db_reads, c.db_writes), (0, 100));
    let d = sim(
        &GRAPH.replace("latency:100ms", "bandwidth:1Kbps buffer_pkts:1"),
        READ,
        ONE,
    );
    assert_eq!(d.errors, 0);
    assert!(d.drops > 0 && d.p99_us == a.p99_us);
}
const SIMPLE:&str="cluster x {host h {page_cache:0%} node app service on h {replicas:4 workers_per_replica:1 base_mem:32MB} route /x: app }";
#[test]
fn overlapping_windows_comments_ram() {
    let r = sim(
        SIMPLE,
        "profile p {/* costs */ endpoint /x {cpu_cost:1us ram_alloc:0B}}",
        r#"scenario demo{
duration:6s // full duration
workload /x [window 1s..5s] constant 20rps
workload /x window 1s..5s spike 10rps 40rps hold 2s
assert h.max_ram != 0B
assert h.max_ram == 128MB
assert p99 != 0us
}"#,
    );
    assert_eq!(
        r.timeseries.iter().map(|b| b.rps).collect::<Vec<_>>(),
        vec![0, 30, 60, 60, 30, 0]
    );
    assert!(r.pass)
}
#[test]
fn partial_service_kill_and_restoration() {
    let r = sim(
        SIMPLE,
        "profile p {endpoint /x {cpu_cost:35ms ram_alloc:0B}}",
        "scenario x {duration:3s workload /x constant 100rps chaos at 1s kill app count 2 for 1s}",
    );
    assert!(r.timeseries[1].error_rate_bps > 0 && r.timeseries[1].error_rate_bps < 10000);
    assert_eq!(r.timeseries[2].error_rate_bps, 0);
}
const PG:&str="cluster c {host h {} node db postgres on h {pool_max:10 max_iops:1000 replica_count:2} route /x: db}";
#[test]
fn parallel_replicas_and_partial_db_kill() {
    let two = "scenario test {duration:1ms workload /x constant 1rps workload /x constant 1rps}";
    let a = sim(PG, READ, two);
    let b = sim(
        PG,
        READ,
        &two.replace("1ms", "1ms chaos at 0us kill db count 1"),
    );
    // The original assertion describes the one-lane-per-replica archive.
    let old = |op: &str| {
        let i = compile(("i", PG), Some(("p", READ)), Some(("s", op))).unwrap();
        run_with_db_execution(
            &i,
            &i.scenarios[0],
            42,
            DEFAULT_MAX_INFLIGHT,
            DbExecution::ArchivedSerial,
            |_| {},
        )
        .unwrap()
        .p99_us
    };
    assert_eq!(
        (
            old(two),
            old(&two.replace("1ms", "1ms chaos at 0us kill db count 1"))
        ),
        (1000, 2000)
    );
    // A surviving replica can execute both reads on a multicore host.
    assert_eq!((a.p99_us, b.p99_us), (1000, 1000));
    let dead = sim(PG, READ, &two.replace("1ms", "1ms chaos at 0us kill db"));
    assert_eq!(dead.errors, 2);
    let one = sim(&PG.replace("host h {}", "host h {cpu_cores:1}"), READ, two);
    assert_eq!(one.p99_us, 2000);
    assert_eq!(b.errors, 0);
}
#[test]
fn strict_fifo_release_order() {
    // Issued together, durations 1, 4 and 1ms. FIFO gives completions 1,5,6 vs 1,2,6 for LIFO.
    let i = PG
        .replace("pool_max:10", "pool_max:1")
        .replace("route /x: db", "route /x: db route /slow: db");
    let r=sim(&i,"profile p {endpoint /slow {db_reads:4}}","scenario s {duration:1ms workload /x constant 1rps workload /slow constant 1rps workload /x constant 1rps}");
    assert_eq!((r.pool_waits, r.pool_wakes, r.errors), (2, 2, 0));
    assert!((5000..5010).contains(&r.p50_us));
}
#[test]
fn postgres_and_redis_victims() {
    let p = sim(&PG.replace("host h {}", "host h {ram:24MB}"), READ, ONE);
    assert_eq!(p.victims[0], 1);
    assert_eq!(p.errors, p.requests);
    let i="cluster x {host h {ram:8MB} node cache redis on h {maxmemory:8MB hit_rate:0%} route /x: cache}";
    let r = sim(i, "profile p {endpoint /x {payload_out:4MB}}", ONE);
    assert_eq!(r.victims[0], 1);
    assert_eq!(r.hosts[0].anon_pages_bytes, 0);
}
#[test]
fn amplified_page_faults() {
    let i="cluster c {host h {ram:100MB swap:100MB page_cache:0% swappiness:100 disk_iops:1000} node app service on h {base_mem:96MB} route /x: app}";
    let r = sim(
        i,
        READ,
        "scenario s {duration:1s workload /x constant 1rps}",
    );
    assert!(r.p99_us > 50000);
    assert_eq!(r.oom_kills, 0);
}
#[test]
fn arena_grows_and_limits() {
    let i = compile(
        ("i", &PG.replace("max_iops:1000", "max_iops:1")),
        None,
        Some((
            "s",
            "scenario a {duration:2ms workload /x constant 1000000rps}",
        )),
    )
    .unwrap();
    assert!(run_with_limit(&i, &i.scenarios[0], 1, 1024).is_err());
    let r = run_with_limit(&i, &i.scenarios[0], 1, 2048).unwrap();
    assert_eq!(r.requests, 2000);
    assert_eq!(r.errors, 0);
}
#[test]
fn concurrent_capacity_above_v01_limit() {
    let src="cluster c {host h {} node g gateway on h {} node q queue on h {ack_latency:0us} link l g -> q {latency:200ms bandwidth:100Gbps} route /x: g -> q}";
    let o = "scenario test {duration:140ms workload /x constant 1000000rps}";
    let r = sim(src, READ, o);
    assert_eq!((r.requests, r.errors), (140000, 0));
}
#[test]
fn expired_pool_ids_cannot_cancel_reused_requests() {
    let src="cluster c {host h {} node a service on h {timeout:3ms} node db postgres on h {pool_max:1 max_iops:1000} link l a -> db {latency:0us} route /x: a -> db}";
    let r = sim(
        src,
        READ,
        "scenario s {duration:100ms workload /x constant 250rps workload /x constant 250rps}",
    );
    assert_eq!(
        (r.requests, r.pool_wakes, r.errors, r.pool_timeouts),
        (50, 25, 0, 0)
    );
}
