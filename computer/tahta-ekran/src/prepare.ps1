# Runs on a Windows board as SYSTEM, through the lab: lets the owner's computer in by SSH.
# The service holds the SSH server itself (nothing is installed, no port is opened); this only
# lists the computer's key and hands back the server's own key.
# The same `TP:` lines `prepare.sh` writes on a Pardus board.
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:ProgramData 'TahtaPilot'
$hostKey = Join-Path $dir 'ssh_host_ed25519_key.pub'
# A service older than this one has no server to let anyone into.
if (-not (Test-Path -LiteralPath $hostKey)) {
    'TP:eksik surum'
    exit 3
}
$key = '@KEY@'
$file = Join-Path $dir 'authorized_keys'
$known = @()
if (Test-Path -LiteralPath $file) { $known = @(Get-Content -LiteralPath $file) }
if (-not ($known | Where-Object { $_ -ceq $key -or $_.StartsWith("$key ", [StringComparison]::Ordinal) })) {
    Add-Content -LiteralPath $file -Value "$key tahta-ekrani" -Encoding ascii
}
"TP:anahtar $((Get-Content -LiteralPath $hostKey -TotalCount 1).Trim())"
exit 0
