<#
.SYNOPSIS
  Gimbo Viewer build script.

.DESCRIPTION
  Builds the release and packs dist\GimboViewer-<version>\ (exe, libmpv-2.dll, licences, READMEs)
  into dist\Gimbo-Viewer-v<version>-Portable-win-x64.zip. With Inno Setup 6 installed it also builds
  dist\Gimbo-Viewer-Setup-v<version>.exe (-Setup makes that a must).
  libmpv-2.dll comes from -Mpv, the GIMBO_VIEWER_MPV variable or deps\libmpv-2.dll.
  The ZIP is packed with 7-Zip when it is there (smaller), otherwise with Compress-Archive.
  No administrator rights needed.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Mpv C:\mpv\libmpv-2.dll -Test
#>
param(
    [string]$Mpv,
    [switch]$Test,
    [switch]$Setup,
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
if ($Mpv -and -not (Test-Path -LiteralPath $Mpv)) { throw "libmpv-2.dll not found: $Mpv" }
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

# the name the update check looks for: "-v<version>" and "Portable"
$zip = Join-Path $root "dist\Gimbo-Viewer-v$version-Portable-win-x64.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
$7z = @((Get-Command 7z -ErrorAction SilentlyContinue).Source, "$env:ProgramFiles\7-Zip\7z.exe") | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if ($7z) {
    # plain Deflate at the strongest setting: every unzip tool (and the app's own updater) reads it
    & $7z a -tzip -mx=9 -mfb=258 -mpass=15 -bso0 -bsp0 $zip (Join-Path $dist '*')
    if ($LASTEXITCODE -ne 0) { throw "7-Zip failed ($LASTEXITCODE)" }
} else {
    Compress-Archive -Path (Join-Path $dist '*') -DestinationPath $zip -CompressionLevel Optimal
}
Write-Host "Package: $zip ($([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"

$iscc = @((Get-Command iscc -ErrorAction SilentlyContinue).Source,
          "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
          "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) {
    if ($Setup) { throw 'Inno Setup 6 (ISCC.exe) not found' }
    Write-Host 'No setup: Inno Setup 6 is not installed (the ZIP is complete).'
    return
}
& $iscc /Q "/DAppVersion=$version" "/DSourceDir=$dist" (Join-Path $root 'installer\GimboViewer.iss')
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed ($LASTEXITCODE)" }
$setupExe = Join-Path $root "dist\Gimbo-Viewer-Setup-v$version.exe"
if (-not (Test-Path $setupExe)) { throw "no setup: $setupExe" }
Write-Host "Setup: $setupExe ($([math]::Round((Get-Item $setupExe).Length / 1MB, 1)) MB)"
