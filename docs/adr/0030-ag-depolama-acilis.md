# ADR 0030: Yönetim ekranında ağ, depolama ve açılış programları

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan "gerçek bir tam yönetim"i)
- Tamamladığı: ADR 0025 (yönetim ekranı), ADR 0029 (sistem araçları)

## Karar

1. **Tahtaya giden yolu kesebilecek her ağ değişikliği önce denenir.** NetworkManager'ın kendi geri dönüş noktası (`CheckpointCreate`, 90 saniye) kullanılır. Sayfadan "Bu ayar kalsın" denmezse NetworkManager önceki ayara kendisi döner; bunun için ne bağlantı ne de bizim programımız gerekir. Onay, değişiklik bitmeden verilemez. Onaydan önce tahta sunucularından birine yeni bir bağlantı kurar; kuramazsa ayar kalıcı olmaz. Çünkü onayın kendisi değişiklikten önce açılmış bir bağlantıdan gelmiş olabilir ve yeni ayarın çalıştığını göstermez.
2. **Nokta yalnız tahtanın kendi kartlarını kapsar** (kablolu ve kablosuz). Docker'ın köprülerine dokunulmaz.
3. **Deneme bağlantıdan bağımsızdır.** Noktanın adı ve süresi `/run/tahtapilot-ag.json` dosyasındadır; bağlantı kopup yeniden kurulunca sayfa kalan süreyi gösterir ve onayı alır. Aynı anda tek deneme yapılır; deneme sürerken başka bir ağ ayarı da değişmez ve hiçbir bağlantı unutulamaz. Süre saate göre değil, tahtanın açık kaldığı süreye göre sayılır.
4. **Denenen ayar onaylanana kadar diske yazılmaz** (`--temporary`, yeni ağ için `/run`). Deneme sırasında tahta kapanırsa eski ayarıyla açılır. Onaylanan bağlantı kendiliğinden bağlanır duruma getirilir. Sabit adreste DNS zorunludur.
5. **Başarısız olan hemen geri alınır,** kalan süre beklenmez. Kullanılmayan bir kaydın ayarı denemesiz değişir. Kullanılan bağlantı unutulamaz ve kendiliğinden bağlanması kapatılamaz; yoksa tahta sonraki açılışta ağsız kalırdı.
6. **Kablosuz ağın parolası komut satırına yazılmaz.** Yalnız `root`un okuyabildiği bir NetworkManager dosyasına yazılır. Kurumsal (802.1X) ağlar desteklenmez.
7. **Yalnız takılıp çıkarılan bellek çıkarılır ve biçimlendirilir:** `usb` ile bağlı ve şifreli bölümlerin içi de dahil hiçbir bölümü `/media` dışında kullanılmayan disk. İşlemden hemen önce yol, bölüm kimliği ve seri numarası yeniden karşılaştırılır; arada başka bellek takıldıysa hiçbir şey yapılmaz. Kullanılan bellek zorla çıkarılmaz.
8. **Açılış programları masaüstünün autostart kuralıyla** hesap başına ayarlanır. Sistemin dosyası değişmez, hesabın kendi klasörüne aynı adla bir kopya yazılır. Hesabın klasöründeki dosyalar `runuser` ile o hesabın yetkisiyle okunup yazılır; oraya konan bir bağlantı `root`a başka bir dosya okutamaz.

## Seçilmeyenler

- Kendi zamanlayıcımızla geri dönmek: programımız ya da makine o arada durursa tahta erişilemez kalabilirdi.
- `netplan try`: tahtada netplan yok.
- Disk bölümleme ve tahtanın kendi diskine dokunmak: hata geri alınamaz, uzaktan kurtarma yolu yoktur.

## Sonuçlar

- Tahtaya yeni paket eklenmedi: `nmcli`, `busctl`, `udisksctl`, `smartctl`, `mkfs.*` ve `du` zaten kurulu.
- Gerçek tahtada denendi: DNS ayarı değişti, bağlantı kopmadı, geri alındı; onay verilmeyen denemelerde tahta 90 saniye sonra kendisi döndü. Yanlış DNS sunucusuyla yapılan denemede onay reddedildi ve diskteki dosya hiç değişmedi.
- Okulun yönlendiricisi DNS'i IPv6 üzerinden de verir. Bu yüzden yanlış bir IPv4 DNS adresiyle de sunucuya ulaşılabilir; o durumda onay kabul edilir.
- USB bellek çıkarma ve biçimlendirme gerçek bellekle denenmedi.
