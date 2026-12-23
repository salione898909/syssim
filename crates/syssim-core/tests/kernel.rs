use syssim_core::*;
use syssim_ir::{NodeKindIr::*, *};
fn fixture() -> (SysSimIr, ScenarioIr) {
    let mut ir = SysSimIr::default();
    ir.hosts.push(HostIr {
        ram_bytes: 1 << 30,
        cpu_cores: 4,
        disk_iops: 1000,
        oom_killer: true,
        ..Default::default()
    });
    for kind in [
        Gateway {
            max_rps: 100000,
            timeout_us: 10000,
            circuit_breaker: false,
            cb_err_threshold_bps: 4000,
            cb_open_duration_us: 100000,
        },
        Service {
            min_replicas: None,
            autoscale: None,
            replicas: 1,
            workers_per_replica: 100,
            timeout_us: 5000,
            max_retries: 3,
            retry_budget_bps: 10000,
            exponential_backoff: true,
            base_mem_bytes: 100,
            oom_score_adj: 0,
            max_in_flight: 0,
        },
        Redis {
            maxmemory_bytes: 1 << 30,
            base_latency_us: 10,
            hit_rate_bps: 10000,
            max_clients: 100,
            eviction_lru: true,
            offline_latency_us: 0,
        },
        PostgresCluster {
            primary_count: 1,
            replica_count: 1,
            pool_max: 3,
            pool_acquire_timeout_us: 0,
            pool_reconnect_us: 0,
            pool_discipline: Default::default(),
            max_iops: 10000,
            wal_bytes_per_sec: 100000,
            lock_contention_bps: 0,
            read_from_replicas: true,
        },
    ] {
        let id = ir.nodes.len() as u32;
        ir.nodes.push(NodeIr {
            id,
            kind,
            ..Default::default()
        });
        if id > 0 {
            ir.links.push(LinkIr {
                id: id - 1,
                from: (id - 1).min(1),
                to: id,
                bandwidth_bytes_per_sec: 100000000,
                buffer_pkts: 64,
                ..Default::default()
            })
        }
    }
    ir.endpoints.push(EndpointIr {
        steps: (0u32..=3)
            .map(|node| StepIr {
                node,
                link: node.checked_sub(1),
                call: if node == 3 { Call::OnMiss } else { Call::Sync },
            })
            .collect(),
        cpu_cost_us: 20,
        ram_alloc_bytes: 1024,
        db_reads: 1,
        redis_ops: 1,
        ..Default::default()
    });
    (
        ir,
        ScenarioIr {
            duration_us: 1000000,
            workloads: vec![WorkloadIr {
                rps: 1000,
                ..Default::default()
            }],
            ..Default::default()
        },
    )
}
#[test]
fn oom() {
    let (mut i, s) = fixture();
    i.hosts.push(i.hosts[0].clone());
    i.nodes[3].host_id = 1;
    i.hosts[0].ram_bytes = 1000;
    let o = run(&i, &s, 1).unwrap();
    assert_eq!(o.oom_kills, 1);
    assert_eq!(o.errors, 1000)
}
#[test]
fn stampede() {
    let (i, mut s) = fixture();
    assert_eq!(run(&i, &s, 1).unwrap().db_reads, 0);
    s.chaos_events.push(ChaosEventIr {
        end: 1000000,
        target: 2,
        ..Default::default()
    });
    assert_eq!(run(&i, &s, 1).unwrap().db_reads, 1000)
}
#[test]
fn breaker() {
    let (mut i, mut s) = fixture();
    i.endpoints[0].db_writes = 1;
    s.chaos_events.push(ChaosEventIr {
        end: 1000000,
        target: 2,
        fault: Fault::Partition,
        ..Default::default()
    });
    let a = run(&i, &s, 1).unwrap();
    if let Gateway {
        circuit_breaker, ..
    } = &mut i.nodes[0].kind
    {
        *circuit_breaker = true
    }
    let b = run(&i, &s, 1).unwrap();
    assert!(b.shed > 0 && a.retries > b.retries && a.p99_us > b.p99_us)
}
#[test]
fn roundtrip() {
    let (i, _) = fixture();
    assert_eq!(i, SysSimIr::from_binary(&i.binary().unwrap()).unwrap())
}
#[test]
fn million() {
    let (i, mut s) = fixture();
    s.duration_us = 1000000000;
    let start = std::time::Instant::now();
    assert_eq!(run(&i, &s, 1).unwrap().requests, 1000000);
    println!("{:?}", start.elapsed())
}
#[test]
fn wal_backlog() {
    let (mut i, s) = fixture();
    i.endpoints[0].db_writes = 1;
    i.endpoints[0].payload_in_bytes = 1024;
    let o = run(&i, &s, 42).unwrap();
    assert_eq!(o.db_writes, 1000);
    assert!(o.max_repl_lag_us > 9000000);
}
#[test]
fn queued_pool_timeout() {
    let (mut i, mut s) = fixture();
    s.workloads[0].rps = 10000;
    if let PostgresCluster {
        pool_max, max_iops, ..
    } = &mut i.nodes[3].kind
    {
        *pool_max = 1;
        *max_iops = 100
    }
    i.endpoints[0].db_writes = 1;
    let o = run(&i, &s, 42).unwrap();
    assert!(o.pool_timeouts > 0 && o.errors > 0)
}
#[test]
fn seeded_replay_and_loss() {
    let (mut i, mut s) = fixture();
    s.workloads[0].pattern = Pattern::Poisson;
    i.links[0].jitter_us = 100;
    i.links[0].loss_bps = 1500;
    let a = run(&i, &s, 12).unwrap();
    let b = run(&i, &s, 12).unwrap();
    assert_eq!(
        (a.requests, a.drops, a.p999_us),
        (b.requests, b.drops, b.p999_us)
    );
    assert!(a.drops > 0 && a.drops < 400);
    assert_ne!(a.requests, run(&i, &s, 1234).unwrap().requests);
}
#[test]
fn swap_latency() {
    let (mut i, mut s) = fixture();
    s.workloads[0].rps = 5;
    i.hosts[0].disk_iops = 100000;
    i.hosts.push(i.hosts[0].clone());
    i.nodes[3].host_id = 1;
    i.hosts[0].ram_bytes = 1150;
    i.hosts[0].swap_bytes = 500;
    i.hosts[0].swappiness = 100;
    let slow = run(&i, &s, 1).unwrap();
    assert_eq!(slow.oom_kills, 0);
    assert_eq!(slow.errors, 0);
    i.hosts[0].ram_bytes = 1 << 30;
    let fast = run(&i, &s, 1).unwrap();
    assert!(slow.p99_us > fast.p99_us);
}
#[test]
fn budget_suppresses_retries_in_the_regular_kernel() {
    let (mut i, mut s) = fixture();
    i.endpoints[0].db_writes = 1;
    s.chaos_events.push(ChaosEventIr {
        end: 1000000,
        target: 2,
        fault: Fault::Partition,
        ..Default::default()
    });
    let before = run(&i, &s, 1).unwrap();
    if let Service {
        retry_budget_bps, ..
    } = &mut i.nodes[1].kind
    {
        *retry_budget_bps = 1000
    }
    let limited = run(&i, &s, 1).unwrap();
    assert!(before.retries > limited.retries && limited.retries > 0);
    assert!(limited.retries <= 100 && limited.retries_suppressed_by_budget > 0);
    assert_eq!(before.retries_suppressed_by_budget, 0);
}
