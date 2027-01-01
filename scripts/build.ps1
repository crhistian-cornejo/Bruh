# Builds Bruh Native on a Windows PC: scripts\build.ps1 [-Debug] [-WhatsApp]. It needs Rust (rustup.rs) and the C++ tools of Visual Studio.
# Release goes to %LOCALAPPDATA%\bruh-build\Bruh Native. Unsigned: SmartScreen will warn on other PCs. For the installer: scripts\installer.ps1.
# The WhatsApp program is not in the app unless you ask for it (see bridges\whatsapp\README.md).
param([switch]$Debug, [switch]$WhatsApp)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
$targetDir = $env:CARGO_TARGET_DIR
if (-not $targetDir) {
    $targetDir = if ($Debug) { Join-Path $PWD "target" } else { "$env:LOCALAPPDATA\bruh-build\native" }
}
$kind = if ($Debug) { "debug" } else { "release" }
$flags = @("build", "-p", "bruh-native"); if (-not $Debug) { $flags += "--release" }
# The line to WhatsApp is a program of its own, and optional. Published (extra.ps1), a release build knows where to bring it from when
# somebody links WhatsApp. If not, it goes inside only with -WhatsApp. A debug build always needs the switch.
$published = "bridges\whatsapp\publicado\windows-x86_64"
$download = -not $Debug -and (Test-Path $published)
$inside = -not $download -and $WhatsApp
foreach ($name in "URL", "SHA256", "SIZE") { Remove-Item "Env:BRUH_WHATSAPP_$name" -ErrorAction SilentlyContinue }
if ($download) { foreach ($line in Get-Content $published) { $name, $value = $line -split "=", 2; if ($name) { Set-Item "Env:$name" $value } } }
# Only distribution needs the static runtime. Do not change the flags of subsequent tests.
$savedFlags = $env:RUSTFLAGS
try {
    if (-not $Debug) { $env:RUSTFLAGS = "-C target-feature=+crt-static" }
    cargo @flags --target-dir $targetDir
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    if ($inside) {
        $small = if ($Debug) { "debug" } else { "small" }
        $own = @("build", "-p", "bruh_whatsapp"); if (-not $Debug) { $own += "--profile", "small" }
        cargo @own --target-dir $targetDir
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
} finally {
    $env:RUSTFLAGS = $savedFlags
}
$out = if ($Debug) { Join-Path $targetDir "Bruh Native" } else { "$env:LOCALAPPDATA\bruh-build\Bruh Native" }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$targetDir\$kind\bruh-native.exe" $out -Force
# The folder is reused: a WhatsApp program from an earlier build must not stay in it.
Remove-Item "$out\bruh-whatsapp.exe" -ErrorAction SilentlyContinue
if ($inside) {
    Copy-Item "$targetDir\$small\bruh-whatsapp.exe" $out -Force
}
python scripts\licenses.py x86_64-pc-windows-msvc "$out\Licencias.txt"
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Output "$out\bruh-native.exe"
