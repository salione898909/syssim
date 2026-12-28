use super::*;
impl Fields<'_> {
    pub(super) fn number(&mut self, key: &str, d: f64, max: f64) -> R<f64> {
        let Some(t) = self.0.remove(key) else {
            return Ok(d);
        };
        let v = if t.v.ends_with('%') && max <= 100. {
            t.quantity("pct")? as f64 * max / 10000.
        } else {
            t.v.parse().map_err(|_| t.err("E003", "expected number"))?
        };
        if !(0.0..=max).contains(&v) {
            return Err(t.err("E003", "number out of range"));
        }
        Ok(v)
    }
    pub(super) fn gateway(&mut self) -> R<LlmGateway> {
        let mut providers = vec![];
        for (name, fields) in self.5.drain(..) {
            if name.v.is_empty() || providers.iter().any(|p: &Provider| p.name == name.v) {
                return Err(name.err("E002", "invalid or duplicate provider name"));
            }
            let mut f = Fields(fields, None, None, None, vec![], vec![]);
            providers.push(Provider {
                name: name.v.to_string(),
                rpm_limit: f.count("rpm_limit", 0, 0, u32::MAX)? as u64,
                tpm_limit: f.count("tpm_limit", 0, 0, u32::MAX)? as u64,
                input_usd_per_1m: f.number("input_usd_per_1m", 0., 1e9)?,
                output_usd_per_1m: f.number("output_usd_per_1m", 0., 1e9)?,
                ttft_ms: f.count("ttft_ms", 100, 0, 3600000)? as u64,
                tpot_ms: f.count("tpot_ms", 10, 0, 60000)? as u64,
                overload_529_prob: f.number("overload_529_prob", 0., 1.)?,
            });
            f.done()?
        }
        if providers.is_empty() {
            return Err("llm_gateway requires providers".into());
        }
        Ok(LlmGateway {
            providers,
            semantic_cache_hit_rate: self.number("semantic_cache_hit_rate", 0., 1.)?,
            cache_hit_ms: self.count("cache_hit_ms", 2, 0, 3600000)? as u64,
            honor_retry_after: self.flag("honor_retry_after", true)?,
            full_jitter: self.flag("full_jitter", false)?,
            deadline_ms: self.count("deadline_ms", 0, 0, 86400000)? as u64,
            max_retries: self.count("max_retries", 0, 0, 100)?,
            interactive_reserve_pct: self.number("interactive_reserve_pct", 0., 100.)?,
            calls: vec![],
        })
    }
    pub(super) fn spot(&mut self) -> R<SpotPool> {
        let percent = self
            .0
            .get("pdb_min_available")
            .is_some_and(|v| v.v.ends_with('%'));
        let pdb = if percent {
            self.num("pdb_min_available", "pct", 0)? as u32
        } else {
            self.count("pdb_min_available", 0, 0, 1000000)?
        };
        Ok(SpotPool {
            spot_ratio: self.number("spot_ratio", 0., 1.)?,
            spot_discount_pct: self.number("spot_discount_pct", 70., 100.)?,
            reclaim_notice_ms: self.count("reclaim_notice_ms", 120000, 0, 86400000)? as u64,
            node_provision_ms: self.count("node_provision_ms", 45000, 1, 86400000)? as u64,
            pod_drain_ms: self.count("pod_drain_ms", 0, 0, 86400000)? as u64,
            pdb_min_available: pdb,
            pdb_percent: percent,
            on_demand_fallback: self.flag("on_demand_fallback", false)?,
            instance_diversity: self.count("instance_diversity", 1, 1, 1024)?,
        })
    }
}
