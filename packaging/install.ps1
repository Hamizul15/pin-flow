param([string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\PinFlow'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
try {
    $installPath = [IO.Path]::GetFullPath($Destination)
    if ($installPath -eq [IO.Path]::GetPathRoot($installPath)) { throw 'Choose an application folder.' }
    $exe = Join-Path $installPath 'pinflow.exe'
    $running = Get-Process pinflow -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
    if ($running) { throw 'Exit PinFlow from its tray menu before installing an update.' }
    New-Item -ItemType Directory -Force -Path $installPath | Out-Null
    foreach ($name in @('pinflow.exe', 'uninstall.ps1', 'README.md')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $installPath $name) -Force
    }
    $shortcutFolder = Join-Path ([Environment]::GetFolderPath('Programs')) 'PinFlow'
    New-Item -ItemType Directory -Force -Path $shortcutFolder | Out-Null
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut((Join-Path $shortcutFolder 'PinFlow.lnk'))
    $shortcut.TargetPath = $exe
    $shortcut.WorkingDirectory = $installPath
    $shortcut.Save()
    $uninstall = Join-Path $installPath 'uninstall.ps1'
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PinFlow'
    New-Item -Path $key -Force | Out-Null
    New-ItemProperty -Path $key -Name DisplayName -Value 'PinFlow' -Force | Out-Null
    New-ItemProperty -Path $key -Name DisplayVersion -Value '0.1.0' -Force | Out-Null
    New-ItemProperty -Path $key -Name InstallLocation -Value $installPath -Force | Out-Null
    New-ItemProperty -Path $key -Name DisplayIcon -Value $exe -Force | Out-Null
    New-ItemProperty -Path $key -Name UninstallString -Value ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + $uninstall + '"') -Force | Out-Null
    $startupKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (Get-ItemProperty -Path $startupKey -Name PinFlow -ErrorAction SilentlyContinue) {
        Set-ItemProperty -Path $startupKey -Name PinFlow -Value ('"' + $exe + '" --tray')
    }
    [Windows.Forms.MessageBox]::Show("PinFlow is installed in $installPath. Open it from the Start menu.", 'PinFlow setup') | Out-Null
} catch {
    [Windows.Forms.MessageBox]::Show($_.Exception.Message, 'PinFlow setup') | Out-Null
    exit 1
}
