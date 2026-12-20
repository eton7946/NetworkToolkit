param(
    [Parameter(Mandatory)][int]$AppId,
    [Parameter(Mandatory)][ValidateSet('previous','upgrade','keyboard','reinstall')][string]$Stage,
    [Parameter(Mandatory)][ValidateRange(1,65535)][int]$MonitorPort,
    [ValidateSet('SendInput','Window')][string]$Route
)
$ErrorActionPreference = 'Stop'
$target = "http://127.0.0.1:$MonitorPort"
if (!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:NTK_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'eton7946/NetworkToolkit') { throw 'Disposable hosted Windows runner required' }

Add-Type -AssemblyName UIAutomationTypes,UIAutomationClient,WindowsBase
$ui = [System.Windows.Automation.AutomationElement]
$descendants = [System.Windows.Automation.TreeScope]::Descendants
$valuePattern = [System.Windows.Automation.ValuePattern]::Pattern
$app = Get-Process -Id $AppId
if ($app.Path -ne (Join-Path $env:LOCALAPPDATA 'Network Toolkit\ntk-desktop.exe')) { throw 'Unexpected app path' }

function Wait-Check([string]$Description, [scriptblock]$Check, [int]$Seconds = 15) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($app.HasExited) { throw "App exited during $Description" }
        try {
            $result = & $Check
            if ($result) { return $result }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            # Vue can replace the control while the tree is being read.
        }
        Start-Sleep -Milliseconds 120
    } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
    throw "Native UI timeout during $Description"
}
function Find-Control([string]$Name, [string]$Kind) {
    $byName = [System.Windows.Automation.PropertyCondition]::new($ui::NameProperty, $Name)
    $byType = [System.Windows.Automation.PropertyCondition]::new($ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::$Kind)
    $window.FindFirst($descendants, [System.Windows.Automation.AndCondition]::new($byName, $byType))
}
function Get-Control([string]$Name, [string]$Kind) {
    Wait-Check "$Name $Kind" {
        $element = Find-Control $Name $Kind
        if ($element -and $element.Current.IsEnabled) { $element }
    }
}
function Invoke-Button([string]$Name) {
    (Get-Control $Name Button).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Set-Field([string]$Name, [string]$Kind, [string]$Value) {
    $element = Get-Control $Name $Kind
    $element.GetCurrentPattern($valuePattern).SetValue($Value)
}
function Write-FocusEvidence([string]$Phase) {
    # The WebView host Pane and a nested HTML control can both report focus.
    # Only emit known labels from this window, never user-entered text.
    $globalFocus = $ui::FocusedElement
    $condition = [System.Windows.Automation.PropertyCondition]::new($ui::HasKeyboardFocusProperty, $true)
    $focused = foreach ($element in $window.FindAll($descendants, $condition)) {
        $kind = $element.Current.ControlType.ProgrammaticName
        $same = $globalFocus -and [System.Windows.Automation.Automation]::Compare($element, $globalFocus)
        "$kind(global=$same)"
    }
    $field = Find-Control 'Address and prefix' Edit
    $calculate = Find-Control 'Calculate' Button
    $textType = [System.Windows.Automation.PropertyCondition]::new($ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    $event = $window.FindAll($descendants, $textType) |
        ForEach-Object { $_.Current.Name } |
        Where-Object { $_ -match '^(CIDR:[0-9]+:[a-z]+|Keys:[a-z]+:[a-z-]+:[a-z-]+)$' }
    Write-Host "$Phase app=$handle foreground=$([KeyboardProbe]::GetForegroundWindow()) nativeFocus=$([KeyboardProbe]::FocusWindow()) ownsFocus=$([KeyboardProbe]::OwnsFocus($handle)) UIA=$($focused -join ',') input=$($field.Current.HasKeyboardFocus) calculate=$($calculate.Current.HasKeyboardFocus) trace=$($event -join ' ') $([KeyboardProbe]::FocusDetails($handle))"
}

function Wait-KeyboardTrace([string]$Expected) {
    Wait-Check "WebView focus events $Expected" { Find-Control $Expected Text } | Out-Null
    Write-Host "WebView event sequence verified $Expected"
}

function Send-TestKey([string]$Key) {
    [KeyboardProbe]::Press($handle, $Key, $Route)
    Write-Host "$Route $Key queued down/up"
}

function Test-Cidr {
    Add-Type -Path (Join-Path $PSScriptRoot 'KeyboardProbe.cs')
    $handle = $app.MainWindowHandle
    Write-Host "Keyboard session=$($app.SessionId) interactive=$([Environment]::UserInteractive)"
    Write-Host "$([KeyboardProbe]::Desktops()) route=$Route"
    if ($Route -notin 'SendInput','Window') { throw 'Missing native keyboard route' }
    Write-FocusEvidence 'Initial'
    try {
        if ([KeyboardProbe]::GetForegroundWindow() -ne $handle) {
            Write-Host "Requested foreground=$([KeyboardProbe]::SetForegroundWindow($handle))"
        }
        Wait-KeyboardTrace 'CIDR:0:ready'
        Invoke-Button 'CIDR'
        $round = 0
        foreach ($value in 'bad','192.0.2.1/31') {
            $field = Get-Control 'Address and prefix' Edit
            $field.GetCurrentPattern($valuePattern).SetValue($value)
            $field.SetFocus()
            Wait-Check 'foreground app and focused address input' {
                [KeyboardProbe]::OwnsFocus($handle) -and (Find-Control 'Address and prefix' Edit).Current.HasKeyboardFocus
            } | Out-Null
            if ($round -eq 0) {
                Wait-Check 'WebView document and active input focus' { Find-Control 'Keys:input:none:none' Text } | Out-Null
            }
            $round++
            Write-FocusEvidence 'Before Tab'
            Send-TestKey 'Tab'
            # This marker requires trusted Tab on the focused input followed by
            # focusin on the active Calculate button. Enter on the field cannot pass.
            Wait-KeyboardTrace "CIDR:${round}:button"
            Wait-Check 'address input lost focus after Tab' {
                $inputField = Find-Control 'Address and prefix' Edit
                $inputField -and !$inputField.Current.HasKeyboardFocus
            } | Out-Null
            Write-FocusEvidence 'After Tab'
            $button = Get-Control 'Calculate' Button
            if (!$button.Current.IsKeyboardFocusable) { throw 'Calculate is not keyboard focusable' }
            Send-TestKey 'Enter'
            if ($value -eq 'bad') {
                Wait-KeyboardTrace "CIDR:${round}:error"
                Get-Control 'Enter a valid IPv4 or IPv6 prefix, e.g. 192.0.2.1/24' Text | Out-Null
                Wait-Check 'invalid input focus' { (Find-Control 'Address and prefix' Edit).Current.HasKeyboardFocus } | Out-Null
            } else {
                Wait-KeyboardTrace "CIDR:${round}:result"
                Wait-Check 'focused CIDR result' {
                    $status = $window.FindFirst($descendants, [System.Windows.Automation.PropertyCondition]::new($ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::StatusBar))
                    if ($status -and $status.Current.HasKeyboardFocus) {
                        $text = $status.FindFirst($descendants, [System.Windows.Automation.PropertyCondition]::new($ui::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text))
                        $text -and $text.Current.Name.Contains('192.0.2.0')
                    }
                } | Out-Null
            }
            Write-FocusEvidence "After Enter ($value)"
        }
    } catch {
        Write-FocusEvidence 'Keyboard failure'
        throw
    }
    Write-Output 'Native UIA: Tab and Enter, CIDR error text, input and result focus passed. No speech verification.'
}
function Test-History([int]$Count) {
    Wait-Check "$Count history rows with HTTP 201" {
        $cell = Find-Control '201' DataItem
        if ($cell) {
            $table = $cell.GetCurrentPattern([System.Windows.Automation.GridItemPattern]::Pattern).Current.ContainingGrid
            $table.GetCurrentPattern([System.Windows.Automation.GridPattern]::Pattern).Current.RowCount -eq ($Count + 1)
        }
    } | Out-Null
    Write-Output "Native UIA: $Count history rows including seeded HTTP 201"
}
function Test-Alerts {
    $toggle = (Get-Control 'Notify me' CheckBox).GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    $toggle.Toggle()
    Wait-Check 'notification opt-in' { $toggle.Current.ToggleState -eq 'On' } | Out-Null
    $outFile = Join-Path $env:RUNNER_TEMP 'ntk-toast-observation.log'
    $observer = Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile','-File','scripts/observe_toasts.ps1' -WindowStyle Hidden -PassThru -RedirectStandardOutput $outFile
    $errors = [Collections.Generic.List[string]]::new()
    try {
        Invoke-Button 'Start monitoring'
        foreach ($text in 'Service check failed','Service recovered') {
            $result = Wait-Check $text {
                if (Find-Control $text Text) { return 'submission accepted' }
                if (Find-Control "$text · Notification failed" Text) { return 'submission failed' }
            }
            Write-Output "Native UIA: $text shown in app, $result"
        }
    } catch { $errors.Add($_.Exception.Message) }
    try {
        Invoke-Button 'Stop monitoring'
        Get-Control 'Start monitoring' Button | Out-Null
    } catch { $errors.Add($_.Exception.Message) }
    try { Test-History 4 } catch { $errors.Add($_.Exception.Message) }
    if ($observer.WaitForExit(30000) -and $observer.ExitCode -eq 0) {
        Get-Content -LiteralPath $outFile
    } else { Write-Warning 'Shell toast observation unavailable' }
    if ($errors.Count) { throw ($errors -join ', ') }
}

$window = Wait-Check 'installed app window' {
    $app.Refresh()
    if ($app.MainWindowHandle -ne 0) { $ui::FromHandle($app.MainWindowHandle) }
} 30
$english = $Stage -ne 'previous'
if ($english) {
    $language = Wait-Check 'language choice' { (Find-Control 'English' Button) ?? (Find-Control '繁體中文' Button) }
    if ($language.Current.Name -eq 'English') { Invoke-Button 'English' }
    $tabs = 'Diagnose','Ping','Local','Check service','CIDR','DNS & trace','Monitor','Tools'
} else {
    $tabs = '一鍵診斷','持續 Ping','本機資訊','服務檢查','CIDR','DNS 與路徑','服務監控','開發工具'
}
foreach ($tab in $tabs) { Get-Control $tab Button | Out-Null }
Write-Output "$Stage native UIA: installed window with eight tools"
if ($Stage -eq 'keyboard') { Test-Cidr; return }
Invoke-Button $tabs[6]
if (!$english) {
    Set-Field '服務根網址或主機' Edit $target
    Set-Field '間隔（秒）' Spinner '5'
    Invoke-Button '儲存收藏'
}
$label = $english ? 'Favorites' : '已收藏服務'
Wait-Check 'loopback favorite' {
    $combo = Find-Control $label ComboBox
    $combo -and $combo.GetCurrentPattern($valuePattern).Current.Value.Split(' · ').Contains($target)
} | Out-Null
Write-Output "$Stage native UIA: loopback favorite visible"
if ($Stage -eq 'upgrade') {
    $historyFailure = $null
    try { Test-History 1 } catch {
        $historyFailure = $_
        Write-Warning "Initial history check failed: $_"
    }
    Test-Alerts
    if ($historyFailure) { throw $historyFailure }
} elseif ($Stage -eq 'reinstall') { Test-History 4 }
