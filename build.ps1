# Builds a release executable and copies it to dist\rustcalc.exe.
# Usage:
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $projectRoot

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) {
    $env:PATH = "$cargoBin;$env:PATH"
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo was not found. Install Rust from https://rustup.rs and run the build again.'
}

# The GNU/LLVM Rust target needs a clang-compatible linker. Prefer one already
# in PATH; otherwise look for a portable LLVM-MinGW next to the project.
if (-not (Get-Command x86_64-w64-mingw32-clang -ErrorAction SilentlyContinue)) {
    $searchRoots = @(
        (Join-Path $projectRoot '..\tools\llvm-mingw'),
        (Join-Path $projectRoot 'tools\llvm-mingw'),
        (Join-Path $projectRoot '.tools\llvm-mingw')
    )

    foreach ($root in $searchRoots) {
        if (-not (Test-Path $root)) {
            continue
        }

        $clang = Get-ChildItem -Path $root -Recurse -Filter 'x86_64-w64-mingw32-clang.exe' -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($clang) {
            $env:PATH = "$($clang.DirectoryName);$env:PATH"
            break
        }
    }
}

cargo build --release
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$dist = Join-Path $projectRoot 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item -Force (Join-Path $projectRoot 'target\release\rustcalc.exe') (Join-Path $dist 'rustcalc.exe')
Write-Host 'Built: dist\rustcalc.exe'
