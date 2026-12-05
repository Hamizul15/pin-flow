$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

function Set-ExeIcon {
    param([string]$ExePath, [string]$IcoPath)
    if (-not ('PinFlowPeIconUpdater' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;

public static class PinFlowPeIconUpdater
{
    private const uint LOAD_LIBRARY_AS_DATAFILE = 0x00000002;
    private static readonly IntPtr RT_ICON = (IntPtr)3;
    private static readonly IntPtr RT_GROUP_ICON = (IntPtr)14;

    private delegate bool EnumResNameProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, IntPtr lParam);
    private delegate bool EnumResLangProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, ushort wIDLanguage, IntPtr lParam);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr LoadLibraryExW(string lpFileName, IntPtr hFile, uint dwFlags);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool FreeLibrary(IntPtr hModule);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool EnumResourceNamesW(IntPtr hModule, IntPtr lpType, EnumResNameProc lpEnumFunc, IntPtr lParam);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool EnumResourceLanguagesW(IntPtr hModule, IntPtr lpType, IntPtr lpName, EnumResLangProc lpEnumFunc, IntPtr lParam);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern IntPtr BeginUpdateResourceW(string pFileName, bool bDeleteExistingResources);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    private static extern bool UpdateResourceW(IntPtr hUpdate, IntPtr lpType, IntPtr lpName, ushort wLanguage, byte[] lpData, uint cbData);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool EndUpdateResourceW(IntPtr hUpdate, bool fDiscard);

    private static List<Tuple<IntPtr, IntPtr, ushort>> CollectExisting(string exePath)
    {
        var items = new List<Tuple<IntPtr, IntPtr, ushort>>();
        IntPtr hMod = LoadLibraryExW(exePath, IntPtr.Zero, LOAD_LIBRARY_AS_DATAFILE);
        if (hMod == IntPtr.Zero) return items;
        try
        {
            foreach (var resType in new[] { RT_GROUP_ICON, RT_ICON })
            {
                var names = new List<IntPtr>();
                EnumResourceNamesW(hMod, resType, (m, t, name, lp) => {
                    names.Add(name);
                    return true;
                }, IntPtr.Zero);
                foreach (var name in names)
                {
                    EnumResourceLanguagesW(hMod, resType, name, (m, t, n, lang, lp) => {
                        items.Add(Tuple.Create(resType, name, lang));
                        return true;
                    }, IntPtr.Zero);
                }
            }
        }
        finally
        {
            FreeLibrary(hMod);
        }
        return items;
    }

    public static void ReplaceIcon(string exePath, string icoPath)
    {
        byte[] ico = File.ReadAllBytes(icoPath);
        if (ico.Length < 6) throw new InvalidDataException("Invalid ICO file.");
        int count = BitConverter.ToUInt16(ico, 4);
        if (count <= 0 || ico.Length < 6 + count * 16) throw new InvalidDataException("Truncated ICO directory.");

        var existing = CollectExisting(exePath);
        IntPtr hUpdate = BeginUpdateResourceW(exePath, false);
        if (hUpdate == IntPtr.Zero) throw new Win32Exception(Marshal.GetLastWin32Error(), "BeginUpdateResourceW failed");

        bool committed = false;
        try
        {
            foreach (var entry in existing)
            {
                UpdateResourceW(hUpdate, entry.Item1, entry.Item2, entry.Item3, null, 0);
            }

            byte[] group = new byte[6 + count * 14];
            Array.Copy(ico, 0, group, 0, 6);

            const ushort langUs = 1033;
            for (int i = 0; i < count; i++)
            {
                int srcOff = 6 + i * 16;
                int bytesInRes = BitConverter.ToInt32(ico, srcOff + 8);
                int imgOff = BitConverter.ToInt32(ico, srcOff + 12);
                byte[] img = new byte[bytesInRes];
                Array.Copy(ico, imgOff, img, 0, bytesInRes);

                ushort iconId = (ushort)(i + 1);
                if (!UpdateResourceW(hUpdate, RT_ICON, (IntPtr)iconId, langUs, img, (uint)img.Length))
                    throw new Win32Exception(Marshal.GetLastWin32Error(), "UpdateResourceW(RT_ICON) failed");

                int dstOff = 6 + i * 14;
                Array.Copy(ico, srcOff, group, dstOff, 12);
                group[dstOff + 12] = (byte)(iconId & 0xFF);
                group[dstOff + 13] = (byte)((iconId >> 8) & 0xFF);
            }

            if (!UpdateResourceW(hUpdate, RT_GROUP_ICON, (IntPtr)1, langUs, group, (uint)group.Length))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "UpdateResourceW(RT_GROUP_ICON) failed");

            if (!EndUpdateResourceW(hUpdate, false))
                throw new Win32Exception(Marshal.GetLastWin32Error(), "EndUpdateResourceW failed");
            committed = true;
        }
        finally
        {
            if (!committed) EndUpdateResourceW(hUpdate, true);
        }
    }
}
'@
    }
    [PinFlowPeIconUpdater]::ReplaceIcon($ExePath, $IcoPath)
}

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
    $icoPath = Join-Path $project 'assets\pinflow.ico'
    if (Test-Path -LiteralPath $icoPath) {
        Set-ExeIcon -ExePath $setup -IcoPath $icoPath
    }
    Get-Item -LiteralPath $setup | Select-Object FullName,Length
} finally { Pop-Location }
