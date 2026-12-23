$ErrorActionPreference = 'Stop'
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if ($arch -ne 'AMD64') { throw 'Windows x86_64 required' }
$base = 'https://github.com/salione898909/syssim/releases/latest/download'
if ($env:SYSSIM_VERSION) {
    if ($env:SYSSIM_VERSION -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Expected SYSSIM_VERSION=vX.Y.Z' }
    $base = "https://github.com/salione898909/syssim/releases/download/$env:SYSSIM_VERSION"
}
$root = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $asset = 'syssim-windows-x86_64.zip'
    $archive = Join-Path $root $asset
    $manifest = Join-Path $root 'SHA256SUMS.txt'
    Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS.txt" -OutFile $manifest
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $archive
    $rows = @(Get-Content -LiteralPath $manifest | Where-Object { $_ -cmatch '^[a-f0-9]{64}  syssim-windows-x86_64\.zip$' })
    if ($rows.Count -ne 1) { throw 'Missing or ambiguous digest' }
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne $rows[0].Substring(0,64)) { throw 'Checksum mismatch' }
    Expand-Archive -LiteralPath $archive -DestinationPath (Join-Path $root 'unpacked')
    $bin = Join-Path $env:LOCALAPPDATA 'syssim\bin'
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'unpacked\syssim.exe') -Destination (Join-Path $bin 'syssim.exe') -Force
    $parts = @([Environment]::GetEnvironmentVariable('Path','User') -split ';' | Where-Object { $_ })
    if ($parts -notcontains $bin) {
        [Environment]::SetEnvironmentVariable('Path', (($parts + $bin) -join ';'), 'User')
    }
    if (($env:Path -split ';') -notcontains $bin) { $env:Path = "$bin;$env:Path" }
    Write-Output "Installed SysSim in $bin"
    Write-Output 'syssim --version'
    Write-Output 'syssim init demo'
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force
}
