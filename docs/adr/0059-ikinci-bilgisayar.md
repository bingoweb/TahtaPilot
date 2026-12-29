# ADR 0059: Tahtalar başka bir bilgisayardan da yönetilir

- Durum: kabul edildi (2026-12-28)
- İlgili: ADR 0006, ADR 0014, ADR 0023, `docs/SECURITY.md` §11, `docs/PROTOCOL.md` §11

## Bağlam

Kullanıcı "Tahta ekranı" programını okuldaki bilgisayarına da kurup tahtaları oradan yönetmek istedi. Program o güne kadar yalnız sahibin bilgisayarına göre yapılmıştı: kaynak koddan kuruluyor, laboratuvar anahtarını, SSH anahtarını ve tahta listesini o bilgisayarda hazır buluyordu. Laboratuvar anahtarı her tahtada tam yetki verir ve her istekle birlikte gider. Bu yüzden başka bilgisayara kopyalanmaz.

## Karar

1. **Her bilgisayarın kendi anahtarı vardır.** Laboratuvar anahtarı olmayan bilgisayar bir Ed25519 anahtarı üretir (`~/.tahtapilot/bilgisayar.json`). Anahtar o bilgisayardan çıkmaz.
2. **Sahibi kodla içeri alır.** Program ilk açılışta anahtarının özetinden gelen on karakterlik bir kod gösterir. Sahibin bilgisayarında `tp-lab computer add <kod>` o bilgisayara yetki verir ve tahta listesini yollar. Onaysız istekler 24 saat sonra silinir.
3. **İstekler tahtalarınki gibi imzalıdır.** Laboratuvar ve tünel istekleri yol, saat ve gövde üzerinden imzalanır; bir imza bir kez geçer. Sunucunun yanıtı da imzalıdır ve programdaki sunucu anahtarıyla denetlenir. Ağda okunan bir istek sonradan kullanılamaz.
4. **Yetkisi sahibinkinden azdır.** İçeri alınan bilgisayar başka bilgisayar ekleyemez, çıkaramaz, listeleyemez ve laboratuvardan dosya yükleyemez. Tahtalarda ise yetkisi tamdır; program zaten bunun içindir.
5. **SSH anahtarı da kendisinindir.** Program onaydan sonra kendi SSH anahtarını üretir ve yeni tahta eklenirken kullanılan `prepare` yoluyla her tahtaya bir kez tanıtır. Kapalı tahta açılınca tanıtılır; hazırlanamayan tahta yarım saat sonra yeniden denenir.
6. **Araçlar yedek girişleri de dener.** `tp-tunel` ve `tp-lab` kendi anahtarıyla çalışırken tahtaların kullandığı girişleri sırayla dener. Laboratuvar anahtarı yalnız ana adrese gider.
7. **Kurulum tek dosyadır.** `computer/kurulum`, programı ve iki aracı yönetici izni istemeden `%LOCALAPPDATA%\Programs\TahtaPilot` klasörüne koyar, kısayolları yapar ve programı açar. Yeniden çalıştırınca programı günceller. OpenSSH İstemcisi ya da WebView2 yoksa ne yapılacağını söyler.

8. **Kurulum GitHub'dan indirilir** (2026-12-29, kullanıcı istedi). `tahtapilot-releases` deposunda `tahta-ekrani` etiketli ayrı bir sürümde durur; tahta sürümlerinin en yenisi sayılmaz ve onlarla birlikte silinmez.

## Seçilmeyenler

- **Laboratuvar anahtarını taşımak:** bilgisayar kaybolursa bütün bilgisayarların ve sunucunun anahtarı değişmek zorunda kalırdı.
- **Onayı programdaki bir sayfaya koymak:** yılda bir iki kez yapılan bir iş; gerekince eklenir.

## Sonuçlar

- `tp-lab computer remove <kod>` bilgisayarın sunucuya erişimini keser ve açık bağlantılarını hemen kapatır. Program sonraki açılışta kodunu yeniden gösterir. SSH anahtarı tahtalarda kalır, ama tahtanın dışarıya açık bir SSH kapısı olmadığından tünelsiz işe yaramaz. Aynı yerel ağdaki Pardus tahtada SSH açıksa anahtar `authorized_keys` dosyasından da silinir.
- Bilgisayarı ele geçiren kişi, erişim kesilene kadar tahtalarda tam yetkilidir; oturum kilitli tutulur.
- Kurulum dosyası imzasızdır, Windows ilk açılışta uyarır. Program kendini güncellemez; yeni kurulum dosyası gerekir.
