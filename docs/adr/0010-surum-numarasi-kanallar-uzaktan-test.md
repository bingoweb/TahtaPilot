# ADR 0010: Dört haneli sürüm, sürekli yayın, test kanalı ve tahtada uzaktan test

- Durum: Kabul edildi
- Tarih: 2026-10-29
- İlgili: ADR 0009 (GitHub Releases ile otomatik güncelleme)

## Bağlam
Kullanıcı (2026-10-29) şunları istedi:
- **Sürekli yayın:** testlerden geçen kod hemen sürüm olarak yayımlanmalı.
- **Sürüm biçimi:** sürüm numarası `0.000` biçiminde, dört haneli olmalı. Numarayı önem derecesine göre Claude yönetmeli.
- **Uzaktan test:** kullanıcı sınıfındaki tahtayı açık bırakıp evden geliştirme yapabilmeli. Tahta yeni sürümü kendiliğinden kurmalı, testlerini çalıştırmalı ve sonucu kullanıcı evden görebilmeli. Bu "çok profesyonel" çalışmalı.

ADR 0009 güncellemeyi tasarladı (imzalı manifest, boştayken kurulum (ADR 0012 ile anında kuruluma döndü), geri dönüş). Ancak sürüm biçimini, sürekli yayını, test kanalını ve test sonuçlarının geri gelmesini kapsamıyordu.

> **Not (2026-10-30):** Kanallar (`test`/`stable`), test kanalı paketi ve elle kararlı yapma ADR 0012 madde 6 ile kaldırıldı; bütün tahtalar her sürümü aynı anda alır. Sürüm numaralama ve tahtanın kendi testi aynen geçerlidir.

> **Not (2026-12-19):** Madde 1 ve 2 (sürüm biçimi ve numaralama) yerine ADR 0032 geçerlidir.

## Karar

**1. Sürüm biçimi `A.BBB`.** Örnekler: `0.001`, `0.014`, `1.000`. Debian sürümü ve git etiketi aynıdır: `v0.014`. `A` ana sürümdür; `BBB` her zaman üç basamaktır.

**2. Numaralama Claude'un kurallarıyla, otomatik.** Yayın hattı her yayında son sürümden bir sonrakini hesaplar. Hangi adımın uygulanacağını commit'in son satırı belirler:

| Commit | Artış | Örnek |
|---|---|---|
| `Card: D<n>`, `Card: B<n>`, Claude'un `fix(...)` commit'i | `BBB` + 1 (düzeltme) | 0.014 → 0.015 |
| `Card: <faz>.<adım>` (özellik kartı) | `BBB` bir üst onluğa (yeni özellik) | 0.014 → 0.020 |
| `Sürüm: A.BBB` satırı (yalnız Claude) | Doğrudan o sürüm (ör. okul teslimi `1.000`) | 0.093 → 1.000 |

Yalnız `docs/` ya da `*.md` değiştiren gönderim (öneri commit'i de böyledir) yayın üretmez; ürün değişip değişmediğine yalnız dosyalar bakılarak karar verilir (2026-12-20). `BBB` 999'u aşarsa `A` bir artar.

**3. Sürekli yayın.** `main`'e gelen her push için GitHub Actions şunları yapar:
- tam kapıyı (`scripts/check.mjs`) ve Go yarış testlerini çalıştırır;
- geçerse ve değişiklik kod içeriyorsa paketi derler, imzalar ve `bingoweb/tahtapilot-releases`'e **ön sürüm** olarak yayımlar.

Kapıdan geçmeyen commit hiçbir zaman yayın olmaz.

**4. İki kanal:**

| Kanal | Ne alır | Ne zaman |
|---|---|---|
| `test` | Her ön sürüm | Yayımlandıktan en geç ~2 dk sonra |
| `stable` | Yalnız Claude'un denetimde "kararlı" yaptığı sürüm | ADR 0009'daki 30 dk düzeni |

Kanallar şöyle bulunur:
- `test` manifesti sabit `kanal-test` sürümündedir; her yayında üzerine yazılır.
- `stable` manifesti `releases/latest`'tedir.

Kanal tahtadaki `/etc/tahtapilot/channel` dosyasıyla seçilir; dosya yoksa kanal `stable`'dır. Test kanalına geçmek için tek tıkla kurulan küçük bir paket kullanılır: `tahtapilot-test-kanali`. Kaldırılınca tahta `stable`'a döner. Terminal gerekmez (§6.19).

**5. Tahtada uzaktan test.** Daemon yeni bir sürümle ilk kez açıldığında öz-test çalıştırır:
- sürüm ve commit tutarlılığı;
- kabuğun aynı sürümle bağlanması (3 dk içinde);
- sunucu bağlantısı;
- tahtadaki LibreOffice ile örnek Word dosyasını PDF'e çevirme;
- video ve ses çözme.

Daemon sonucu imzalı olarak sunucuya bildirir: `POST /v1/board/report`.

**6. Sonuç GitHub'da görünür.** Sunucu raporu alınca kaynak deposundaki ilgili commit'e bir GitHub **commit durumu** yazar: bağlam `tahta/<tahta kısa adı>`, sonuç ✅ ya da ❌ ve kısa açıklama. Kullanıcı evden GitHub'da her commit'in yanında sınıftaki tahtanın sonucunu görür. Raporlar sunucuda tahta başına son 50 kayıt olarak durur. Raporlarda kişisel veri, dosya içeriği ya da anahtar yoktur.

## Sonuçlar
- Geliştirme döngüsü şöyle işler:
  1. Commit gönderilir; CI ~10–15 dk sürer.
  2. Ön sürüm yayımlanır.
  3. Sınıftaki test kanalı tahtası ~2 dk içinde yeni sürümü kurar (yalnız tahta boştaysa).
  4. Tahta öz-testi ~3 dk sürer.
  5. Sonuç GitHub'da commit'in yanında görünür.
- Okuldaki diğer tahtalar yalnız Claude'un kararlı yaptığı sürümleri alır. Hatalı bir ön sürüm onlara ulaşmaz.
- Tahtanın açık ve öğretmen oturumunun açık kalması gerekir. Oturum kapalıysa öz-testin kabuk adımı ❌ verir; rapor bunu açıkça söyler.
- Kullanıcı bir kez iki GitHub jetonu oluşturur:
  - `TP_RELEASES_TOKEN`: yalnız sürüm deposuna yazma (CI için);
  - `TP_GITHUB_STATUS_TOKEN`: kaynak deposunda yalnız commit durumu yazma (sunucu için).
  
  Ayrıca imza anahtarını sır olarak ekler.
- GitHub Actions dakikaları özel depoda sınırlıdır (ayda 2000 dk). Bu yüzden derleme önbellekli yapılır ve yalnız kod değişikliğinde yayın üretilir.

## Değerlendirilen seçenekler
- **Her sürümü elle numaralamak:** "hemen yayın" isteğiyle çelişir; commit son satırından türetilen kural aynı önem derecesini otomatik uygular.
- **Tek kanal (her yayın her tahtaya):** okuldaki tahtalara denenmemiş kod gider; reddedildi.
- **Test sonucunu yalnız sunucuda bir sayfada göstermek:** giriş/şifre gerektirir; GitHub commit durumu zaten kullanıcının oturum açtığı yerdedir.
- **Öz-testi root güncelleme aracına yaptırmak:** imza anahtarı ve sunucu bağlantısı daemon'dadır; root araca ağ ve anahtar yetkisi vermek yüzeyi büyütür.
