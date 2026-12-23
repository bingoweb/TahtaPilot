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
  [switch]$Otomatik,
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
$Gunluk = if ($Kur) { Join-Path $env:TEMP 'tahtapilot-kur.log' } else { Join-Path $Veri 'guncelle.log' }
$SunucuAdresleri = 'https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev,https://tahtapilot-edge.fly.dev'
$SunucuAnahtari = 'O6d-XVF9RVqmG-Uro1eOxQRCIJSUipuqMCsTUjHZjjs'

function Yaz([string]$Metin) {
  $satir = '{0:yyyy-MM-dd HH:mm:ss} {1}' -f (Get-Date), $Metin
  Write-Host $satir
  # Gunluk yazilamazsa (izin, kilit) kurulum ya da guncelleme bu yuzden durmaz.
  try { Add-Content -LiteralPath $Gunluk -Value $satir -Encoding UTF8 -ErrorAction Stop } catch { }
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
    $betikVarligi = $s.assets | Where-Object { $_.name -eq 'tahtapilot-windows.ps1' } | Select-Object -First 1
    $betikOzeti = $s.assets | Where-Object { $_.name -eq 'tahtapilot-windows.ps1.sha256' } | Select-Object -First 1
    if ($exeVarligi -and $ozetVarligi) {
      return [pscustomobject]@{
        Surum = $etiket; Exe = $exeVarligi.browser_download_url; Ozet = $ozetVarligi.browser_download_url
        Betik = if ($betikVarligi -and $betikOzeti) { $betikVarligi.browser_download_url } else { '' }
        BetikOzeti = if ($betikVarligi -and $betikOzeti) { $betikOzeti.browser_download_url } else { '' }
      }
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
  # Betigin kendisi de ayni surumden gelir; ozeti tutmazsa eskisiyle devam edilir.
  $betikYolu = ''
  if ($surum.Betik) {
    $adayYol = Join-Path $Klasoru "tahtapilot-windows-$($surum.Surum).ps1"
    Invoke-WebRequest -UseBasicParsing -Uri $surum.Betik -OutFile $adayYol
    $betikBeklenen = (Invoke-RestMethod -UseBasicParsing -Uri $surum.BetikOzeti).ToString().Trim().Split(' ')[0].ToLowerInvariant()
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $adayYol).Hash.ToLowerInvariant() -eq $betikBeklenen) {
      $betikYolu = $adayYol
    } else {
      Remove-Item -LiteralPath $adayYol -Force
      Yaz 'Betigin ozeti uyusmadi; eski betik kullaniliyor.'
    }
  }
  return [pscustomobject]@{ Yol = $dosya; Surum = $surum.Surum; Ozet = $gercek; Betik = $betikYolu }
}

function Kotu-Ozetler {
  $dosya = Join-Path $Veri 'guncelle-kotu.txt'
  if (Test-Path -LiteralPath $dosya) { return @(Get-Content -LiteralPath $dosya) }
  return @()
}

function Kontrol-Gorevi {
  # Tahta her 6 saatte bir (ve kapaliyken kacirdigi kontrolu acilinca) GitHub'dan kendiliginden yeni surum arar.
  $eylem = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$Betik`" -Guncelle -Otomatik"
  $tetik = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(5) -RepetitionInterval (New-TimeSpan -Hours 6) -RepetitionDuration (New-TimeSpan -Days 3650)
  $kimlik = New-ScheduledTaskPrincipal -UserId 'S-1-5-18' -LogonType ServiceAccount -RunLevel Highest
  $ayar = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 30)
  Unregister-ScheduledTask -TaskName 'TahtaPilotOtomatikGuncelleme' -Confirm:$false -ErrorAction SilentlyContinue
  Register-ScheduledTask -TaskName 'TahtaPilotOtomatikGuncelleme' -Action $eylem -Trigger $tetik -Principal $kimlik -Settings $ayar | Out-Null
}

function Kopyala([string]$Kaynak, [string]$Hedef) {
  # Hizmet durduktan hemen sonra virus tarayicisi ya da isletim sistemi dosyayi bir sure tutabilir: birkac kez denenir.
  for ($deneme = 1; ; $deneme++) {
    try { Copy-Item -LiteralPath $Kaynak -Destination $Hedef -Force; return }
    catch {
      if ($deneme -ge 10) { throw }
      Start-Sleep -Seconds 3
    }
  }
}

function Hizmeti-Durdur {
  $h = Get-Service -Name $Hizmet -ErrorAction SilentlyContinue
  if ($h -and $h.Status -ne 'Stopped') {
    Stop-Service -Name $Hizmet -Force
    $h.WaitForStatus('Stopped', [TimeSpan]::FromSeconds(60))
  }
}

function Ekran-Yardimcilarini-Kaldir {
  # Ekran yardimcilari programin kendi kopyasindan (tahtapilot-ekran.exe) calisir; hizmet her acilista bu kopyayi yeniler.
  # Kaldirirken calisanlar durdurulur ve kopya silinir.
  Get-Process -Name 'tahtapilot-ekran' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  foreach ($ad in 'tahtapilot-ekran.exe', 'tahtapilot-ekran.new') {
    Remove-Item -LiteralPath (Join-Path (Split-Path -Parent $Exe) $ad) -Force -ErrorAction SilentlyContinue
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

function Kaydi-Dogrula {
  # Hizmet kurulduktan sonra tahtanin sunucuya kaydolup kaydolmadigini bekler; olmazsa nedenini ekrana yazar.
  $gunlukDosyasi = Join-Path $Veri 'tahtapilot.log'
  $bitis = (Get-Date).AddSeconds(150)
  $kayit = $false
  while ((Get-Date) -lt $bitis) {
    $satirlar = if (Test-Path -LiteralPath $gunlukDosyasi) { @(Get-Content -LiteralPath $gunlukDosyasi -Tail 200 -ErrorAction SilentlyContinue) } else { @() }
    if ($satirlar -match 'board enrollment ready') { $kayit = $true; break }
    Start-Sleep -Seconds 3
  }
  if ($kayit) { Yaz 'Tahta sunucuya kaydoldu.'; return $true }
  Yaz 'Tahta henuz sunucuya kaydolmadi. Asagidaki satirlari gelistiriciye iletin:'
  $h = Get-Service -Name $Hizmet -ErrorAction SilentlyContinue
  Yaz ("Hizmet durumu: {0}" -f $(if ($h) { $h.Status } else { 'yok' }))
  if (Test-Path -LiteralPath $gunlukDosyasi) {
    Get-Content -LiteralPath $gunlukDosyasi -Tail 15 -ErrorAction SilentlyContinue | ForEach-Object { Yaz "tahtapilot.log: $_" }
  } else { Yaz 'tahtapilot.log yok (hizmet gunluk dosyasini bile acamadi).' }
  $acil = Join-Path $env:windir 'Temp\tahtapilot-hizmet.log'
  if (Test-Path -LiteralPath $acil) { Get-Content -LiteralPath $acil -Tail 10 | ForEach-Object { Yaz "tahtapilot-hizmet.log: $_" } }
  try {
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'TahtaPilot' } -MaxEvents 5 -ErrorAction Stop |
      ForEach-Object { Yaz ("Olay gunlugu: {0}" -f ($_.Message -replace '\s+', ' ')) }
  } catch { }
  return $false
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
  $Gunluk = Join-Path $Veri 'guncelle.log'
  Remove-Item -LiteralPath $paket.Yol -Force -ErrorAction SilentlyContinue
  Kontrol-Gorevi
  Yaz "TahtaPilot $($paket.Surum) kuruldu; her 6 saatte bir kendiliginden guncellenir."
  if (Kaydi-Dogrula) { Yaz 'Tahta, Tahta ekraninin Yeni tahtalar bolumunde gorunur.'; exit 0 }
  exit 1
}

if ($Kaldir) {
  if (-not (Yonetici-Mi)) { throw 'Yonetici olarak calistirin.' }
  foreach ($ad in 'TahtaPilotOtomatikGuncelleme', 'TahtaPilotGuncelle', 'TahtaPilotEkran') {
    Unregister-ScheduledTask -TaskName $ad -Confirm:$false -ErrorAction SilentlyContinue
  }
  if (Test-Path $Exe) { & $Exe service uninstall }
  Ekran-Yardimcilarini-Kaldir
  Yaz 'Hizmet kaldirildi; klasorler ve board.env yerinde birakildi.'
  exit 0
}

if ($Guncelle) {
  if (-not (Yonetici-Mi)) { throw 'Yonetici olarak (ya da tahtanin hizmetinden) calistirin.' }
  try {
    if ($Otomatik) { Start-Sleep -Seconds (Get-Random -Maximum 300) }   # okullar ayni anda GitHub'a yuklenmesin
    $calisan = Get-ScheduledTask -TaskName 'TahtaPilotGuncelle' -ErrorAction SilentlyContinue
    if ($calisan -and $calisan.State -eq 'Running') { Yaz 'Bir guncelleme zaten suruyor.'; exit 0 }
    # Hizmet durursa surmekte olan program kurulumu yarida kalir.
    if (-not $Deneme -and (Get-Process -Name 'winget' -ErrorAction SilentlyContinue)) { Yaz 'Bir program kurulumu ya da kaldirilmasi suruyor; guncelleme sonraya birakildi.'; exit 0 }
    $paket = Indir-Dogrula $Is
    $mevcut = (Get-FileHash -Algorithm SHA256 -LiteralPath $Exe).Hash.ToLowerInvariant()
    if ($mevcut -eq $paket.Ozet) {
      Remove-Item -LiteralPath $paket.Yol -Force
      if ($paket.Betik -and -not $Deneme) {
        # Program ayni ama betik yeniyse (ya da kontrol gorevi hic kurulmadiysa) onlari tazele.
        Copy-Item -LiteralPath $paket.Betik -Destination $Betik -Force
        Remove-Item -LiteralPath $paket.Betik -Force
        Kontrol-Gorevi
      }
      $h = Get-Service -Name $Hizmet -ErrorAction SilentlyContinue
      if ($h -and $h.Status -eq 'Stopped' -and -not $Deneme) {
        Ortam-Dosyasi
        Start-Service -Name $Hizmet
        Yaz 'Güncel hizmet yeniden başlatıldı.'
      }
      Yaz "Zaten guncel ($($paket.Surum))."
      exit 0
    }
    if ($Otomatik -and ((Kotu-Ozetler) -contains $paket.Ozet)) {
      Remove-Item -LiteralPath $paket.Yol -Force
      Yaz "Surum $($paket.Surum) daha once saglikli acilmadi, otomatik denenmiyor; elle -Guncelle ile denenebilir."
      exit 0
    }
    if ($Deneme) { Yaz "Deneme: $($paket.Surum) surumune gecilecekti; hicbir sey degismedi."; exit 0 }
    # Hizmetin kendi alt sureci hizmet durunca oldurulur: degisimi Gorev Zamanlayici'dan, hizmetin disindan yurutuyoruz.
    $kopya = Join-Path $Is 'tahtapilot-windows.ps1'
    $kaynak = if ($paket.Betik) { $paket.Betik } else { $PSCommandPath }
    Copy-Item -LiteralPath $kaynak -Destination $kopya -Force
    $eylem = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$kopya`" -Uygula -Yeni `"$($paket.Yol)`""
    $kimlik = New-ScheduledTaskPrincipal -UserId 'S-1-5-18' -LogonType ServiceAccount -RunLevel Highest
    Unregister-ScheduledTask -TaskName 'TahtaPilotGuncelle' -Confirm:$false -ErrorAction SilentlyContinue
    Register-ScheduledTask -TaskName 'TahtaPilotGuncelle' -Action $eylem -Principal $kimlik | Out-Null
    Start-ScheduledTask -TaskName 'TahtaPilotGuncelle'
    Yaz "Guncelleme baslatildi ($($paket.Surum)); hizmet bir dakika icinde yeniden baslar, sonuc $Gunluk dosyasinda."
  } catch {
    Yaz "Guncelleme denetimi basarisiz: $($_.Exception.Message)"
    if (-not $Otomatik) { throw }   # kendiliginden calisirken gecici ag hatasi sonraki kontrolde yeniden denenir
  }
  exit 0
}

if ($Uygula) {
  # Gorev Zamanlayici'dan SYSTEM olarak calisir: hizmeti durdurur, exe'yi degistirir, saglik denetler, gerekirse geri alir.
  # Paket inerken bir program kurulumu baslamis olabilir; hizmet o bitmeden durdurulmaz.
  if (Get-Process -Name 'winget' -ErrorAction SilentlyContinue) { Yaz 'Bir program kurulumu ya da kaldirilmasi suruyor; guncelleme sonraya birakildi.'; exit 0 }
  $eski = "$Exe.old"
  $yeniOzet = ''
  try {
    if (-not (Test-Path -LiteralPath $Yeni)) { throw "Yeni paket yok: $Yeni" }
    $yeniOzet = (Get-FileHash -Algorithm SHA256 -LiteralPath $Yeni).Hash.ToLowerInvariant()
    Yaz 'Hizmet durduruluyor.'
    Hizmeti-Durdur
    Kopyala $Exe $eski
    Kopyala $Yeni $Exe
    Kopyala $PSCommandPath $Betik
    Ortam-Dosyasi
    Start-Service -Name $Hizmet
    Start-Sleep -Seconds 45
    $h = Get-Service -Name $Hizmet
    $islem = Get-Process -Name 'tahtapilotd' -ErrorAction SilentlyContinue | Sort-Object StartTime | Select-Object -Last 1
    $saglikli = ($h.Status -eq 'Running') -and $islem -and (((Get-Date) - $islem.StartTime).TotalSeconds -ge 40)
    if (-not $saglikli) { throw 'Yeni surum 45 saniye icinde saglikli calismadi.' }
    Yaz 'Yeni surum calisiyor.'
    Remove-Item -LiteralPath $Yeni -Force -ErrorAction SilentlyContinue
    Kontrol-Gorevi
  } catch {
    Yaz "Guncelleme basarisiz: $($_.Exception.Message) Eski surum geri konuyor."
    if ($yeniOzet) {
      try { Add-Content -LiteralPath (Join-Path $Veri 'guncelle-kotu.txt') -Value $yeniOzet -ErrorAction Stop }
      catch { Yaz "Başarısız paketin özeti kaydedilemedi: $($_.Exception.Message)" }
    }
    Hizmeti-Durdur
    if (Test-Path -LiteralPath $eski) { try { Kopyala $eski $Exe } catch { Yaz "Eski surum geri konamadi: $($_.Exception.Message)" } }
    Start-Service -Name $Hizmet -ErrorAction SilentlyContinue
  }
  exit 0
}

Write-Output 'Kullanim: -Kur [-Ad "Sinif 5-A"] | -Guncelle [-Surum x.y.z] [-Sha256 ozet] | -Kaldir   (-Deneme yalniz indirir ve dogrular)'
