# Drafts for review after publication

## Show HN

Show HN: SysSim – compare DB pool behavior during a cache outage

In our FIFO simulation, 59.74% of database slot time went to requests that expired. Go selects waiters randomly. We added queue disciplines and replayed the same workload. The two public Docker tests both failed. The second passed the error-rate gate and missed success p99 by 15.512 ms.

Run `syssim init --preset go-redis-pg`, then `cd syssim && syssim diff stack.infra candidate.infra --html review.html`. You can inspect the simulated outage offline. We welcome independently held incident data with the prediction locked before disclosure.

https://github.com/salione898909/syssim

## r/sre or r/ExperiencedDevs

How do you check whether your DB pool hands connections to requests that are about to expire?

Our first FIFO model spent 59.74% of busy DB time on doomed requests. The public result missed outage errors by +12.255 percentage points. A later Random configuration changed acquisition and Redis timing too. It passed error rate and missed the success tail by 47.5%. We cannot attribute that change to queue discipline alone.

Try the example above and inspect the success tail alongside errors. Which driver behavior would you measure first? The reports and commitments are in [#1](https://github.com/salione898909/syssim/issues/1) and [#2](https://github.com/salione898909/syssim/issues/2).

## Short thread

1. FIFO vs Random matters when waiters approach a deadline. Our FIFO model spent 59.74% of DB busy time on doomed work. Public trial 1 failed by +12.255 pp on outage errors. https://github.com/salione898909/syssim/issues/1
2. The second configuration passed error rate (-4.405 pp). Success p99 was 48.191 vs 32.679 ms. Official result FAIL. https://github.com/salione898909/syssim/issues/2
3. Run `syssim init --preset go-redis-pg` then `cd syssim && syssim diff stack.infra candidate.infra --html review.html`. The public ledger welcomes independent tests. https://github.com/salione898909/syssim/blob/main/docs/EXTERNAL_TRIALS_LEDGER.md
