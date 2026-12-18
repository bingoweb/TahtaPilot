# ADR 0023: Rust sunucu ve tahta tüneli

- Tarih: 2026-12-17
- Durum: kabul edildi
- Yerine geçtiği: ADR 0001'in sunucu dili kararı (Go)

## Bağlam

Tahta artık bizim tahtamız: kök yetkisi verildi (5.12) ve hedef, tahtada her işi uzaktan yapabilmek. Okulun MEB ağında yapılan ölçümler (ADR 0006 Ek) SSH'nin, cloudflared'in ve hazır VPN'lerin kapalı olduğunu, WebSocket'in ise sunucumuzun yedek adreslerinden geçtiğini gösterdi. Tahtadaki her şey Rust'a geçti; sunucunun da Rust'a geçmesine karar verildi.

Kart cevapları (2026-12-17): uzaktan erişim WebSocket içinden gerçek SSH olacak; Go depodan tamamen çıkacak (sunucu, `tp-lab`, `tp-release`, VPS güncelleyicisi); geçişin ilk parçası tünel olacak, Go yanında çalışmaya devam edecek; tahtada Pardus'un OpenSSH'ı yalnız tahtanın içinde dinleyecek; bilgisayardan düz `ssh tahta` ile bağlanılacak.

## Karar

1. `server/` yeni bir Rust çalışma alanıdır. `server/tahtapilot-sunucu` VPS'te `127.0.0.1:8090`'da dinler ve Cloudflare tüneli ona bakar. Taşınmış yolları kendisi yanıtlar, kalan her isteği `127.0.0.1:8080`'deki Go sunucusuna değiştirmeden iletir. İletme işi Fly.io girişindeki `infra/fly-edge` ile aynı koddur. Go'nun her parçası Rust'a geçtikçe Go'dan alınır, en sonda Go kapanır.
2. Tahta tüneli:
   - Tahta, sunucuya imzalı bir WebSocket açık tutar (`/v2/tunnel/board`). İmza, öteki tahta istekleriyle aynıdır (`docs/SECURITY.md` §3).
   - Bilgisayar `tp-tunel` ile lab anahtarını kullanarak bağlanır (`/v2/tunnel/lab/{tahta}`). Sunucu bunun üzerine tahtadan bir akış ister. Bu `open` iletisini, tahtanın zaten güvendiği sunucu anahtarıyla (Go'nun `server_key.json` dosyası) imzalar. İmza tahtanın kimliğini, akış kimliğini ve saati kapsar. MEB vekil sunucusu TLS bağlantısının içine yazabildiği için tahta imzasız, eski ya da daha önce görülmüş bir `open` iletisini yok sayar.
   - Tahta yalnız kendi SSH sunucusuna (`127.0.0.1:22`) bağlanır ve baytları ikinci bir imzalı WebSocket'le taşır.
3. Tünelden yalnız SSH geçer. MEB ağı HTTPS'i açıp okuduğu için WebSocket'te görebileceği tek şey, uçtan uca şifreli ve tahtanın ana makine anahtarıyla doğrulanan SSH'dir. Uzak masaüstü gibi öteki hizmetler SSH'nin içinden (`-L`) geçer.
4. Tahtadaki `sshd`, paketle gelen `/etc/ssh/sshd_config.d/tahtapilot.conf` ile yalnız `127.0.0.1` ve `::1`'de dinler. Parola ile giriş kapalıdır, kök yalnız anahtarla girer. Bilgisayarın anahtarı kök kullanıcının `authorized_keys` dosyasındadır.
5. Her iki uç 25 saniyede bir ping gönderir, çünkü MEB ağı 10 dakika boşta kalan WebSocket'i kesiyor. Her yön ayrı bir pompadır. Bir yön dolduğunda öteki yön boşalmaya devam eder. 90 saniye ses vermeyen ya da veri almayan bağlantı kapanır.
6. Rust sunucu Go'ya giden isteklerde gelen `Host` başlığını değiştirmez, çünkü Go telefonun `Origin` başlığını bununla karşılaştırır. Sunucu, başlamadan önce atılmış imzaları reddeder (Go'daki D2 kuralı). Lab tarafında deneme sayacı yoktur. Anahtar 32 rastgele bayttır, sahibi de kendisiyle tahtası arasında anahtardan başka engel istemedi.
7. Uzak masaüstü (2026-12-18): tahta paketi `x11vnc`'yi önerir (Recommends) ve ETAP deposundan (`depo.etap.org.tr`) kurulur. `openssh-server` önerilmedi, çünkü ağa açılan bir sunucudur; `x11vnc` hiçbir porta açılmaz. `tahtapilot-vnc.socket` bir port açmaz, yalnız kök kullanıcının bağlanabildiği `/run/tahtapilot-vnc.sock` soketini dinler. Bilgisayar ona SSH içinden ulaşır (`ssh -L 5900:/run/tahtapilot-vnc.sock tahta`). Her bağlantı için bir `x11vnc` açılır, bağlantı bitince kapanır, boşta kaynak harcamaz. Tahtanın `:0` ekranını lightdm'in kök için tuttuğu yetki dosyasıyla gösterir, bu yüzden giriş ekranında da çalışır. `-safer` ile tahtanın masaüstündeki programlar bu kök sürecini X üzerinden yönlendiremez. 4K ekran 1920×1080'e küçültülerek gönderilir: tünelden saniyede yaklaşık 200 KB geçiyor, 4K'nın ilk görüntüsü JPEG'le 18 saniye sürerken 1080p 4 saniye, sonraki değişiklikler 0,2 saniye sürüyor. `-clear_keys`, bağlantı bir tuş basılıyken koparsa tuşu bırakır. `-timeout 15`, RFB selamından önce kesilen bağlantının soketteki iki yerden birini kalıcı olarak tutmasını önler. `-noprimary` ile tahtada yalnızca seçilen metin bilgisayarın panosunu değiştirmez; kopyalanan metin gelir.
8. Bilgisayardaki görüntüleyici kendi programımızdır (2026-12-18, hazır bir VNC programı yerine): `computer/tahta-ekran`, Rust. `ssh tahta "nc -N -U /run/tahtapilot-vnc.sock"` komutunu kendisi çalıştırır ve RFB'yi onun giriş ve çıkışından konuşur; bilgisayarda port açılmaz, program adres ya da anahtar bilmez. Bağlantı koparsa kendiliğinden yeniden bağlanır. Harfleri bilgisayarın klavye düzeni belirler, tahtaya hazır karakter gider. RFB'nin panosu yalnız Latin-1 taşıdığı için ı, ş, ğ gibi harfleri içeren metin yapıştırılınca harf harf yazılır. Bilgisayarın panosu yalnız kullanıcı yapıştırınca gönderilir. Uzaktan bağlıyken tahtada hiçbir işaret görünmez (sahibin kararı, 2026-12-18). Program imzalı sürüme girmez, depodan `cargo install` ile kurulur.

## Sonuçlar

- `ssh tahta`, `scp` ve VS Code Remote-SSH, okul ağı değişmeden çalışır.
- Rust sunucu VPS'te kendi klasöründe (`/opt/tahtapilot-sunucu`) durur. Go güncelleyicisinin değiştirdiği `current` bağlantısının içine konmaz.
- Rust sunucuyu imzalı sürüme katmak iki adımda oldu. Önce tahta güncelleyicisi, Go güncelleyicisi ve Go sunucusu bildirimdeki `rustServer` alanını tanımayı öğrendi (0.320). Ardından CI Rust sunucuyu VPS'in Debian sürümünde derleyip `rustServer` olarak imzalamaya başladı. VPS güncelleyicisi önce Go sunucusunu, sonra Rust sunucuyu kurar ve `/v2/front/health` yanıtında yeni sürümü bekler. Rust sunucu sağlıklı açılmazsa önceki ikili dosya (`.prev`) geri konur ve sürümün tamamı geri alınır. Yeni ikili dosya, sürümünü bir kez bildirene kadar `.unchecked` işaretiyle durur. Yarıda kesilen bir tur, sonraki turda yalnız Rust sunucuyu tamamlar ya da geri alır; Go sunucusu o sürümde kalır. Sürümünü bir kez bildirmiş bir Rust sunucu sonradan yanıt vermezse güncelleyici ona dokunmaz, çünkü sebep ikili dosyada değildir.
- Sunucu, tahta anahtarlarını Go'nun veritabanından salt okunur açarak okur.
