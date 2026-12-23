# Runs the installer against files in a disposable folder; every privileged operation is a stand-in.
# No service, scheduled task or network request is made.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$installer = Join-Path $PSScriptRoot 'tahtapilot-windows.ps1'
$source = [IO.File]::ReadAllText($installer)
$tokens = $null
$parseErrors = $null
$ast = [Management.Automation.Language.Parser]::ParseInput($source, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
$admin = $ast.Find({ param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Yonetici-Mi' }, $true)
# Only the administrator probe is replaced in the fixture copy; service/task/network commands are mocked below.
$fixtureSource = $source.Remove($admin.Extent.StartOffset, $admin.Extent.EndOffset - $admin.Extent.StartOffset).Insert($admin.Extent.StartOffset, 'function Yonetici-Mi { return $true }')

function Assert-That([bool]$Condition, [string]$Message) {
  if (-not $Condition) { throw $Message }
}

function Invoke-Case([string]$Name) {
  $tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
  $root = Join-Path $tempBase ('tahtapilot-w11-' + [Guid]::NewGuid().ToString('N'))
  $saved = @{}
  foreach ($key in 'ProgramFiles', 'ProgramData', 'TEMP') { $saved[$key] = [Environment]::GetEnvironmentVariable($key) }
  $global:tpW11FixtureState = @{
    Status = if ($Name -eq 'current-running') { 'Running' } else { 'Stopped' }
    Starts = 0; Stops = 0; Tasks = @(); Sleeps = @()
    Unhealthy = $Name.StartsWith('rollback')
    DenyMarker = $Name -eq 'rollback-denied'
    Winget = $Name.StartsWith('winget-')
    Root = $root
  }
  try {
    $env:ProgramFiles = Join-Path $root 'program'
    $env:ProgramData = Join-Path $root 'data'
    $env:TEMP = Join-Path $root 'temp'
    $program = Join-Path $env:ProgramFiles 'TahtaPilot'
    $data = Join-Path $env:ProgramData 'TahtaPilot'
    New-Item -ItemType Directory -Force -Path $program, $data, $env:TEMP | Out-Null
    if ($Name -eq 'apply-existing-settings') { [IO.File]::WriteAllText((Join-Path $data 'board.env'), 'TP_BOARD_NAME=preserve me') }
    $installed = Join-Path $program 'tahtapilotd.exe'
    $new = Join-Path $root 'release.exe'
    [IO.File]::WriteAllText($installed, 'old program')
    [IO.File]::WriteAllText($new, $(if ($Name.StartsWith('current-')) { 'old program' } else { 'new program' }))
    $fixture = Join-Path $root 'installer.ps1'
    [IO.File]::WriteAllText($fixture, $fixtureSource, (New-Object Text.UTF8Encoding($true)))
    $global:tpW11FixtureState.ExeHash = (Get-FileHash -LiteralPath $new -Algorithm SHA256).Hash.ToLowerInvariant()
    $global:tpW11FixtureState.ScriptHash = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash.ToLowerInvariant()

    function Add-Content {
      [CmdletBinding()]
      param([string]$LiteralPath, [object]$Value, [string]$Encoding)
      if ((Split-Path -Leaf $LiteralPath) -eq 'guncelle.log' -or
          ($global:tpW11FixtureState.DenyMarker -and (Split-Path -Leaf $LiteralPath) -eq 'guncelle-kotu.txt')) {
        throw [UnauthorizedAccessException]::new('fixture denies this append')
      }
      Microsoft.PowerShell.Management\Add-Content -LiteralPath $LiteralPath -Value $Value -Encoding UTF8
    }
    function Get-Service {
      param($Name, $ErrorAction)
      $service = [pscustomobject]@{ Status = $global:tpW11FixtureState.Status }
      $service | Add-Member ScriptMethod WaitForStatus { param($status, $limit) }
      return $service
    }
    function Start-Service { param($Name, $ErrorAction) $global:tpW11FixtureState.Starts++; $global:tpW11FixtureState.Status = 'Running' }
    function Stop-Service { param($Name, [switch]$Force) $global:tpW11FixtureState.Stops++; $global:tpW11FixtureState.Status = 'Stopped' }
    function Get-Process {
      param($Name, $ErrorAction)
      if ($Name -eq 'winget') {
        if ($global:tpW11FixtureState.Winget) { [pscustomobject]@{ Name = 'winget' } }
        return
      }
      if (-not $global:tpW11FixtureState.Unhealthy) { [pscustomobject]@{ StartTime = (Get-Date).AddSeconds(-50) } }
    }
    function Start-Sleep { param($Seconds) $global:tpW11FixtureState.Sleeps += $Seconds }
    function Get-ScheduledTask { param($TaskName, $ErrorAction) return $null }
    function Unregister-ScheduledTask { param($TaskName, [switch]$Confirm, $ErrorAction) }
    function New-ScheduledTaskAction { param($Execute, $Argument) [pscustomobject]@{ Execute = $Execute; Argument = $Argument } }
    function New-ScheduledTaskTrigger {
      param([switch]$Once, $At, $RepetitionInterval, $RepetitionDuration)
      [pscustomobject]@{ Interval = $RepetitionInterval; Duration = $RepetitionDuration }
    }
    function New-ScheduledTaskPrincipal { param($UserId, $LogonType, $RunLevel) [pscustomobject]@{ UserId = $UserId; LogonType = $LogonType; RunLevel = $RunLevel } }
    function New-ScheduledTaskSettingsSet {
      param([switch]$StartWhenAvailable, [switch]$AllowStartIfOnBatteries, [switch]$DontStopIfGoingOnBatteries, $ExecutionTimeLimit)
      [pscustomobject]@{ StartWhenAvailable = $StartWhenAvailable; Limit = $ExecutionTimeLimit }
    }
    function Register-ScheduledTask {
      param($TaskName, $Action, $Trigger, $Principal, $Settings)
      $global:tpW11FixtureState.Tasks += [pscustomobject]@{ Name = $TaskName; Action = $Action; Trigger = $Trigger; Principal = $Principal; Settings = $Settings }
    }
    function Start-ScheduledTask { param($TaskName) $global:tpW11FixtureState.StartedTask = $TaskName }
    function Invoke-RestMethod {
      param([switch]$UseBasicParsing, [string]$Uri, $Headers)
      if ($Uri.Contains('releases?')) {
        return @([pscustomobject]@{ draft = $false; prerelease = $false; tag_name = 'v0.48.999'; assets = @(
          [pscustomobject]@{ name = 'tahtapilot-windows_x64.exe'; browser_download_url = 'https://fixture.invalid/exe' },
          [pscustomobject]@{ name = 'tahtapilot-windows_x64.exe.sha256'; browser_download_url = 'https://fixture.invalid/exe-hash' },
          [pscustomobject]@{ name = 'tahtapilot-windows.ps1'; browser_download_url = 'https://fixture.invalid/script' },
          [pscustomobject]@{ name = 'tahtapilot-windows.ps1.sha256'; browser_download_url = 'https://fixture.invalid/script-hash' }
        ) })
      }
      if ($Uri.EndsWith('/exe-hash')) {
        if ($Name -eq 'bad-hash') { return ('0' * 64) }
        return $global:tpW11FixtureState.ExeHash
      }
      if ($Uri.EndsWith('/script-hash')) { return $global:tpW11FixtureState.ScriptHash }
      throw "Unexpected request: $Uri"
    }
    function Invoke-WebRequest {
      param([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile)
      $from = if ($Uri.EndsWith('/exe')) { Join-Path $global:tpW11FixtureState.Root 'release.exe' } elseif ($Uri.EndsWith('/script')) { Join-Path $global:tpW11FixtureState.Root 'installer.ps1' } else { throw "Unexpected download: $Uri" }
      Copy-Item -LiteralPath $from -Destination $OutFile -Force
    }

    if ($Name -eq 'endpoint-list') {
      $assignment = $ast.EndBlock.Statements | Where-Object { $_.Extent.Text.StartsWith('$SunucuAdresleri =') }
      Invoke-Expression $assignment.Extent.Text
      $pardus = Get-Content -LiteralPath (Join-Path $PSScriptRoot '..\debian\board.env.example') | Where-Object { $_.StartsWith('TP_SERVER_URLS=') }
      Assert-That ($SunucuAdresleri -eq $pardus.Substring('TP_SERVER_URLS='.Length) -and $SunucuAdresleri.Split(',').Count -eq 3) 'Windows must carry the same three ordered endpoint alternatives as Pardus'
    } elseif ($Name -eq 'install-log') {
      $Kur = $true
      foreach ($statement in $ast.EndBlock.Statements) {
        if ($statement -is [Management.Automation.Language.AssignmentStatementAst] -or $statement -is [Management.Automation.Language.FunctionDefinitionAst]) {
          Invoke-Expression $statement.Extent.Text
        }
      }
      Yaz 'fixture installation'
      Assert-That (Test-Path -LiteralPath (Join-Path $env:TEMP 'tahtapilot-kur.log')) 'Installation must log to TEMP before the service secures its folder'
      Assert-That (-not (Test-Path -LiteralPath (Join-Path $data 'guncelle.log'))) 'Installation must not create the state log before service installation'
    } elseif ($Name.StartsWith('winget-')) {
      # A program is being installed: neither the check nor the replacement may stop the service.
      if ($Name -eq 'winget-check') { & $fixture -Guncelle } else { & $fixture -Uygula -Yeni $new }
      Assert-That ([IO.File]::ReadAllText($installed) -eq 'old program' -and $global:tpW11FixtureState.Stops -eq 0 -and $global:tpW11FixtureState.Tasks.Count -eq 0) 'An installation must not be cut by an update'
      Assert-That (-not (Test-Path -LiteralPath (Join-Path $data 'guncelle-kotu.txt'))) 'A postponed update must not be remembered as bad'
    } elseif ($Name.StartsWith('apply-') -or $Name.StartsWith('rollback')) {
      & $fixture -Uygula -Yeni $new
      $expected = if ($Name.StartsWith('apply-')) { 'new program' } else { 'old program' }
      Assert-That ([IO.File]::ReadAllText($installed) -eq $expected) 'Update/rollback left the wrong executable'
      Assert-That ($global:tpW11FixtureState.Status -eq 'Running') 'Service must be restarted'
      if ($Name.StartsWith('apply-')) {
        Assert-That ($global:tpW11FixtureState.Sleeps -contains 45) 'The health window must remain 45 seconds'
        Assert-That (Test-Path -LiteralPath (Join-Path $data 'board.env')) 'Update must recreate missing connection settings before starting the service'
        $settings = [IO.File]::ReadAllText((Join-Path $data 'board.env'))
        if ($Name -eq 'apply-existing-settings') {
          Assert-That ($settings -eq 'TP_BOARD_NAME=preserve me') 'Existing settings must be kept byte for byte'
        } else {
          Assert-That ($settings.Contains('TP_SERVER_URLS=https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev,https://tahtapilot-edge.fly.dev')) 'Repaired settings must carry every endpoint in priority order'
        }
        Assert-That ((Get-FileHash -LiteralPath (Join-Path $program 'tahtapilot-windows.ps1')).Hash -eq (Get-FileHash -LiteralPath $fixture).Hash) 'Installed script must be refreshed'
        $task = $global:tpW11FixtureState.Tasks | Where-Object Name -eq 'TahtaPilotOtomatikGuncelleme'
        Assert-That ($task.Trigger.Interval.TotalHours -eq 6 -and $task.Principal.UserId -eq 'S-1-5-18' -and $task.Principal.RunLevel -eq 'Highest' -and $task.Settings.StartWhenAvailable) 'Automatic update task must stay six-hourly SYSTEM and catch up after sleep'
      } else {
        Assert-That ($global:tpW11FixtureState.Starts -eq 2 -and $global:tpW11FixtureState.Stops -eq 1) 'Rollback must stop the new service and restart the old one'
        if ($Name -eq 'rollback-recorded') {
          Assert-That ((Get-Content -LiteralPath (Join-Path $data 'guncelle-kotu.txt')) -contains $global:tpW11FixtureState.ExeHash) 'Failed hash must be remembered when writable'
        }
      }
    } else {
      $failed = $false
      try { & $fixture -Guncelle -Deneme:($Name -eq 'current-dry-run') } catch { $failed = $true; if ($Name -ne 'bad-hash' -or -not $_.Exception.Message.Contains('Ozet uyusmuyor')) { throw } }
      if ($Name -eq 'bad-hash') {
        Assert-That $failed 'Bad checksum must be refused'
        Assert-That ([IO.File]::ReadAllText($installed) -eq 'old program' -and $global:tpW11FixtureState.Starts -eq 0 -and $global:tpW11FixtureState.Tasks.Count -eq 0) 'Bad checksum must not change or start anything'
      } elseif ($Name.StartsWith('current-')) {
        $expectedStarts = if ($Name -eq 'current-stopped') { 1 } else { 0 }
        Assert-That ($global:tpW11FixtureState.Starts -eq $expectedStarts) 'Current program must start a stopped service, but leave a running one alone'
        if ($Name -eq 'current-stopped') {
          Assert-That (Test-Path -LiteralPath (Join-Path $data 'board.env')) 'Restart must recreate missing connection settings'
        }
        if ($Name -eq 'current-dry-run') {
          Assert-That ($global:tpW11FixtureState.Tasks.Count -eq 0 -and -not (Test-Path -LiteralPath (Join-Path $data 'board.env'))) 'Dry run must not repair settings or register tasks'
        } else {
          Assert-That ((Get-FileHash -LiteralPath (Join-Path $program 'tahtapilot-windows.ps1')).Hash -eq (Get-FileHash -LiteralPath $fixture).Hash) 'Current program must still refresh the script'
        }
      } else {
        $task = $global:tpW11FixtureState.Tasks | Where-Object Name -eq 'TahtaPilotGuncelle'
        Assert-That ($task.Principal.UserId -eq 'S-1-5-18' -and $task.Action.Argument.Contains('-Uygula') -and $global:tpW11FixtureState.StartedTask -eq 'TahtaPilotGuncelle') 'Replacement must run in its own SYSTEM task'
        Assert-That ($global:tpW11FixtureState.Starts -eq 0 -and [IO.File]::ReadAllText($installed) -eq 'old program') 'Preparation must not replace or start the service itself'
      }
    }
  } finally {
    foreach ($key in $saved.Keys) { [Environment]::SetEnvironmentVariable($key, $saved[$key]) }
    $resolved = [IO.Path]::GetFullPath($root)
    if (-not $resolved.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -or (Split-Path -Leaf $resolved) -notlike 'tahtapilot-w11-*') { throw 'Unsafe fixture cleanup path' }
    Remove-Item -LiteralPath $resolved -Recurse -Force
    Remove-Variable -Name tpW11FixtureState -Scope Global
  }
}

$failures = @()
foreach ($name in 'endpoint-list', 'install-log', 'apply-success', 'apply-existing-settings', 'rollback-denied', 'rollback-recorded', 'current-stopped', 'current-running', 'current-dry-run', 'prepare-update', 'bad-hash', 'winget-check', 'winget-apply') {
  try { Invoke-Case $name; Write-Output "PASS $name" } catch { $failures += $name; Write-Output "FAIL ${name}: $($_.Exception.Message)" }
}
if ($failures.Count) { throw "$($failures.Count) installer tests failed: $($failures -join ', ')" }
Write-Output '13 installer tests passed.'

