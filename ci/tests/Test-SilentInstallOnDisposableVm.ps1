#Requires -Version 5.1
#Requires -RunAsAdministrator
<#
.SYNOPSIS
Validates the real EXE installation on a disposable Windows x64 VM.
.DESCRIPTION
Run in elevated 64-bit PowerShell inside a clean VM, disconnected from production and
with a snapshot taken before the test. This installs the provided software and starts
its Windows service. Run Fresh, revert to the clean snapshot, then run Upgrade.
Use signed EXE packages with distinct four-part product versions. Retain the output
from both runs before discarding the VM. The script is never called by CI.
.EXAMPLE
.\Test-SilentInstallOnDisposableVm.ps1 -DisposableVm -Scenario Fresh -CorrectedInstaller .\corrected\ProVdesk.exe
.EXAMPLE
.\Test-SilentInstallOnDisposableVm.ps1 -DisposableVm -Scenario Upgrade -PreviousInstaller .\previous\ProVdesk.exe -CorrectedInstaller .\corrected\ProVdesk.exe
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][switch]$DisposableVm,
    [Parameter(Mandatory)][ValidateSet('Fresh','Upgrade')][string]$Scenario,
    [Parameter(Mandatory)][string]$CorrectedInstaller,
    [string]$PreviousInstaller
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (!$DisposableVm -or ![Environment]::Is64BitProcess) { throw 'Use elevated 64-bit PowerShell inside a disposable Windows x64 VM.' }
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\ProVdesk'
if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath "$env:ProgramFiles/WanPulse/ProVdesk") -or
    (Get-Service -Name 'ProVdesk' -ErrorAction SilentlyContinue)) {
    throw 'Restore the clean VM snapshot before starting either scenario.'
}

function Get-TestPackage([string]$Path) {
    $item = Get-Item -LiteralPath $Path
    $version = $item.VersionInfo.ProductVersion
    if ($version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw "Expected a four-part ProductVersion on $($item.Name)." }
    [pscustomobject]@{ File = $item.FullName; Version = $version; SHA256 = (Get-FileHash -LiteralPath $item.FullName).Hash }
}

function Get-InstalledState($Package) {
    $reg = Get-Item -LiteralPath $key -ErrorAction SilentlyContinue
    if (!$reg) { return }
    try {
        $actualVersion = $reg.GetValue('DisplayVersion')
        $location = $reg.GetValue('InstallLocation')
    } finally { $reg.Close() }
    if ($actualVersion -ne $Package.Version -or !$location) { return }
    $exe = Join-Path $location 'ProVdesk.exe'
    $extracted = Join-Path $env:LOCALAPPDATA 'ProVdesk/ProVdesk.exe'
    if (!(Test-Path -LiteralPath $exe -PathType Leaf) -or !(Test-Path -LiteralPath $extracted -PathType Leaf)) { return }
    $hash = (Get-FileHash -LiteralPath $exe).Hash
    if ($hash -ne (Get-FileHash -LiteralPath $extracted).Hash) { return }
    $service = Get-CimInstance Win32_Service -Filter "Name='ProVdesk'"
    if (!$service -or $service.PathName -notmatch ('^\s*"?'+[regex]::Escape($exe)+'"?\s+--service(?:\s|$)')) { return }
    [pscustomobject]@{
        DisplayVersion = $actualVersion; InstalledExe = $exe; InstalledSHA256 = $hash
        Service = $service.Name; ServiceCommand = $service.PathName; StateAtExit = $service.State
    }
}

function Invoke-Package($Package, [switch]$Baseline) {
    # Keep exactly the filename and arguments sent by the Manager.
    $path = Join-Path $stage 'ProVdesk.exe'
    Copy-Item -LiteralPath $Package.File -Destination $path -Force
    $process = Start-Process -FilePath $path -ArgumentList '--silent-install','--install-service' -PassThru
    try {
        # WaitForExit observes just the wrapper, as the Manager does. Start-Process -Wait
        # would also wait for descendants and could hide the premature-return regression.
        if (!$process.WaitForExit(300000)) { throw "Timed out waiting for $($Package.Version) installer." }
        $code = $process.ExitCode
    } finally { $process.Dispose() }
    Write-Host "Package $($Package.Version) SHA256 $($Package.SHA256), wrapper exit $code"
    if (!$Baseline -and $code -ne 0) { throw "Corrected installer returned $code. See $env:LOCALAPPDATA\ProVdesk-installer.log." }
    $state = Get-InstalledState $Package
    if ($Baseline) {
        # Old wrappers can exit early. Establish that the old build was installed
        # before testing the upgrade; the corrected build is checked immediately.
        $stop = [DateTime]::UtcNow.AddMinutes(2)
        while (!$state -and [DateTime]::UtcNow -lt $stop) {
            Start-Sleep -Seconds 1
            $state = Get-InstalledState $Package
        }
    }
    if (!$state) { throw "Version $($Package.Version), installed binary and matching service were not observed together." }
    $state
}

$corrected = Get-TestPackage $CorrectedInstaller
$stage = [IO.Directory]::CreateDirectory((Join-Path $env:TEMP ('provdesk-vm-smoke-' + [guid]::NewGuid().ToString('N')))).FullName
if ($Scenario -eq 'Upgrade') {
    if (!$PreviousInstaller) { throw 'Upgrade requires -PreviousInstaller.' }
    $previous = Get-TestPackage $PreviousInstaller
    if ([version]$previous.Version -ge [version]$corrected.Version) { throw 'The baseline package must have an older version.' }
    $baselineState = Invoke-Package $previous -Baseline
    $baselineState | Format-List | Out-Host
}
$final = Invoke-Package $corrected
if ($Scenario -eq 'Upgrade' -and $final.InstalledSHA256 -eq $baselineState.InstalledSHA256) {
    throw 'The installed EXE did not change during the upgrade.'
}
Start-Service -Name $final.Service
(Get-Service -Name $final.Service).WaitForStatus('Running', [TimeSpan]::FromSeconds(30))
$final | Format-List | Out-Host
Write-Host "PASS $Scenario. The corrected wrapper returned zero with its payload installed and the real service starts."
