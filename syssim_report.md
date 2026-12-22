# shop incident report

**PASS** at replay second 0. SLA PASS. Policy PASS.

80000 requests, 4 errors, p99 28.02 ms, $1446.74/month.

## Topology

- "edge" on "ingress_host" "us-west-2"
- "checkout" on "host_east" "us-east-1"
- "checkout_west" on "host_west" "eu-west-1"

## Policy and active faults

No violations or active faults.

## Blast radius

- edge / Kill | 5000 bps errors | p99 4005 us
- checkout / CPU throttle | 1333 bps errors | p99 7007 us
- checkout / Kill | 1333 bps errors | p99 4005 us
- checkout / Loss | 248 bps errors | p99 4005 us
- checkout / Delay | 8 bps errors | p99 54015 us
