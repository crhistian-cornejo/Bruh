# Builds Bruh Native on a Windows PC: scripts\build.ps1 [-Debug] [-WhatsApp]. It needs Rust (rustup.rs) and the C++ tools of Visual Studio.
# The output folder is %LOCALAPPDATA%\bruh-build\Bruh Native. Unsigned: SmartScreen will warn on other PCs. For the installer: scripts\installer.ps1.
# The WhatsApp program is not in the app unless you ask for it (see bridges\whatsapp\README.md).
param([switch]$Debug, [switch]$WhatsApp)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\bruh-build\native" }
$kind = if ($Debug) { "debug" } else { "release" }
$flags = @("build", "-p", "bruh-native"); if (-not $Debug) { $flags += "--release" }
# The line to WhatsApp is a program of its own, and optional. Published (extra.ps1), a release build knows where to bring it from when
# somebody links WhatsApp. If not, it goes inside only with -WhatsApp. A debug build always needs the switch.
$published = "bridges\whatsapp\publicado\windows-x86_64"
$download = -not $Debug -and (Test-Path $published)
$inside = -not $download -and $WhatsApp
foreach ($name in "URL", "SHA256", "SIZE") { Remove-Item "Env:BRUH_WHATSAPP_$name" -ErrorAction SilentlyContinue }
if ($download) { foreach ($line in Get-Content $published) { $name, $value = $line -split "=", 2; if ($name) { Set-Item "Env:$name" $value } } }
# What Visual C++ needs goes inside: a PC without its libraries would not open it.
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo @flags
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = "$env:LOCALAPPDATA\bruh-build\Bruh Native"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$env:CARGO_TARGET_DIR\$kind\bruh-native.exe" $out -Force
# The folder is reused: a WhatsApp program from an earlier build must not stay in it.
Remove-Item "$out\bruh-whatsapp.exe" -ErrorAction SilentlyContinue
if ($inside) {
    $small = if ($Debug) { "debug" } else { "small" }
    $own = @("build", "-p", "bruh_whatsapp"); if (-not $Debug) { $own += "--profile", "small" }
    cargo @own
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    Copy-Item "$env:CARGO_TARGET_DIR\$small\bruh-whatsapp.exe" $out -Force
}
python scripts\licenses.py x86_64-pc-windows-msvc "$out\Licencias.txt"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Output "$out\bruh-native.exe"
