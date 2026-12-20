# No installer, desktop process, or user input. Exercise only the coordinator.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'lifecycle_checks.ps1')
$db = $PSCommandPath
$before = (Get-FileHash -LiteralPath $db).Hash
$app = $entry = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$steps = [Collections.Generic.List[string]]::new()
function Test-KeyboardControl {
    $steps.Add('control')
    if ('control' -in $simulate) { throw 'Simulated control failure' }
}
function Test-Desktop($Stage, $Route) {
    if ($Stage -eq 'keyboard') { $Stage = $Route }
    $steps.Add($Stage)
    if ($Stage -in $simulate) { throw "Simulated $Stage failure" }
}
function Install-Candidate { $steps.Add('install') }
function Remove-Candidate([switch]$Purge) {
    $steps.Add($(if ($Purge) { 'purge' } else { 'remove' }))
}

foreach ($scenario in 'none','SendInput','Window','control,upgrade,SendInput,Window,reinstall') {
    $steps.Clear()
    $simulate = $scenario.Split(',')
    $message = ''
    try { Test-UpgradedInstallation } catch { $message = $_.Exception.Message }
    if (($steps -join ',') -ne 'upgrade,control,SendInput,Window,remove,install,reinstall,purge') {
        throw "Skipped checks for $scenario"
    }
    if ($scenario -eq 'none') {
        if ($message) { throw $message }
    } else {
        foreach ($failure in $simulate) {
            if (!$message.Contains($failure)) { throw "Missing failure for $failure" }
        }
    }
    Write-Host "Coordinator test passed: $scenario"
}
if ($IsWindows) {
    Add-Type -Path (Join-Path $PSScriptRoot 'KeyboardProbe.cs')
    foreach ($route in 'SendInput','Window') {
        try {
            [KeyboardProbe]::Press([IntPtr]::Zero, 'Tab', $route)
            throw "Null window accepted for $route"
        } catch [System.Management.Automation.MethodInvocationException] {
            if ($_.Exception.InnerException -isnot [InvalidOperationException]) { throw }
        }
    }
    if ([KeyboardProbe]::OwnsFocus([IntPtr]::Zero)) { throw 'Invalid focus guard' }
}
