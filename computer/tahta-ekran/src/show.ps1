# Runs on a Windows board as SYSTEM, through the lab: shows the board's code on its screen.
# The answer line `show.sh` gets from the Pardus board's program.
$ErrorActionPreference = 'SilentlyContinue'
$msg = Join-Path $env:SystemRoot 'System32\msg.exe'
if (-not (Test-Path -LiteralPath $msg)) {
    '{"id":1,"error":"yok"}'
    exit 0
}
& $msg * /TIME:20 'Bu tahta “Tahta ekranı” programında görünüyor. Kod: @KOD@'
if ($LASTEXITCODE -eq 0) { '{"id":1,"ok":true}' } else { '{"id":1,"error":"oturum"}' }
exit 0
