# ADR 0044 — Windows tahtada SSH, bellek içinde, kapısız

- Tarih: 2026-12-22
- Durum: Kabul edildi (Claude, W.2).
- Dayandığı: ADR 0023 (tünel), ADR 0025 (yönetim ekranı), ADR 0041 (Windows tahtalar, madde 4)

## Sorun

Windows tahtalar sunucuya kaydoluyordu ama bilgisayardaki Tahta ekranı programından "Ekle" ile eklenemiyordu. Program, tahtayı hazırlamak ve tanımak için laboratuvardan POSIX `sh` betikleri gönderir; Windows tahtada laboratuvar PowerShell çalıştırdığı için her betik hata verip çıkıyordu. Betikler çalışsa bile tahtada SSH sunucusu yoktu (ADR 0041, W.2 yazılmamıştı), dolayısıyla tünel üzerinden `ssh` bağlanamazdı.

## Karar

1. **SSH sunucusu hizmetin içinde, `russh` ile.** Windows'un isteğe bağlı OpenSSH özelliği kurulmaz (ADR 0041). Sunucu yalnız ed25519 sahip anahtarını kabul eder; anahtar listesi `C:\ProgramData\TahtaPilot\authorized_keys` dosyasıdır (klasörü yalnız SYSTEM ve yöneticiler yazabilir) ve her girişte yeniden okunur. Parola, kabuk, terminal, alt sistem ve port yönlendirme reddedilir. Yalnız sabit program adları çalışır.
2. **Hiçbir port açılmaz.** ADR 0041 madde 4 sunucunun "127.0.0.1'de" dinlemesini öngörmüştü. Bu, AGENTS.md 6.1'e ("tahtada gelen port açan hiçbir şey yapma") ve 6.2'ye aykırı olurdu; ayrıca okulun kendi kurduğu bir sshd ile çakışırdı. Bunun yerine tünel, her imzalı `open` için bellek içi bir boru (`tokio::io::duplex`) açar; borunun bir ucu WebSocket'e, öbür ucu `russh::server::run_stream` ile bu sunucuya bağlanır. Tünelin hedefi artık iki türlüdür: Pardus'ta `127.0.0.1:22`, Windows'ta hizmetin içindeki sunucu. `TP_SSH_ADDR` Windows'ta kullanılmaz.
3. **Ana makine anahtarı** `ssh_host_ed25519_key` dosyasında durur, ilk çalışmada üretilir; açık yarısı `ssh_host_ed25519_key.pub` olarak yayımlanır ve `prepare` bunu bilgisayara verir (`TP:anahtar`). Bilgisayarın `known_hosts_tahtalar` düzeni değişmez.
4. **Programlar.** `true` (bağlantı denemesi), `exec /opt/tahtapilot/bin/tahtapilot-yonetim` ve kısa adı (Windows karşılığı, `winmgmt`). `winmgmt` aynı JSON-satır protokolünü konuşur: üç saniyede bir `status` bildirir (işlemci, bellek, disk, açık kalma süresi, ağ sayaçları; Windows sürümünde pencere ve ısı bilgisi yoktur), kimlikli her isteğe `{"error":"desteklenmiyor"}` döner. Diğer sayfalar W.3'te eklenir; o zamana kadar program bunları "desteklenmiyor" olarak görür. Pardus'a özgü her program adı SSH çıkışında 127 koduyla ve "desteklenmiyor: <ad>" iletisiyle reddedilir.
5. **Platform ayrımı.** Laboratuvar `info` cevabına `platform` (`windows` ya da `linux`) eklenir. Bilgisayardaki program `who`, `prepare` ve `show` için hangi betiği göndereceğini buna göre seçer; `platform` olmayan ve `os` alanı boş cevap eski bir sürüm demektir (`tahta-eski`). Linux betikleri bayt bayt aynı kalır; Windows için `who.ps1`, `prepare.ps1`, `show.ps1` eklenir.
6. **Güvenlik modeli değişmez.** Tahta dışarıya kapı açmaz, yalnız sunucuya bağlanır; SSH yalnız imzalı tünelden ve yalnız sahibinin anahtarıyla girilebilir; reddedilen her giriş günlüğe yazılır; öğrenci verisi yoktur.

## Sonuçlar

- W.2'nin kodu tamam (saha doğrulaması bekliyor); W.3'ün (yönetim sayfaları) önü açıldı. Pardus yolu dokunulmadan kalır.
- `tools/tp-arac` §6.2 koruması gevşetilmedi; Windows kodunda `TcpListener` yoktur (yalnız test dosyasında, gerçek `ssh.exe` ile birlikte çalışabilirliği ölçmek için).
- Gerçek okul bağlantısı üzerinde uçtan uca deneme saha doğrulamasıdır; CI ve birim testleri bunun yerine geçmez.
- Bilinen sınırlar (W.3/W.8'e bırakıldı): Windows `status` bildirimi pencere listesini vermez, bu yüzden pano özetindeki pencere bölümü beklemede görünür; `show.ps1` `msg.exe` kullanır (Home sürümlerinde yoktur, ekranı küçüktür); `prepare.ps1` için CI'da betik testi yoktur.
