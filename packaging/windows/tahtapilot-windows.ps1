<#
  TahtaPilot Windows tahta hizmeti: kurulum, uzaktan guncelleme, kaldirma.

  Kurulum (yonetici PowerShell'inde):
    powershell -ExecutionPolicy Bypass -File .\tahtapilot-windows.ps1 -Kur -Ad "Sinif 5-A"

  Uzaktan guncelleme (bilgisayardaki tp-lab ile, tahtanin kendi hizmetinden):
    tp-lab root <tahta> "& 'C:\Program Files\TahtaPilot\tahtapilot-windows.ps1' -Guncelle"
  Beklenen ozeti (sha256) komutla vermek, GitHub'a degil bilgisayara guvenmek demektir:
    ... -Guncelle -Surum 0.48.11 -Sha256 <64 haneli ozet>

  Deneme (hicbir sey degismez, yalniz indirir ve dogrular):
    ... -Guncelle -Deneme
#>
[CmdletBinding()]
param(
  [switch]$Kur,
  [switch]$Guncelle,
  [switch]$Kaldir,
  [switch]$Uygula,
  [switch]$Deneme,
  [string]$Surum = '',
  [string]$Sha256 = '',
  [string]$Ad = '',
  [string]$Sunucu = '',
  [string]$Yeni = ''
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Depo = 'bingoweb/tahtapilot-releases'
$VarlikAdi = 'tahtapilot-windows_x64.exe'
$Hizmet = 'TahtaPilot'
$Klasor = Join-Path $env:ProgramFiles 'TahtaPilot'
$Exe = Join-Path $Klasor 'tahtapilotd.exe'
$Betik = Join-Path $Klasor 'tahtapilot-windows.ps1'
$Veri = Join-Path $env:ProgramData 'TahtaPilot'
$Is = Join-Path $Veri 'guncelle'
$Gunluk = Join-Path $Veri 'guncelle.log'
$SunucuAdresleri = 'https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev,https://tahtapilot-edge.fly.dev'
$SunucuAnahtari = 'O6d-XVF9RVqmG-Uro1eOxQRCIJSUipuqMCsTUjHZjjs'

function Yaz([string]$Metin) {
  $satir = '{0:yyyy-MM-dd HH:mm:ss} {1}' -f (Get-Date), $Metin
  Write-Output $satir
  if (Test-Path $Veri) { Add-Content -LiteralPath $Gunluk -Value $satir -Encoding UTF8 }
}

function Yonetici-Mi {
  $kimlik = [Security.Principal.WindowsIdentity]::GetCurrent()
  ([Security.Principal.WindowsPrincipal]$kimlik).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Surum-Bul {
  # Windows paketini tasiyan ilk (en yeni) surumu bulur; Pardus'a ozel surumlerde paket olmayabilir.
  $liste = Invoke-RestMethod -UseBasicParsing -Uri "https://api.github.com/repos/$Depo/releases?per_page=30" -Headers @{ 'User-Agent' = 'tahtapilot-windows' }
  foreach ($s in $liste) {
    if ($s.draft -or $s.prerelease) { continue }
    $etiket = $s.tag_name.TrimStart('v')
    if ($Surum -and $etiket -ne $Surum) { continue }
    $exeVarligi = $s.assets | Where-Object { $_.name -eq $VarlikAdi } | Select-Object -First 1
    $ozetVarligi = $s.assets | Where-Object { $_.name -eq "$VarlikAdi.sha256" } | Select-Object -First 1
    if ($exeVarligi -and $ozetVarligi) {
      return [pscustomobject]@{ Surum = $etiket; Exe = $exeVarligi.browser_download_url; Ozet = $ozetVarligi.browser_download_url }
    }
  }
  throw 'Windows paketi olan bir surum bulunamadi.'
}

function Indir-Dogrula([string]$Klasoru) {
  # Paketi indirir, sha256 ozetini dogrular, dosya yolunu dondurur.
  $surum = Surum-Bul
  New-Item -ItemType Directory -Force -Path $Klasoru | Out-Null
  $dosya = Join-Path $Klasoru "tahtapilotd-$($surum.Surum).exe"
  Yaz "Surum $($surum.Surum) indiriliyor."
  Invoke-WebRequest -UseBasicParsing -Uri $surum.Exe -OutFile $dosya
  $beklenen = $Sha256
  if (-not $beklenen) {
    $beklenen = (Invoke-RestMethod -UseBasicParsing -Uri $surum.Ozet).ToString().Trim().Split(' ')[0]
  }
  $beklenen = $beklenen.ToLowerInvariant()
  if ($beklenen -notmatch '^[0-9a-f]{64}$') { throw 'Beklenen ozet 64 haneli onaltilik olmali.' }
  $gercek = (Get-FileHash -Algorithm SHA256 -LiteralPath $dosya).Hash.ToLowerInvariant()
  if ($gercek -ne $beklenen) {
    Remove-Item -LiteralPath $dosya -Force
    throw "Ozet uyusmuyor: beklenen $beklenen, inen $gercek. Paket silindi."
  }
  Yaz "Ozet dogrulandi ($gercek)."
  return [pscustomobject]@{ Yol = $dosya; Surum = $surum.Surum; Ozet = $gercek }
}

function Hizmeti-Durdur {
  $h = Get-Service -Name $Hizmet -ErrorAction SilentlyContinue
  if ($h -and $h.Status -ne 'Stopped') {
    Stop-Service -Name $Hizmet -Force
    $h.WaitForStatus('Stopped', [TimeSpan]::FromSeconds(60))
  }
}

function Ortam-Dosyasi {
  New-Item -ItemType Directory -Force -Path $Veri | Out-Null
  $dosya = Join-Path $Veri 'board.env'
  if (Test-Path $dosya) { Yaz 'board.env var, korunuyor.'; return }
  $adresler = if ($Sunucu) { $Sunucu } else { $SunucuAdresleri }
  $satirlar = @(
    '# TahtaPilot Windows tahta ayarlari',
    "TP_SERVER_URLS=$adresler",
    'TP_ACTIVATION_CODE=open',
    "TP_SERVER_PUBKEY=$SunucuAnahtari"
  )
  if ($Ad) { $satirlar += "TP_BOARD_NAME=$Ad" }
  [IO.File]::WriteAllLines($dosya, $satirlar, (New-Object Text.UTF8Encoding($false)))
}

if ($Kur) {
  if (-not $Deneme -and -not (Yonetici-Mi)) {
    $arg = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Kur')
    if ($Ad) { $arg += @('-Ad', "`"$Ad`"") }
    if ($Sunucu) { $arg += @('-Sunucu', "`"$Sunucu`"") }
    if ($Surum) { $arg += @('-Surum', $Surum) }
    if ($Sha256) { $arg += @('-Sha256', $Sha256) }
    Start-Process -FilePath 'powershell.exe' -ArgumentList $arg -Verb RunAs -Wait
    exit 0
  }
  if (-not $Deneme) { New-Item -ItemType Directory -Force -Path $Veri | Out-Null }
  $paket = Indir-Dogrula (Join-Path $env:TEMP 'tahtapilot-kur')
  if ($Deneme) { Yaz 'Deneme: kurulum yapilmadi.'; exit 0 }
  Hizmeti-Durdur
  New-Item -ItemType Directory -Force -Path $Klasor | Out-Null
  Copy-Item -LiteralPath $paket.Yol -Destination $Exe -Force
  Copy-Item -LiteralPath $PSCommandPath -Destination $Betik -Force
  Ortam-Dosyasi
  & $Exe service install
  if ($LASTEXITCODE -ne 0) { throw "Hizmet kurulamadi (cikis kodu $LASTEXITCODE). $Gunluk dosyasina bakin." }
  Remove-Item -LiteralPath $paket.Yol -Force -ErrorAction SilentlyContinue
  Yaz "TahtaPilot $($paket.Surum) kuruldu. Tahta birkac dakika icinde Tahta ekraninin Yeni tahtalar bolumunde gorunur."
  exit 0
}

if ($Kaldir) {
  if (-not (Yonetici-Mi)) { throw 'Yonetici olarak calistirin.' }
  if (Test-Path $Exe) { & $Exe service uninstall }
  Yaz 'Hizmet kaldirildi; klasorler ve board.env yerinde birakildi.'
  exit 0
}

if ($Guncelle) {
  if (-not (Yonetici-Mi)) { throw 'Yonetici olarak (ya da tahtanin hizmetinden) calistirin.' }
  $paket = Indir-Dogrula $Is
  $mevcut = (Get-FileHash -Algorithm SHA256 -LiteralPath $Exe).Hash.ToLowerInvariant()
  if ($mevcut -eq $paket.Ozet) {
    Remove-Item -LiteralPath $paket.Yol -Force
    Yaz "Zaten guncel ($($paket.Surum))."
    exit 0
  }
  if ($Deneme) { Yaz "Deneme: $($paket.Surum) surumune gecilecekti; hicbir sey degismedi."; exit 0 }
  # Hizmetin kendi alt sureci hizmet durunca oldurulur: degisimi Gorev Zamanlayici'dan, hizmetin disindan yurutuyoruz.
  $kopya = Join-Path $Is 'tahtapilot-windows.ps1'
  Copy-Item -LiteralPath $PSCommandPath -Destination $kopya -Force
  $eylem = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$kopya`" -Uygula -Yeni `"$($paket.Yol)`""
  $kimlik = New-ScheduledTaskPrincipal -UserId 'S-1-5-18' -LogonType ServiceAccount -RunLevel Highest
  Unregister-ScheduledTask -TaskName 'TahtaPilotGuncelle' -Confirm:$false -ErrorAction SilentlyContinue
  Register-ScheduledTask -TaskName 'TahtaPilotGuncelle' -Action $eylem -Principal $kimlik | Out-Null
  Start-ScheduledTask -TaskName 'TahtaPilotGuncelle'
  Yaz "Guncelleme baslatildi ($($paket.Surum)); hizmet bir dakika icinde yeniden baslar, sonuc $Gunluk dosyasinda."
  exit 0
}

if ($Uygula) {
  # Gorev Zamanlayici'dan SYSTEM olarak calisir: hizmeti durdurur, exe'yi degistirir, saglik denetler, gerekirse geri alir.
  $eski = "$Exe.old"
  try {
    if (-not (Test-Path -LiteralPath $Yeni)) { throw "Yeni paket yok: $Yeni" }
    Yaz 'Hizmet durduruluyor.'
    Hizmeti-Durdur
    Copy-Item -LiteralPath $Exe -Destination $eski -Force
    Copy-Item -LiteralPath $Yeni -Destination $Exe -Force
    Copy-Item -LiteralPath $PSCommandPath -Destination $Betik -Force
    Start-Service -Name $Hizmet
    Start-Sleep -Seconds 45
    $h = Get-Service -Name $Hizmet
    $islem = Get-Process -Name 'tahtapilotd' -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -Last 1
    $saglikli = ($h.Status -eq 'Running') -and $islem -and (((Get-Date) - $islem.StartTime).TotalSeconds -ge 40)
    if (-not $saglikli) { throw 'Yeni surum 45 saniye icinde saglikli calismadi.' }
    Yaz 'Yeni surum calisiyor.'
    Remove-Item -LiteralPath $Yeni -Force -ErrorAction SilentlyContinue
  } catch {
    Yaz "Guncelleme basarisiz: $($_.Exception.Message) Eski surum geri konuyor."
    Hizmeti-Durdur
    if (Test-Path -LiteralPath $eski) { Copy-Item -LiteralPath $eski -Destination $Exe -Force }
    Start-Service -Name $Hizmet -ErrorAction SilentlyContinue
  }
  exit 0
}

Write-Output 'Kullanim: -Kur [-Ad "Sinif 5-A"] | -Guncelle [-Surum x.y.z] [-Sha256 ozet] | -Kaldir   (-Deneme yalniz indirir ve dogrular)'
