# Simulate the contradictory accessibility snapshot seen on the hosted runner.
# This test does not create a window or send any native input.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'cidr_focus.ps1')
$valuePattern = 'Value'
$field = [pscustomobject]@{
    Current = [pscustomobject]@{ HasKeyboardFocus = $false; Value = '' }
    Calls = 0
}
$field | Add-Member ScriptMethod GetCurrentPattern { $this }
$field | Add-Member ScriptMethod SetValue { param($text) $this.Current.Value = $text }
$field | Add-Member ScriptMethod SetFocus { $this.Calls++; $this.Current.HasKeyboardFocus = $true }
$button = [pscustomobject]@{ Current = [pscustomobject]@{ HasKeyboardFocus = $false } }
function Find-Control($Name, $Kind) {
    if ($Kind -eq 'Edit') { return $field }
    if ($Kind -eq 'Button') { return $button }
    if ($Name -eq $marker) { return $true }
}

Set-CidrInput $field 'bad' 1
$marker = 'Keys:input:none:none'
if (!(Test-CidrKeyTarget Tab 1 'bad')) { throw 'Missing initial focus' }
$field.Current.HasKeyboardFocus = $false
$button.Current.HasKeyboardFocus = $true
$marker = 'Keys:button:tab-input:tab-button'
if (!(Test-CidrKeyTarget Enter 1 'bad')) { throw 'Unexpected button target' }
$marker = 'Keys:blurred:tab-input:tab-button'
if (Test-CidrKeyTarget Enter 1 'bad') { throw 'Enter allowed on blurred document' }

$field.Current.HasKeyboardFocus = $true
$button.Current.HasKeyboardFocus = $false
$valid = '192.0.2.1/31'
Set-CidrInput $field $valid 2
if ($field.Calls -ne 1) { throw 'Redundant UIA focus after error' }
$marker = 'Keys:blurred:enter-button:enter-button'
if (Test-CidrKeyTarget Tab 2 $valid) { throw 'Stale UIA focus allowed Tab' }
$marker = 'Keys:input:enter-button:enter-button'
if (!(Test-CidrKeyTarget Tab 2 $valid)) { throw 'Missing restored focus' }
if (Test-CidrKeyTarget Tab 2 'bad') { throw 'Stale input value allowed Tab' }
$field.Current.HasKeyboardFocus = $false
if (Test-CidrKeyTarget Tab 2 $valid) { throw 'Missing UIA focus allowed Tab' }
Write-Host 'CIDR keyboard focus regression passed'
