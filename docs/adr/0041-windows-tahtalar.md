# ADR 0041 — Windows yüklü akıllı tahtalar

- Tarih: 2026-12-21
- Durum: Kabul edildi; W.1 yapım aşamasında
- Karar veren: Sahibi ("tıpkı akıllı tahtayı yönetir gibi windows yüklü akıllı tahtalar için olan versiyon", "acil")
- Dayandığı: ADR 0023 (tünel ve SSH), ADR 0025 (yönetim ekranı), ADR 0040 (uzaktan açma)

## Sorun

Bütün tahta tarafı Pardus'a göre yazıldı: hizmet `systemd` altında, yönetim `ssh tahta` içinde bir kök kabuğu, ekran `x11vnc`, programlar `dpkg`/`apt`, pencereler Cinnamon. Sahibi aynı bilgisayar programından (Tahta ekranı) Windows yüklü tahtaları da aynı biçimde yönetmek istiyor. Windows tahtada hiçbiri yoktur.

## Karar

1. **Yeni bir tahta türü, aynı ürün.** Tahta, `tahtalar.json` kaydında ve `who` bilgisinde `os` olarak `linux` ya da `windows` bildirir. Bilgisayardaki program tek kalır; sunucu, kayıt, tünel, laboratuvar anahtarı ve "Tahtalar" penceresi değişmez. Windows tahta "Yeni tahtalar" altında Pardus tahtayla aynı yoldan görünür ve eklenir.
2. **Hedef: Windows 10 (21H2) ve 11, x64.** Tahtaya kurulum bir kez yönetici yetkisiyle yapılır (sahibi kendisi kurar, parola paketlere ya da depoya yazılmaz). Ardından her şey uzaktan yürür.
3. **Tek Rust hizmeti, `tahtapilot-windows`.** `board/` çalışma alanına girer, LocalSystem olarak kendiliğinden başlayan bir Windows hizmetidir. Kayıt (enrol), imzalı uzun yoklama, imzalı tünel ve laboratuvar için yeni kod yazılmaz: `tahtapilotd`'nin kodu Windows'ta olduğu gibi derlenir (2026-12-21 ölçüm: `cargo check -p tahtapilotd` Windows'ta temiz geçti). Yalnız Unix'e özgü parçalar (`rustix`, IPC soketi, `tahtapilot-root`) Windows karşılıklarıyla değişir: IPC için adlandırılmış boru, kök komutlar için doğrudan LocalSystem. Durum klasörü `C:\ProgramData\TahtaPilot`.
4. **SSH, Windows'un kendi OpenSSH sunucusuyla değil, hizmetin içindeki Rust SSH sunucusuyla.** Windows'un isteğe bağlı OpenSSH özelliği Windows Update'ten iner (MEB ağında güvenilmez), yönetici anahtar dosyası izinleriyle uğraştırır ve yeni bir açık hizmet olur. Hizmet yalnız `127.0.0.1`'de, yalnız sahibinin anahtarıyla, `exec` ve (sonra) `pty` isteklerini kabul eden küçük bir SSH sunucusu çalıştırır; kabuk açmaz, yalnız sabit program adlarını çalıştırır (`tahtapilot-yonetim`, dosya akışı, RFB köprüsü). Tünelin hedef kapısı yapılandırılabilir olur (`TP_SSH_ADDR`), böylece Pardus'taki 22 kapısı değişmez. Bu sayede bilgisayardaki `ssh`, `tp-tunel` ve `~/.ssh` düzeni değişmeden kalır.
5. **Yönetim protokolü aynı kalır.** Bilgisayar `tahtapilot-yonetim`'i SSH içinde başlatır, satır satır JSON konuşur (ADR 0025). Windows için aynı adlı bir program yazılır; her istek (`files.list`, `processes.list`, `services.*`, `sound.*`, `system.*`, `users.*`, `events.*`, `startup.*`, `printers.*`, `disks.*`, `net.*`, `packages.*` …) Windows'un kendi arayüzleriyle karşılanır (Win32, WMI, hizmet denetim yöneticisi, Olay Günlüğü, kayıt defteri, Görev Zamanlayıcı). Pardus'a özgü olup Windows'ta karşılığı olmayan istek `{"error":"desteklenmiyor"}` döner; tahta bildirdiği yetenek listesinde (`can`) onları söylemez ve bilgisayardaki program o sayfaları ya da düğmeleri göstermez (gizli, kapalı düğme değil: 2026-11-01 kararı).
6. **Ekran: kendi RFB sunucumuz.** Windows'ta `x11vnc` yoktur; GPL'li hazır VNC sunucusu da eklenmez. Hizmet, oturumun masaüstünü yakalayan ve girdiyi enjekte eden bir yardımcıyı kullanıcının oturumunda başlatır (hizmetler 0. oturumda çalışır, masaüstünü göremez: `WTSQueryUserToken` + `CreateProcessAsUser`; giriş ekranı ve UAC için `winlogon` masaüstü). Yakalama DXGI Desktop Duplication (yedek: GDI), girdi `SendInput`. Görüntüleyicinin konuştuğu RFB kodlamaları (Tight/JPEG, H.264) için sunucu tarafı bu yardımcıdadır; bilgisayardaki görüntüleyici değişmez. Ses (WASAPI loopback) ve kayıt aynı yoldan gelir.
7. **Telefon tarafı** (dosya gönder, sunum denetimi, pencereler, ses, kilit, güç) ADR 0019/0020'nin model 2 durumuyla, kullanıcı oturumunda çalışan bir masaüstü ajanıyla yapılır (`EnumWindows`, `SendInput`/medya tuşları, `IAudioEndpointVolume`, `ShellExecute` ile Windows'un varsayılan programı, `LockWorkStation`). Pardus'taki "bildirimle eşleşme" Windows'ta Toast bildirimiyle olur.
8. **Güncelleme ve yayın.** Yayın hattına Windows paketi eklenir: imzalı `tahtapilot-windows_<sürüm>_x64.zip` (aynı `tp-signing` imzası, aynı bildirim; tahta kendi türünün dosyasını seçer). Hizmet kendini güncelleyen küçük bir yardımcıyla değişir; başarısız olursa önceki sürüme döner (Pardus'taki deb mantığı). Derleme GitHub'ın `windows-latest` çalıştırıcısındadır (depo açık, dakika harcanmaz). Kurulum: tek `TahtaPilot-Windows-Kur.exe` (Rust), yönetici yetkisi ister, hizmeti ve güvenlik duvarına gerek bırakmadan (yalnız dışarı bağlantı) kurar. Sürüm numarası Pardus paketiyle ortaktır (0.x.y).
9. **Güvenlik modeli değişmez** (ADR 0023): tahta dışarıya bir kapı açmaz, yalnız sunucuya bağlanır; SSH yalnız bu tünelden ve yalnız sahibinin anahtarıyla; her komut günlüğe yazılır; öğrenci verisi (pencere başlıkları, dosya adları) durumda ve günlükte yoktur. Laboratuvar anahtarı ve sahibinin SSH anahtarı hiçbir pakette bulunmaz; yeni tahta, Pardus'taki `prepare` gibi laboratuvar üzerinden hazırlanır.

## Sıra (kartlar STATUS'ta, W.1–W.8)

W.1 hizmet iskeleti ve kayıt (Windows'ta çalışan `tahtapilotd`, hizmet olarak, tünel hedefi ayarlanabilir) → W.2 gömülü SSH sunucusu ve `prepare`/`who` Windows dalı, bilgisayarda `os` ayrımı → W.3 `tahtapilot-yonetim` Windows: durum, bilgi, işlemler, dosyalar, hizmetler, güç, ses, ekran bilgisi, kullanıcılar, olaylar, açılışta çalışanlar, yazıcılar, diskler, ağ, kurulu programlar, Windows Update → W.4 uzak ekran (oturum yardımcısı, yakalama, girdi, giriş ekranı) → W.5 terminal ve zamanlanmış görevler → W.6 telefon denetimi → W.7 yayın hattı, güncelleyici ve kurucu → W.8 bilgisayardaki programda yeteneğe göre sayfa gizleme (yalnız mantık; görünüş değişmez).

## Sonuçlar

- Her Windows tahta için ayrı bir sınama gerekir; ilk gerçek tahta gelene kadar bu bilgisayar Windows tahta yerine kullanılır (aynı hizmet, yerel kayıt dışında sunucuya kaydolmadan, `TP_DEV`).
- Pardus'a özgü sayfalar (paket kaynakları, Pardus Yazılım Merkezi, Cinnamon ayarları, güvenlik duvarı kuralları) Windows'ta ilk sürümde yoktur; karşılıkları (Windows Güvenlik Duvarı, Windows Update) W.3'te eklenir.
- Windows tahtada `x11vnc`, `ffmpeg`, `parec` gibi dış programlar kullanılmaz; ses ve ekran hizmetin kendisindedir.
- Risk: oturum yardımcısı (W.4) en kırılgan parçadır: hızlı kullanıcı değiştirme, uzak masaüstü oturumu ve yüksek DPI ayrı ayrı sınanır.
