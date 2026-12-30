# ADR 0061 — Kapatmak yerine uyutmak

- Tarih: 2026-12-29
- Durum: Kabul edildi, aynı gün değişti (aşağıda "Değişiklik"); gerçek bir tahtanın uyanması deneme bekliyor
- Karar veren: Sahibi ("tahta üzerindeki fiziksel kapat düğmesini uyut olarak dönüştürelim")
- Dayandığı: ADR 0040 (uzaktan açma), ADR 0055 (ileri ayarlar)

## Sorun

Tam kapalı tahta "Tahtayı aç" isteğini duymuyor. Tahtaların ağı USB dönüştürücüden geliyor. "Benim tahtam"da ölçüldü (2026-12-29):

- Linux, bu işlemci ailesinde tahta kapanırken USB denetleyicisini sıfırlar (`XHCI_RESET_TO_DEFAULT`, çekirdek değişikliği 34cd2db408d5; tahtada etkin). Sıfırlanan ağ kartı uyandırma paketini dinlemez. Kapanmadan önce kartı hazırlamak bu yüzden sonuç vermez.
- Uykuda (S3) bu sıfırlama yapılmaz.
- Pardus'un `pardus-etap-settings` 2026.10.02 paketi (27 Ekim 2026'da kuruldu) uykuyu kapatıyor. 2026.07.24 sürümü güç düğmesini "kapat" yapmış.

Pardus'un uykuyu neden kapattığı bilinmiyor.

## Karar

1. **"Kilit ve güç" sayfasında "Tahtayı uyut" düğmesi vardır** (`power.sleep`). Kurulum sürerken ve kablolu, uyandırılabilir bir ağ kartı bağlı değilken uyutmaz.
2. **Uyku her tahtada ayrı ayrı kanıtlanır.** İlk uyutmada izin yalnız o sefer için verilir (`/run`). Tahta gerçekten uyuyup uyanırsa ve USB aygıtları ile ağ bağlantısı 40 saniye içinde geri gelirse uyku kalıcı olarak açılır. Bir uykuda kaybolan aygıt, tahta yeniden başlayana kadar aranmaya devam eder.
3. **Kanıttan sonra tahtanın kendi güç düğmesi de uyutur.** Giriş ekranında logind'in ayarı, oturum açıkken hesabın Cinnamon ayarı değişir; öteki hesaplar girişte alır (`tahtapilot-dugme.desktop`). Yalnız "kapat" olan ayar değişir ve değişikliği bizim yaptığımız hesapta işaretlenir; geri alınan da yalnız odur. Uzun basmak yine kapatır.
4. **Uyanamayan tahta eski düğmesine döner.** Uyanmayıp yeniden başlatılan ya da istendiği hâlde uyuyamayan tahta sayılır; arka arkaya iki kez olursa uyku ve düğme eski hâline gelir. Bir kez elektrik kesintisi olabilir.
5. **Uyanınca hizmet yeniden başlatılır:** eski bağlantıların koptuğu yoksa bir süre anlaşılmaz.
6. "İleri ayarlar"daki uyku seçenekleri, uykusu kanıtlanmamış tahtada nedenini söyleyerek reddedilir. Önceden seçilebiliyor ama hiçbir şey yapmıyordu.

## Seçilmeyenler

- **Bütün tahtaların düğmesini güncellemeyle hemen değiştirmek:** uykudan dönemeyen bir tahta dersi aksatırdı.
- **Kapanırken ağ kartını hazırlayan betik:** yukarıdaki sıfırlama onu da bozar.
- **Tahtaların uykuyu geceleyin kendi kendine denemesi:** uyanamayan tahtaya sabah birinin gitmesi gerekirdi.

## Sonuçlar

- Uyuyan tahta elektrik harcamayı sürdürür. Fişi çekilen ya da elektriği kesilen tahta uzaktan açılamaz.
- Paketi göndermek için aynı ağda en az bir tahta açık kalmalıdır (ADR 0040).
- Gece temizliği, sabah hazırlığı ve güncellemeler uyurken çalışmaz.
- Kanıtlanmış tahtada aygıtlar her uyanışta yeniden aranmaz: gece çıkarılan bir bellek düğmeyi geri almamalı.
- Boşta kalınca uyuma daha önce seçilmişse, uyku kanıtlanınca o seçim de işlemeye başlar.
- "Akşam kapanması" tahtayı uyutmaz, kapatır; o tahta sabah uzaktan açılamaz.
- Kanıt dokunmanın gerçekten çalıştığını değil, dokunma aygıtının geri geldiğini gösterir. Dokunmayı ilk tahtada bir insan dener.
- TahtaPilot kaldırılırsa kanıtlanmış tahtada uyku açık kalır; yoksa güç düğmesi hiçbir şey yapmazdı. Uyanamayan tahtayı sayan da kalmaz.

## Değişiklik (2026-12-29, 5.77)

Sahibi, düğmenin beklemeden değişmesini istedi ("ben fiziksel düğmenin işlevinin değişmesini istiyorum bunu yap").

- Karar 2 ve 3'teki "önce bir kez uyuyup uyansın" şartı kalktı. Uyku izni ve düğme, sürüm kurulunca ve her açılışta uygulanır.
- Uyuyamayan tahtanın (`CanSuspend` "na") düğmesine dokunulmaz.
- Karar 4 sürer ve genişler: uyanamayan, uyuyamayan ya da henüz hiç eksiksiz uyanmamışken aygıtı veya ağı geri gelmeyen tahta sayılır (USB bellek ve telefon sayılmaz, aynı eksik bir kez sayılır; uykuda çıkarılan kablosuz klavye ya da kumanda alıcısı dokunma aygıtından ayırt edilemediği için sayılır); arka arkaya iki kez olursa düğme eski hâline döner. Sonra bir kez "Tahtayı uyut" ile eksiksiz uyanırsa yeniden uyutur.
- "Seçilmeyenler"deki ilk madde böylece bu karara dönüştü; uykudan dönemeyen tahta en çok iki kez elle açılır.
- Sahibinin "İleri ayarlar"da düğme için yaptığı başka seçim korunur. Kimsenin seçmediği "sorsun" da uyutmaya döner.
- "İleri ayarlar"da daha önce boşta kalınca uyuma seçilmişse o seçim sürümle birlikte işlemeye başlar.
- Paket kaldırılırsa giriş ekranının ve o an açık hesabın düğmesi kapatmaya döner; öteki hesaplarınki uyutmayı sürdürür, uyku bu yüzden açık kalır.

## Değişiklik (2026-12-30, D182)

Sahibi, düğmenin her tahtada soru sormadan uyutmasını istedi ("tüm tahtalarda fiziksel kapatma düğmesi direk tahtayı uyutsun").

- "Sorsun" ayarı, hesapta seçilmiş olsa da bir kez uyutmaya döner. Sonradan yapılan seçim kalır.
- XFCE masaüstünün kendi ayarı da değişir. Tanınmayan masaüstünün düğmesine dokunulmaz.
- Windows tahtada düğme, tahta uyuyabiliyorsa bir kez uyutmaya alınır. Uyanamayan Windows tahtayı sayan henüz yok; ilk Windows tahta kullanılmadan önce eklenecek.
