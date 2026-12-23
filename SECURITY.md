# Security policy

| Release | Security fixes |
|---|---|
| v1.5.x | Supported |
| Earlier versions | Upgrade to the current 1.5.x patch |

Report suspected vulnerabilities privately through [GitHub Security Advisories](https://github.com/salione898909/syssim/security/advisories/new). Include the affected version, platform, a minimal sanitized example, expected and actual behavior, and impact. Please omit credentials and production records. Keep details private while maintainers investigate. If the form is unavailable, ask a maintainer to enable private vulnerability reporting without posting technical details publicly.

SysSim sends no telemetry. Ordinary compilation and simulation run locally with no outbound network calls. Live measurements send requests only when explicitly configured with load targets such as `--target-url` and related fault-control endpoints. Use systems you own or have permission to test. The installers, dependency managers, Docker harness and GitHub workflows separately download or publish resources.

Check archive digests against SHA256SUMS.txt before extraction. A checksum from the same release detects corruption but cannot establish the publisher's identity on its own. Review scripts before running them. The Docker socket grants extensive host access. Run the validation harness only from reviewed code on a dedicated test host.
