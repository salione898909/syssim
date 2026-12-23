#!/usr/bin/env bash
set -euo pipefail
repo=salione898909/syssim
[[ $(gh repo view --json nameWithOwner -q .nameWithOwner) == "$repo" ]]
gh auth status
docker compose version
docker info >/dev/null
case "${1:-}" in
  kutt)
    folder=third-party-bench/evidence
    lock=(python3 third-party-bench/run.py lock)
    score=(python3 third-party-bench/run.py score)
    ;;
  go)
    folder=docker-v160-c
    cmd=(target/release/syssim docker-audit --out "$folder" --pool-max 3 --acquire-timeout-ms 19 --redis-timeout-ms 12 --pool-discipline random --high-rps 480)
    lock=("${cmd[@]}" --phase lock)
    score=("${cmd[@]}" --phase score)
    ;;
  *) exit 2;;
esac
case "${2:-}" in
  lock)
    git diff --quiet && git diff --cached --quiet || exit 2
    cargo build --locked --release -p syssim-cli
    "${lock[@]}"
    git add -- "$folder"
    git commit -m "Pre-lock $1 prediction" -- "$folder"
    git push
    gh issue create -R "$repo" --title "SysSim 1.6 $1 prediction lock $(git rev-parse --short HEAD)" --body-file "$folder/WITNESS_POST.md"
    ;;
  score)
    url=${3:?provide the issue URL}
    [[ $url == "https://github.com/$repo/issues/"* ]]
    commit=$(git rev-parse HEAD)
    git diff --quiet HEAD || exit 2
    git fetch origin
    git merge-base --is-ancestor "$commit" '@{u}'
    gh issue view "$url" --json body,createdAt,url | python3 -c 'import json,sys,pathlib; d=json.load(sys.stdin);assert d["body"].strip()==pathlib.Path(sys.argv[1]).read_text().strip() and d["url"]==sys.argv[2];print(d["createdAt"])' "$folder/WITNESS_POST.md" "$url"
    rc=0
    "${score[@]}" --commit-ref "$commit" --witness-url "$url" || rc=$?
    git add -- "$folder"
    git commit -m "Record $1 attempt, exit $rc" -- "$folder"
    git push
    last=$(tail -1 "$folder/attempt_log.jsonl")
    gh issue comment "$url" --body "Result at https://github.com/$repo/commit/$(git rev-parse HEAD)

$last"
    exit "$rc";;
  *) exit 2;;
esac
