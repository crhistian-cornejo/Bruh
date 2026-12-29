# Packs the WhatsApp program to publish it apart: scripts\extra.ps1 <https://folder/where/it/will/be>. It uploads nothing.
# It leaves the .gz in %LOCALAPPDATA%\bruh-build\programas and writes its address and checksum to bridges\whatsapp\publicado, which build.ps1 reads.
param([Parameter(Mandatory)][string]$Base)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
if (-not $Base.StartsWith("https://")) { Write-Error "The address has to be https"; exit 1 }
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\bruh-build\native" }
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build -p bruh_whatsapp --profile small
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
$out = "$env:LOCALAPPDATA\bruh-build\programas"
New-Item -ItemType Directory -Force $out | Out-Null
$half = "$out\bruh-whatsapp.mitad"
$from = [IO.File]::OpenRead("$env:CARGO_TARGET_DIR\small\bruh-whatsapp.exe")
$to = [IO.File]::Create($half)
$zip = New-Object IO.Compression.GZipStream($to, [IO.Compression.CompressionLevel]::Optimal)
try { $from.CopyTo($zip) } finally { $zip.Dispose(); $to.Dispose(); $from.Dispose() }
$sum = (Get-FileHash $half -Algorithm SHA256).Hash.ToLower()
# The sum goes in the name: one that is published is never replaced by another.
$name = "bruh-whatsapp-$version-windows-x86_64-$($sum.Substring(0, 12)).gz"
Move-Item $half "$out\$name" -Force
[IO.File]::WriteAllLines("$(Split-Path $PSScriptRoot)\bridges\whatsapp\publicado\windows-x86_64", @("BRUH_WHATSAPP_URL=$($Base.TrimEnd('/'))/$name", "BRUH_WHATSAPP_SHA256=$sum", "BRUH_WHATSAPP_SIZE=$((Get-Item "$out\$name").Length)"))
Write-Output "$out\$name"
