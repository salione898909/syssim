# Capacity curve

Maximum sustainable RPS within range **2400**. First bottleneck **edge**. First failing metric **error_rate**.

RPS | p50 | p99 | Error bps | Peak Replicas | Monthly Cost | Status
---:|---:|---:|---:|---:|---:|---
1000 | 4003 us | 4003 us | 0 | 2 | $1361.57 | PASS
1428 | 4003 us | 4003 us | 0 | 2 | $1458.11 | PASS
1857 | 4003 us | 4003 us | 0 | 2 | $1554.88 | PASS
2285 | 4003 us | 4003 us | 0 | 2 | $1651.42 | PASS
2392 | 4003 us | 4003 us | 0 | 2 | $1675.56 | PASS
2398 | 4003 us | 4003 us | 0 | 2 | $1676.91 | PASS
2399 | 4003 us | 4003 us | 0 | 2 | $1677.14 | PASS
2400 | 4003 us | 4003 us | 0 | 2 | $1677.36 | PASS
2401 | 4003 us | 4003 us | 4 | 2 | $1677.36 | FAIL
2405 | 4003 us | 4003 us | 20 | 2 | $1677.36 | FAIL
2418 | 4003 us | 4003 us | 74 | 2 | $1677.36 | FAIL
2445 | 4003 us | 4003 us | 184 | 2 | $1677.36 | FAIL
2499 | 4003 us | 4003 us | 396 | 2 | $1677.36 | FAIL
2714 | 4003 us | 4003 us | 2137 | 2 | $1617.36 | FAIL
3142 | 4003 us | 4003 us | 3889 | 2 | $1569.09 | FAIL
3571 | 1002 us | 4003 us | 5110 | 2 | $1529.84 | FAIL
4000 | 1002 us | 4003 us | 6000 | 2 | $1496.91 | FAIL
