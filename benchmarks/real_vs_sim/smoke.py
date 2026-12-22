"""Check the pipeline with synthetic observations in an isolated directory."""
import os
import shutil
import tempfile
import compare

with tempfile.TemporaryDirectory() as tmp:
    shutil.copy("bench.infra", tmp)
    os.chdir(tmp)
    rows = [dict(concurrency=n, rps=500*n/(1+(.04+.002*n)*(n-1))) for n in (1,2,3,4,6,8)]
    score, predicted = compare.predict(rows, [dict(p50_us=2000, p99_us=3000)]*2)
    assert score > .999 and predicted > 0
    assert compare.passes(.90, 114, 100)
    assert not compare.passes(.90, 115, 100)
    assert not compare.passes(.89, 100, 100)
    print("Synthetic pipeline and score boundaries passed. No live measurements.")
