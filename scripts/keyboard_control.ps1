# Run only on an ephemeral Windows runner. No Tauri, installer or WebView needed.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:NTK_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'eton7946/NetworkToolkit') { throw 'Disposable hosted Windows runner required' }
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Path (Join-Path $PSScriptRoot 'KeyboardProbe.cs')
Write-Host "Session=$([Diagnostics.Process]::GetCurrentProcess().SessionId) $([KeyboardProbe]::Desktops())"

function Wait-Message([scriptblock]$Ready) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        [Windows.Forms.Application]::DoEvents()
        if (& $Ready) { return $true }
        Start-Sleep -Milliseconds 20
    } while ($clock.ElapsedMilliseconds -lt 2500)
    return $false
}

function Test-Route([string]$Route) {
    $form = [Windows.Forms.Form]::new()
    try {
        $form.Text = "Keyboard delivery control $Route"
        $field = [Windows.Forms.TextBox]::new()
        $button = [Windows.Forms.Button]::new()
        $button.Text = 'Calculate'
        $button.Top = 48
        $field.TabIndex = 0
        $button.TabIndex = 1
        $form.Controls.Add($field)
        $form.Controls.Add($button)
        $seen = @{ Tab = $false; Enter = $false; Activated = $false }
        $field.add_PreviewKeyDown({ if ($_.KeyCode -eq 'Tab') { $seen.Tab = $true } })
        $button.add_PreviewKeyDown({ if ($_.KeyCode -eq 'Enter') { $seen.Enter = $true } })
        $button.add_Click({ $seen.Activated = $true })
        $form.Show()
        $form.Activate()
        [void]$field.Focus()
        [void][KeyboardProbe]::SetForegroundWindow($form.Handle)
        if (!(Wait-Message { $field.Focused -and [KeyboardProbe]::OwnsFocus($form.Handle) })) {
            throw "Control lacked foreground input focus, field=$($field.Focused) form=$($form.Handle) foreground=$([KeyboardProbe]::GetForegroundWindow()) nativeFocus=$([KeyboardProbe]::FocusWindow())"
        }
        [KeyboardProbe]::Press($form.Handle, 'Tab', $Route)
        $moved = Wait-Message { $button.Focused }
        Write-Host "$Route Tab queued, received=$($seen.Tab) buttonFocused=$moved ownsFocus=$([KeyboardProbe]::OwnsFocus($form.Handle))"
        if (!$moved -or !$seen.Tab) { return $false }
        [KeyboardProbe]::Press($form.Handle, 'Enter', $Route)
        $clicked = Wait-Message { $seen.Activated }
        Write-Host "$Route Enter queued, received=$($seen.Enter) activated=$clicked"
        return $clicked -and $seen.Enter
    } finally { $form.Dispose() }
}

$verified = @()
foreach ($route in 'SendInput','Window') {
    try {
        if (Test-Route $route) { $verified += $route }
    } catch { Write-Warning "$route control failed - $_" }
}
if (!$verified.Count) { throw 'Neither route delivered both keys to the independent control' }
Write-Host "Using $($verified[0]) for the installed WebView"
"NTK_KEY_ROUTE=$($verified[0])" | Add-Content -LiteralPath $env:GITHUB_ENV
