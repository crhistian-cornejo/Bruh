# Makes the Windows installer: scripts\installer.ps1 [-Built] [-WhatsApp]. With -Built it uses what build.ps1 already left.
# Without -Built it builds first, and -WhatsApp is passed on to that build. It needs Inno Setup 6 (jrsoftware.org).
# It ends up in %LOCALAPPDATA%\bruh-build\instaladores. Unsigned: SmartScreen will warn on other PCs.
param([switch]$Built, [switch]$WhatsApp)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
if (-not $Built) { & "$PSScriptRoot\build.ps1" -WhatsApp:$WhatsApp; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } }
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
$iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { Write-Error "Inno Setup 6 is missing: winget install JRSoftware.InnoSetup"; exit 1 }
$out = "$env:LOCALAPPDATA\bruh-build\instaladores"
& $iscc /Qp "/DVersion=$version" "/DFrom=$env:LOCALAPPDATA\bruh-build\Bruh Native" "/O$out" apps\desktop\win\Bruh.iss
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Output "$out\Bruh-Native-$version-windows-x64.exe"
