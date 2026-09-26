param(
    [string]$Version = "0.1.0",
    [switch]$SkipPrepare
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Push-Location $root
try {
    if (-not $SkipPrepare) {
        & (Join-Path $PSScriptRoot "prepare-linux-release.ps1") -Version $Version
    }

    docker info *> $null
    if ($LASTEXITCODE -ne 0) {
        throw "Docker Desktop çalışmıyor."
    }

    docker run --rm `
        --mount "type=bind,source=$root,target=/work" `
        debian:12-slim `
        sh /work/scripts/package-staging-in-docker.sh $Version

    if ($LASTEXITCODE -ne 0) {
        throw "Debian paket üretimi başarısız oldu."
    }

    $deb = Join-Path $root "artifacts\tahtapilot_${Version}_amd64.deb"
    if (-not (Test-Path $deb)) {
        throw "Beklenen .deb bulunamadı: $deb"
    }

    Get-Item $deb | Select-Object FullName, Length, LastWriteTime
}
finally {
    Pop-Location
}

