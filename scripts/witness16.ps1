[CmdletBinding()]
param(
    [Parameter(Mandatory, Position=0)][ValidateSet('kutt','go')][string]$Target,
    [Parameter(Mandatory, Position=1)][ValidateSet('lock','score')][string]$Phase,
    [Parameter(Position=2)][string]$WitnessUrl,
    [string]$LowRps = "40,80,120"
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $indexPath = git rev-parse --git-path index.lock
    if ($LASTEXITCODE -ne 0) { throw 'Run in the checked-out Git repository.' }
    if (Test-Path -LiteralPath $indexPath) {
        throw "Git index.lock exists at $indexPath. Check for active Git operations before retrying. Nothing published."
    }
    if ($Target -eq 'kutt' -and $Phase -eq 'lock') {
        $rng = [System.Security.Cryptography.RandomNumberGenerator]::Create()
        try {
            foreach ($name in 'BENCH_DB_PASSWORD','BENCH_JWT') {
                $bytes = New-Object byte[] 32
                $rng.GetBytes($bytes)
                [Environment]::SetEnvironmentVariable($name, [Convert]::ToBase64String($bytes), 'Process')
            }
        } finally { $rng.Dispose() }
    }
    $params = @('scripts/witness16.py', $Target, $Phase)
    if ($WitnessUrl) { $params += $WitnessUrl }
    $params += @("--low-rps", $LowRps)
    if (Get-Command py -ErrorAction SilentlyContinue) {
        & py -3 @params
    } else {
        & python @params
    }
    $status = $LASTEXITCODE
} finally { Pop-Location }
exit $status
