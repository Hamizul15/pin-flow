$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
try {
    $installPath = [IO.Path]::GetFullPath($PSScriptRoot)
    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PinFlow'
    $registered = (Get-ItemProperty -Path $key).InstallLocation
    if ([IO.Path]::GetFullPath($registered) -ne $installPath) { throw 'The installed application location does not match.' }
    $exe = Join-Path $installPath 'pinflow.exe'
    if (Get-Process pinflow -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
        throw 'Exit PinFlow from its tray menu before uninstalling.'
    }
    $answer = [Windows.Forms.MessageBox]::Show('Uninstall PinFlow? Your saved configuration will be kept.', 'PinFlow', 'YesNo')
    if ($answer -ne 'Yes') { exit 0 }
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name PinFlow -ErrorAction SilentlyContinue
    $shortcutFolder = Join-Path ([Environment]::GetFolderPath('Programs')) 'PinFlow'
    $shortcut = Join-Path $shortcutFolder 'PinFlow.lnk'
    if (Test-Path -LiteralPath $shortcut) { Remove-Item -LiteralPath $shortcut }
    if ((Test-Path -LiteralPath $shortcutFolder) -and -not (Get-ChildItem -LiteralPath $shortcutFolder)) { Remove-Item -LiteralPath $shortcutFolder }
    foreach ($name in @('pinflow.exe', 'uninstall.ps1', 'README.md')) {
        $file = Join-Path $installPath $name
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
    }
    foreach ($name in @('DisplayName','DisplayVersion','InstallLocation','DisplayIcon','UninstallString')) {
        Remove-ItemProperty -Path $key -Name $name
    }
    Remove-Item -LiteralPath $key
    if (-not (Get-ChildItem -LiteralPath $installPath)) { Remove-Item -LiteralPath $installPath }
} catch {
    [Windows.Forms.MessageBox]::Show($_.Exception.Message, 'PinFlow uninstall') | Out-Null
    exit 1
}
