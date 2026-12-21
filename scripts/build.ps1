<#
.SYNOPSIS
  Gimbo Viewer build script.

.DESCRIPTION
  Builds the release and packs dist\GimboViewer-<version>\ (exe, libmpv-2.dll, licences, READMEs)
  into a zip. libmpv-2.dll comes from -Mpv, the GIMBO_VIEWER_MPV variable or deps\libmpv-2.dll.
  No administrator rights needed.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv C:\mpv\libmpv-2.dll
#>
param(
    [string]$Mpv,
    [switch]$Test,
    [switch]$NoPackage
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Error 'cargo not found. Install Rust as described in README.md > "Build".'
}
& cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
if ($Test) {
    & cargo test --release
    if ($LASTEXITCODE -ne 0) { throw "tests failed ($LASTEXITCODE)" }
}

$exe = Join-Path $root 'target\release\GimboViewer.exe'
if (-not (Test-Path $exe)) { throw "no output: $exe" }
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
Write-Host "Built: $exe ($version, $([math]::Round((Get-Item $exe).Length / 1KB)) KB)"
if ($NoPackage) { return }

# libmpv: parameter, then environment, then deps\
$dll = @($Mpv, $env:GIMBO_VIEWER_MPV, (Join-Path $root 'deps\libmpv-2.dll')) | Where-Object { $_ } | ForEach-Object {
    if (Test-Path $_ -PathType Container) { Join-Path $_ 'libmpv-2.dll' } else { $_ }
} | Where-Object { Test-Path $_ -PathType Leaf } | Select-Object -First 1
if (-not $dll) { throw 'libmpv-2.dll not found: pass -Mpv, set GIMBO_VIEWER_MPV or put it in deps\' }

$dist = Join-Path $root "dist\GimboViewer-$version"
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item $exe $dist
Copy-Item $dll (Join-Path $dist 'libmpv-2.dll')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $dist 'LICENSE.txt')
Copy-Item (Join-Path $root 'THIRD-PARTY-NOTICES.txt') $dist
Copy-Item (Join-Path $root 'README.md') $dist
Copy-Item (Join-Path $root 'README.en.md') $dist

$zip = Join-Path $root "dist\GimboViewer-$version-x64.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $dist '*') -DestinationPath $zip -CompressionLevel Optimal
Write-Host "Package: $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
