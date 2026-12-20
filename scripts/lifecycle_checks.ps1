# Only call after the upgrade installer has succeeded. Keep all evidence
# available when an independent check fails, then fail the enclosing job.
function Test-UpgradedInstallation {
    $failures = [Collections.Generic.List[string]]::new()
    function Invoke-Assessment([string]$Name, [scriptblock]$Action) {
        try {
            & $Action
            Write-Host "PASS $Name"
        } catch {
            $failures.Add($Name)
            Write-Warning "FAIL $Name - $($_.Exception.Message)"
        }
    }

    Invoke-Assessment 'upgrade data retention' {
        if ((Get-FileHash -LiteralPath $db).Hash -ne $before) { throw 'Upgrade changed SQLite data' }
        Write-Output 'Upgrade preserved SQLite byte for byte'
    }
    Invoke-Assessment 'upgraded history and notifications' { Test-Desktop 'upgrade' }
    # Compare the input desktop now, after the long build and installer runs.
    # A fresh app and in-memory database per route prevent stale focus/trace state.
    Invoke-Assessment 'native keyboard control' { Test-KeyboardControl }
    foreach ($route in 'SendInput','Window') {
        Invoke-Assessment "CIDR keyboard $route" { Test-Desktop 'keyboard' $route }
    }

    $after = $null
    try { $after = (Get-FileHash -LiteralPath $db).Hash }
    catch {
        Write-Warning 'Missing database before default removal'
        $failures.Add('pre-removal database')
    }
    Invoke-Assessment 'default removal' { Remove-Candidate }
    Invoke-Assessment 'default removal data retention' {
        if (!$after -or (Get-FileHash -LiteralPath $db).Hash -ne $after) { throw 'Default uninstall changed SQLite data' }
        Write-Output 'Default removal retained SQLite byte for byte'
    }
    # Do not mistake a failed removal followed by repair for a reinstall.
    if ((Test-Path -LiteralPath $app) -or (Test-Path -LiteralPath $entry)) {
        $failures.Add('reinstall blocked by remaining installation')
    } else {
        Invoke-Assessment 'reinstall' { Install-Candidate $new $version }
        if (!$failures.Contains('reinstall')) {
            Invoke-Assessment 'reinstalled history' { Test-Desktop 'reinstall' }
            Invoke-Assessment 'explicit removal and residuals' { Remove-Candidate -Purge }
        }
    }
    if ($failures.Count) { throw "Failed checks: $($failures -join ', ')" }
}
