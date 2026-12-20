# UI Automation observations are not screenshots or proof of Narrator speech.
$ErrorActionPreference = 'Stop'
if ($env:NTK_RUNNER -ne 'github-hosted' -or $env:GITHUB_ACTIONS -ne 'true') { throw 'Hosted CI only' }
Add-Type -AssemblyName UIAutomationTypes,UIAutomationClient,WindowsBase
$ui = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]
$root = $ui::RootElement
$id = 'io.github.eton7946.networktoolkit'
$watch = [Diagnostics.Stopwatch]::StartNew()
$seen = @{}
$history = @{}
$names = 'Service check failed', 'Service recovered'
$polls = 0
try {
    $manager = [Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]
    Write-Output "Toast notifier setting: $($manager::CreateToastNotifier($id).Setting)"
} catch { Write-Output 'Toast setting unavailable' }
while ($watch.Elapsed.TotalSeconds -lt 18) {
    $shell = @(Get-Process -Name ShellExperienceHost,ShellHost,explorer -ErrorAction SilentlyContinue).Id
    foreach ($window in $root.FindAll($scope::Children,[System.Windows.Automation.Condition]::TrueCondition)) {
        try {
            if ($window.Current.ProcessId -notin $shell -or $window.Current.IsOffscreen) { continue }
            $polls++
            foreach ($name in $names) {
                $condition = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty,$name)
                $element = $window.FindFirst($scope::Descendants,$condition)
                if ($element -and !$element.Current.IsOffscreen -and $element.Current.BoundingRectangle.Width -gt 0) {
                    $seen[$name] = $true
                }
            }
        } catch { continue } # Shell window may disappear between calls.
    }
    Start-Sleep -Milliseconds 200
}
try {
    foreach ($toast in $manager::History.GetHistory($id)) {
        foreach ($name in $names) {
            if ($toast.Content.GetXml().Contains($name)) { $history[$name] = $true }
        }
    }
} catch { Write-Output 'Toast history unavailable' }
Write-Output "Shell windows sampled=$polls. No human banner or speech verification."
foreach ($name in $names) {
    Write-Output "$name shell UIA on-screen=$($seen.ContainsKey($name)) history=$($history.ContainsKey($name))"
}
