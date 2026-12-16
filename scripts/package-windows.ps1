# MyRadio Windows 打包(T3.6 / T3.7)
# 由 release.yml 呼叫:建置 release → 產 NSIS 安裝程式。
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$version = (Get-Content Cargo.toml | Select-String '^version = "([^"]+)"').Matches[0].Groups[1].Value
Write-Host "==> build release v$version"
cargo build --release

New-Item -ItemType Directory -Force -Path dist | Out-Null

Write-Host "==> NSIS installer"
if (-not (Get-Command makensis -ErrorAction SilentlyContinue)) {
    choco install nsis -y --no-progress
    # choco 装完后本 session 的 PATH 不一定更新;显式补上已知位置。
    $env:Path = "$env:Path;C:\ProgramData\chocolatey\bin;C:\Program Files (x86)\NSIS"
}
makensis "/DAPP_VERSION=$version" packaging/windows/installer.nsi
if ($LASTEXITCODE -ne 0) { throw "makensis 失败 (exit $LASTEXITCODE)" }

$exe = Get-ChildItem dist\*-setup.exe -ErrorAction SilentlyContinue
if (-not $exe) { throw "找不到 setup.exe — 打包失败" }
Write-Host "==> done:"
$exe | ForEach-Object { Write-Host "    $($_.FullName)" }