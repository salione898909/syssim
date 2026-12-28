#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
: "${BASE_INFRA:?}" "${CANDIDATE_INFRA:?}" "${PROFILE:?}" "${OP:?}" "${POLICY:?}"
budget=${HUNT_BUDGET:-0}
[[ $budget =~ ^(0|[1-9][0-9]{0,4})$ && $budget != 1 ]] || { echo "Use 0 or 2–99999 for hunt_budget"; exit 2; }
if [[ -z "${SYSSIM_BIN:-}" ]]; then
  (cd "$root" && cargo build --release --locked -p syssim-cli --target-dir target)
  SYSSIM_BIN="$root/target/release/syssim"
fi
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
args=(--profile "$PROFILE" "$OP" --policy "$POLICY")
check=0
diff=0
"$SYSSIM_BIN" check "$CANDIDATE_INFRA" "${args[@]}" >"$tmp/check" 2>&1 || check=$?
"$SYSSIM_BIN" diff "$BASE_INFRA" "$CANDIDATE_INFRA" "${args[@]}" --md "$tmp/report.md" --json "$tmp/report.json" >"$tmp/log" 2>&1 || diff=$?
status=$((check > diff ? check : diff))
if [[ ${CHECK_METASTABLE:-false} == true ]]; then
  storm=0
  "$SYSSIM_BIN" diff "$BASE_INFRA" "$CANDIDATE_INFRA" --profile "$PROFILE" "$OP" --metastable >>"$tmp/check" 2>&1 || storm=$?
  if ((storm > status)); then status=$storm; fi
fi
if (( budget > 0 && status < 2 )); then
  hunt=0
  "$SYSSIM_BIN" hunt "$CANDIDATE_INFRA" --profile "$PROFILE" "$OP" --budget "$budget" >>"$tmp/check" 2>&1 || hunt=$?
  if ((hunt > 1)); then status=$hunt; fi
fi
{
  echo "## SysSim gate · exit $status"
  echo
  sed 's/^/    /' "$tmp/check"
  echo
  if [[ -s "$tmp/report.md" ]]; then cat "$tmp/report.md"; else sed 's/^/    /' "$tmp/log"; fi
} >"$tmp/summary"
cat "$tmp/summary" >>"${GITHUB_STEP_SUMMARY:-/dev/stdout}"
if [[ "${POST_PR_COMMENT:-false}" == true && "${PR_NUMBER:-}" =~ ^[0-9]+$ ]]; then
  gh pr comment "$PR_NUMBER" --repo "$GITHUB_REPOSITORY" --body-file "$tmp/summary" || echo "PR comment unavailable" >&2
fi
exit "$status"
