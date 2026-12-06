$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

function Find-InnoSetupCompiler {
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    foreach ($path in $candidates) {
        if ($path -and (Test-Path -LiteralPath $path)) {
            return $path
        }
    }
    throw 'Inno Setup 6 (ISCC.exe) was not found. Install Inno Setup 6 and retry.'
}

$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    cargo build --release --locked --offline
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }

    $cargoToml = Get-Content -LiteralPath (Join-Path $project 'Cargo.toml') -Raw
    $verMatch = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
    $appVersion = if ($verMatch.Success) { $verMatch.Groups[1].Value } else { '0.1.0' }

    $dist = Join-Path $project 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $setup = Join-Path $dist 'PinFlow-Setup.exe'
    if (Test-Path -LiteralPath $setup) { Remove-Item -LiteralPath $setup }

    $iscc = Find-InnoSetupCompiler
    $issPath = Join-Path $PSScriptRoot 'pinflow.iss'
    & $iscc "/DMyAppVersion=$appVersion" $issPath
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $setup)) {
        throw "Inno Setup packaging failed. Exit code $LASTEXITCODE"
    }

    Get-Item -LiteralPath $setup | Select-Object FullName, Length
} finally {
    Pop-Location
}
