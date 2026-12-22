"""Release checks, including Linux child RSS in KiB. Run at workspace root."""
import json
import resource
import subprocess
import tempfile
import time
from pathlib import Path

example = Path("examples/flash_sale")
exe = "target/release/syssim"
infra = example / "flash_sale.infra"
args = ["--profile", example / "order_api.prof", example / "black_friday.op"]
subprocess.run([exe, "check", infra, *args], check=True)

with tempfile.TemporaryDirectory() as tmp:
    def simulate(src, name):
        path = Path(tmp) / name
        cmd = [exe, "run", src, *args, "--seed", "42", "--json", path]
        if name == "a.json":
            cmd.extend(["--timeseries", "verification/ts.json"])
        start = time.perf_counter()
        result = subprocess.run(cmd)
        seconds = time.perf_counter() - start
        rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
        print(f"{name} {seconds:.4f} s, peak child RSS {rss} KiB", flush=True)
        assert result.returncode == int(name == "off.json")
        if name != "off.json":
            assert seconds < 2 and rss < 150 * 1024
        return path

    a = simulate(infra, "a.json")
    b = simulate(infra, "b.json")
    subprocess.run(["diff", a, b], check=True)
    print("PASS seed 42, diff a.json b.json = 0 bytes")
    x = json.loads(a.read_bytes())
    ts = json.loads(Path("verification/ts.json").read_bytes())
    assert ts == x["timeseries"]
    assert [v["sec"] for v in ts] == list(range(len(ts)))
    assert sum(v["rps"] for v in ts) == x["requests"] == 1_000_000
    assert all(0 <= v["db_pool_pct"] <= 100 and len(v["host_ram_bytes"]) == 1 for v in ts)
    p99 = [v["p99_us"] for v in ts]
    assert min(p99[20:25]) > max(p99[15:20] + p99[25:30])
    print("PASS p99 us for seconds 19 through 25", p99[19:26], flush=True)
    off = Path(tmp) / "disabled.infra"
    off.write_text(infra.read_text().replace("circuit_breaker: true", "circuit_breaker: false"))
    print("Negative control, expected SLA failure with breaker disabled", flush=True)
    y = json.loads(simulate(off, "off.json").read_bytes())
    assert y["requests"] == x["requests"]
    assert x["shed"] > 0 and x["p99_us"] < y["p99_us"] and x["retries"] < y["retries"]
    print("PASS negative control")
