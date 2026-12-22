"""Run in a fresh Compose project. Fit on training runs, record prediction before holdout."""
import json, os, re, subprocess, sys
from pathlib import Path
os.chdir(Path(__file__).resolve().parent)
bin = str(Path("../../target/release/syssim").resolve())
compose = ["docker","compose","-p",f"syssim-bench-{os.getpid()}"]

def measure(clients=0,rate=0):
    args = compose+["run","--rm","--no-deps","-T","-e",f"CLIENTS={clients}","-e",f"RATE={rate}",
                    "load","run","--quiet","/load.js"]
    row=json.loads(subprocess.check_output(args))
    print(clients,rate,row,flush=True)
    if row["err_rate"] or row["dropped"]:
        raise RuntimeError("invalid measurement, errors or dropped iterations")
    return dict(concurrency=clients,**row)

def predict(rows,training):
    Path("training.json").write_text(json.dumps(rows,indent=2))
    subprocess.run([bin,"calibrate","--node","orders","--input","training.json","--out","fit.prof"],check=True)
    profile=Path("fit.prof").read_text()
    score=float(re.search(r"r_squared: ([-.0-9]+)",profile)[1])
    # Estimate service time and bounded jitter from 1x and 2x only.
    median=sum(x["p50_us"] for x in training)/len(training)
    tail=sum(x["p99_us"] for x in training)/len(training)
    jitter=round(max(0,min(2*(tail-median),2*(median-500))))
    cpu=max(1,round(median-489-jitter/2))
    Path("work.prof").write_text(profile.rstrip()[:-1]+
        f" endpoint /order {{ cpu_cost: {cpu}us db_writes: 1 db_reads: 1 }}\n}}\n")
    Path("work.infra").write_text(Path("bench.infra").read_text().replace(
        "ingress edge -> orders {",f"ingress edge -> orders {{ jitter: {jitter}us"))
    Path("holdout.op").write_text("scenario five { duration:20s workload /order constant 500rps }")
    subprocess.run([bin,"run","work.infra","--profile","work.prof","holdout.op","--json","sim.json"],check=True)
    return score,json.loads(Path("sim.json").read_text())["p99_us"]

def passes(score, predicted, measured):
    return score >= 0.90 and abs(predicted-measured)*100 < 15*measured

def main():
    try:
        subprocess.run(compose+["up","--build","--wait","-d"],check=True)
        measure(rate=50)
        rows=[measure(clients=n) for n in (1,2,3,4,6,8)]
        training=[measure(rate=r) for r in (100,200)]
        score,pred=predict(rows,training)
        real=measure(rate=500)
        err=abs(pred/real["p99_us"]-1)
        result=dict(training=training,holdout=real,r_squared=score,predicted_us=pred,relative_error=err)
        Path("validation.json").write_text(json.dumps(result,indent=2))
        print(result)
        return int(not passes(score,pred,real["p99_us"]))
    finally:
        subprocess.run(compose+["down","--volumes","--remove-orphans"],check=True)

if __name__=="__main__":
    sys.exit(main())
