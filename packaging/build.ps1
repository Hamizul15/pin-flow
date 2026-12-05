$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    cargo build --release --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    $dist = Join-Path $project 'dist'
    $payload = Join-Path $dist 'payload'
    New-Item -ItemType Directory -Force -Path $payload | Out-Null
    Copy-Item -LiteralPath (Join-Path $project 'target\release\pinflow.exe') -Destination (Join-Path $payload 'pinflow.exe') -Force
    Copy-Item -LiteralPath (Join-Path $project 'README.md') -Destination (Join-Path $payload 'README.md') -Force
    foreach ($name in @('install.ps1','uninstall.ps1')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $payload $name) -Force
    }
    Compress-Archive -LiteralPath (Join-Path $payload 'pinflow.exe'), (Join-Path $payload 'README.md') -DestinationPath (Join-Path $dist 'PinFlow-portable.zip') -Force
    $setup = Join-Path $dist 'PinFlow-Setup.exe'
    if (Test-Path -LiteralPath $setup) { Remove-Item -LiteralPath $setup }
    $sedPath = Join-Path $dist 'setup.sed'
    $sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3
[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=0
HideExtractAnimation=1
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=Install PinFlow for your Windows account?
DisplayLicense=
FinishMessage=
TargetName=$setup
FriendlyName=PinFlow Setup
AppLaunched=powershell.exe -NoProfile -ExecutionPolicy Bypass -File install.ps1
PostInstallCmd=<None>
AdminQuietInstCmd=
UserQuietInstCmd=
SourceFiles=SourceFiles
[Strings]
FILE0="pinflow.exe"
FILE1="README.md"
FILE2="install.ps1"
FILE3="uninstall.ps1"
[SourceFiles]
SourceFiles0=$payload\
[SourceFiles0]
%FILE0%=
%FILE1%=
%FILE2%=
%FILE3%=
"@
    Set-Content -LiteralPath $sedPath -Value $sed -Encoding ASCII
    $iexpress = Join-Path $env:WINDIR 'System32\iexpress.exe'
    $pack = Start-Process -FilePath $iexpress -ArgumentList '/N /Q setup.sed' -WorkingDirectory $dist -WindowStyle Hidden -Wait -PassThru
    # IExpress can return before its child cabinet writer has finished.
    $deadline = (Get-Date).AddSeconds(45)
    while (-not (Test-Path -LiteralPath $setup) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    if ($pack.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $setup)) { throw ("Windows setup packaging failed. Exit code " + $pack.ExitCode) }
    Get-Item -LiteralPath $setup, (Join-Path $dist 'PinFlow-portable.zip') | Select-Object FullName,Length
} finally { Pop-Location }
