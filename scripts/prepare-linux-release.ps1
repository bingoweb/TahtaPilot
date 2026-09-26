param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$artifacts = Join-Path $root "artifacts"
$publish = Join-Path $artifacts "publish\linux-x64"
$staging = Join-Path $artifacts "staging\tahtapilot"

Remove-Item $publish -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path (Join-Path $publish "desktop"), (Join-Path $publish "gateway") | Out-Null

Push-Location $root
try {
    pnpm install --frozen-lockfile
    pnpm gateway:assets

    dotnet publish src/TahtaPilot.Desktop/TahtaPilot.Desktop.csproj `
        -c Release -r linux-x64 --self-contained true `
        -p:DebugType=None -p:DebugSymbols=false `
        -o (Join-Path $publish "desktop")

    dotnet publish src/TahtaPilot.Gateway/TahtaPilot.Gateway.csproj `
        -c Release -r linux-x64 --self-contained true `
        -p:DebugType=None -p:DebugSymbols=false `
        -o (Join-Path $publish "gateway")

    $paths = @(
        "DEBIAN",
        "opt\tahtapilot\desktop",
        "opt\tahtapilot\gateway",
        "usr\bin",
        "usr\lib\systemd\system",
        "usr\share\applications",
        "etc\xdg\autostart",
        "etc\tahtapilot",
        "usr\share\icons\hicolor\256x256\apps"
    )
    foreach ($relative in $paths) {
        New-Item -ItemType Directory -Force -Path (Join-Path $staging $relative) | Out-Null
    }

    Copy-Item (Join-Path $publish "desktop\*") (Join-Path $staging "opt\tahtapilot\desktop") -Recurse -Force
    Copy-Item (Join-Path $publish "gateway\*") (Join-Path $staging "opt\tahtapilot\gateway") -Recurse -Force

    $controlText = (Get-Content packaging/linux/control -Raw).Replace("@VERSION@", $Version).TrimEnd("`r", "`n") + "`n"
    [System.IO.File]::WriteAllText(
        (Join-Path $staging "DEBIAN\control"),
        $controlText,
        [System.Text.UTF8Encoding]::new($false))

    Copy-Item packaging/linux/postinst (Join-Path $staging "DEBIAN\postinst")
    Copy-Item packaging/linux/prerm (Join-Path $staging "DEBIAN\prerm")
    Copy-Item packaging/linux/postrm (Join-Path $staging "DEBIAN\postrm")
    Copy-Item packaging/linux/tahtapilot-launcher (Join-Path $staging "usr\bin\tahtapilot")
    Copy-Item packaging/linux/tahtapilot-gateway.service (Join-Path $staging "usr\lib\systemd\system\tahtapilot-gateway.service")
    Copy-Item packaging/linux/tahtapilot.desktop (Join-Path $staging "usr\share\applications\tahtapilot.desktop")
    Copy-Item packaging/linux/tahtapilot.desktop (Join-Path $staging "etc\xdg\autostart\tahtapilot.desktop")
    Copy-Item packaging/linux/relay.env (Join-Path $staging "etc\tahtapilot\relay.env")
    Copy-Item src/TahtaPilot.Desktop/Assets/tahtapilot-256.png (Join-Path $staging "usr\share\icons\hicolor\256x256\apps\tahtapilot.png")

    [System.IO.File]::WriteAllText(
        (Join-Path $staging "DEBIAN\conffiles"),
        "/etc/tahtapilot/relay.env`n",
        [System.Text.UTF8Encoding]::new($false))

    Write-Host "Linux staging hazır: $staging"
    Write-Host "Gerçek .deb üretimi için Linux/Pardus üzerinde: ./scripts/build-deb.sh $Version"
}
finally {
    Pop-Location
}

