param([Parameter(Mandatory)][ValidateRange(1,65535)][int]$MonitorPort)
# Never target a workstation, a self-hosted runner or an existing installation.
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:NTK_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'eton7946/NetworkToolkit') { throw 'Disposable hosted Windows runner required' }

$product = 'Network Toolkit'
$id = 'io.github.eton7946.networktoolkit'
$install = Join-Path $env:LOCALAPPDATA $product
$app = Join-Path $install 'ntk-desktop.exe'
$uninstaller = Join-Path $install 'uninstall.exe'
$data = Join-Path $env:LOCALAPPDATA $id
$db = Join-Path $data 'services.sqlite3'
$roaming = Join-Path $env:APPDATA $id
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$product"
$settings = "HKCU:\Software\github\$product"
$identity = "HKCU:\Software\Classes\AppUserModelId\$id"
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) "$product.lnk"
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) "$product.lnk"

function Get-Installer([string]$Root, [string]$Version) {
    $items = @(Get-ChildItem -LiteralPath "$Root/target/release/bundle/nsis" -Filter "*_$($Version)_*-setup.exe" -File)
    if ($items.Count -ne 1) { throw "Expected one $Version installer" }
    $items[0].FullName
}
function Install-Candidate([string]$Setup, [string]$Version) {
    $result = Start-Process -FilePath $Setup -ArgumentList '/S' -PassThru -Wait -WindowStyle Hidden
    if ($result.ExitCode -ne 0 -or !(Test-Path -LiteralPath $app) -or !(Test-Path -LiteralPath $uninstaller) -or
        (Get-ItemPropertyValue -LiteralPath $entry -Name DisplayVersion) -ne $Version) {
        throw "NSIS install or version registration failed for $Version"
    }
    Write-Output "Installed $Version. Start menu=$(Test-Path -LiteralPath $menu) desktop=$(Test-Path -LiteralPath $desktop) appIdentity=$(Test-Path -LiteralPath $identity)"
}
function Remove-Candidate([switch]$Purge) {
    $options = @('/S')
    if ($Purge) { $options += '/DELETEAPPDATA' }
    $result = Start-Process -FilePath $uninstaller -ArgumentList $options -Wait -PassThru -WindowStyle Hidden
    if ($result.ExitCode -ne 0) { throw 'Uninstaller failed' }
    foreach ($attempt in 1..30) {
        if (!(Test-Path -LiteralPath $uninstaller)) { break }
        Start-Sleep -Milliseconds 500
    }
    $left = [ordered]@{
        executable = Test-Path -LiteralPath $app
        installerDirectory = Test-Path -LiteralPath $install
        uninstallEntry = Test-Path -LiteralPath $entry
        menu = Test-Path -LiteralPath $menu
        desktop = Test-Path -LiteralPath $desktop
        identity = Test-Path -LiteralPath $identity
        settings = Test-Path -LiteralPath $settings
        localData = Test-Path -LiteralPath $data
        roamingData = Test-Path -LiteralPath $roaming
        database = Test-Path -LiteralPath $db
    }
    Write-Output "Residuals purge=$Purge $(ConvertTo-Json -InputObject $left -Compress)"
    if ($left.executable -or $left.installerDirectory -or $left.uninstallEntry -or $left.menu -or $left.desktop -or $left.identity) {
        throw 'Application files or registration remain'
    }
    if ($Purge -and ($left.settings -or $left.localData -or $left.roamingData)) { throw 'Purge left app data' }
}
function Test-Desktop([string]$Stage) {
    node scripts/installed_windows.mjs $Stage $MonitorPort
    if ($LASTEXITCODE) { throw "Installed UI failed at $Stage" }
}

$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$old = Get-Installer 'previous' '0.6.0'
$new = Get-Installer '.' $version
foreach ($path in $install, $entry, $settings, $data, $roaming, $menu, $desktop) {
    if (Test-Path -LiteralPath $path) { throw 'Expected clean runner profile' }
}
Install-Candidate $old '0.6.0'
Test-Desktop 'previous'
$before = (Get-FileHash -LiteralPath $db).Hash
Install-Candidate $new $version
if ((Get-FileHash -LiteralPath $db).Hash -ne $before) { throw 'Upgrade changed SQLite data' }
Write-Output 'Upgrade preserved SQLite byte for byte'
Test-Desktop 'upgrade'
$after = (Get-FileHash -LiteralPath $db).Hash
Remove-Candidate
if ((Get-FileHash -LiteralPath $db).Hash -ne $after) { throw 'Default uninstall changed SQLite data' }
Write-Output 'Default removal retained SQLite byte for byte'
Install-Candidate $new $version
Test-Desktop 'reinstall'
Remove-Candidate -Purge
