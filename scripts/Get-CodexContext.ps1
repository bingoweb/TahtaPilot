# Prints the context an implementing agent needs for one card (AGENTS.md TOKEN ECONOMY).
# talvora_agent_brief runs this script as the signed-in user; Codex may run it directly:
#   pwsh -NoProfile -File scripts/Get-CodexContext.ps1 [-Card 1.4]
# The brief is capped at 60 000 characters and cut from the END, so the most
# important parts come first (D84): card, open proposals, pending queue
# additions, then a compact STATUS (finished [x] and dropped [–] lines and the user's queue are left out).
param([string]$Card)

$ErrorActionPreference = 'Stop'
# Talvora reads stdout as UTF-8; the console default code page would mangle Turkish text.
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$OutputEncoding = [Text.UTF8Encoding]::new($false)
$root = Split-Path -Parent $PSScriptRoot

function Read-Lines([string]$relative) {
    $path = Join-Path $root $relative
    if (-not (Test-Path -LiteralPath $path)) { return @() }
    return [IO.File]::ReadAllLines($path, [Text.Encoding]::UTF8)
}

# Lines from the first line matching $start up to (not including) the next line matching $stop.
function Get-Block([string[]]$lines, [string]$start, [string]$stop) {
    $out = New-Object System.Collections.Generic.List[string]
    $inside = $false
    foreach ($line in $lines) {
        if ($inside -and $line -match $stop) { break }
        if (-not $inside -and $line -match $start) { $inside = $true }
        if ($inside) { $out.Add($line) }
    }
    return $out
}

$status = Read-Lines 'docs/STATUS.md'
$head = New-Object System.Collections.Generic.List[string]
$done = 0
$users = $false
foreach ($line in $status) {
    if ($line -match '^## Günlük') { break }
    if ($line -match '^## ') {
        $users = $line -match '^## Kullanıcı kuyruğu'
        if ($users) { $head.Add($line); $head.Add('(not needed for a card; read it in docs/STATUS.md when the agent queue is empty)'); continue }
    }
    if ($users) { continue }
    if ($line -match '^- \[(x|\u2013)\] ') { $done++; continue }
    $head.Add($line)
}
$newestLog = Get-Block $status '^### ' '^(### |## )'

if (-not $Card) {
    $current = $status | Where-Object { $_ -match '^\- \*\*Devam eden:\*\* (?!\(yok\))(.+)$' } | Select-Object -First 1
    if ($current -and $current -match '\*\*Devam eden:\*\* \**([0-9A-Za-z.\-]+)') { $Card = $Matches[1] }
}
if (-not $Card) {
    $next = $status | Where-Object { $_ -match '^\- \[ \] \*\*([0-9A-Za-z.\-]+)\*\*' } | Select-Object -First 1
    if ($next -and $next -match '^\- \[ \] \*\*([0-9A-Za-z.\-]+)\*\*') { $Card = $Matches[1] }
}

$roadmap = Read-Lines 'docs/ROADMAP.md'
$cardText = @()
if ($Card) {
    $escaped = [Regex]::Escape($Card)
    $cardText = Get-Block $roadmap "^### (Adım $escaped |Step $escaped |.*— $escaped[: ])" '^(### |## |---)'
}

$proposals = Get-Block (Read-Lines 'docs/PROPOSALS.md') '^## Açık' '^## '
$additions = Get-Block (Read-Lines 'docs/QUEUE-ADDITIONS.md') '^## Bekleyen' '^## '

Write-Output ("===== current card: {0} (docs/ROADMAP.md) =====" -f ($(if ($Card) { $Card } else { '(none — queue empty)' })))
if ($Card -and $cardText.Count -eq 0) { Write-Output "Card section not found in docs/ROADMAP.md: write a proposal (AGENTS.md rule 7)." }
$cardText | ForEach-Object { Write-Output $_ }
Write-Output '===== docs/PROPOSALS.md — open ====='
$proposals | ForEach-Object { Write-Output $_ }
Write-Output '===== docs/QUEUE-ADDITIONS.md — pending ====='
$additions | ForEach-Object { Write-Output $_ }
Write-Output ("===== docs/STATUS.md (up to Günlük; {0} finished or dropped lines omitted) =====" -f $done)
$head | ForEach-Object { Write-Output $_ }
Write-Output '===== newest Günlük entry ====='
$newestLog | ForEach-Object { Write-Output $_ }
exit 0
