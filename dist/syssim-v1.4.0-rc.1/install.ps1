$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
if (-not (Test-Path (Join-Path $root 'SHA256SUMS.txt'))) {
    $root = Join-Path $root 'dist\syssim-v1.4.0-rc.1'
}
$exe = Join-Path $root 'syssim.exe'
if (-not (Test-Path $exe)) { throw 'Build the bundle on Windows with python scripts/release_bundle.py first.' }
$matchesFound = @(Get-Content (Join-Path $root 'SHA256SUMS.txt') | Where-Object { $_ -match '^[a-fA-F0-9]{64}  syssim\.exe$' })
if ($matchesFound.Count -ne 1) { throw 'Missing or ambiguous checksum' }
$expected = $matchesFound[0].Substring(0,64)
if ((Get-FileHash -Algorithm SHA256 -Path $exe).Hash -ne $expected) { throw 'Checksum mismatch' }
$bin = Join-Path $env:LOCALAPPDATA 'syssim\bin'
New-Item -ItemType Directory -Force -Path $bin | Out-Null
Copy-Item -LiteralPath $exe -Destination (Join-Path $bin 'syssim.exe') -Force
$old = [Environment]::GetEnvironmentVariable('Path','User')
$parts = @($old -split ';' | Where-Object { $_ })
if ($parts -notcontains $bin) {
    [Environment]::SetEnvironmentVariable('Path', (($parts + $bin) -join ';'), 'User')
}
if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
Write-Output "Installed SysSim in $bin"
