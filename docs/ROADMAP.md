# Yol Haritası

Beş faz, dört kapı. Takvim yok, **kapı** var: bir faz ancak kapı ölçütlerinin hepsi sağlanıp kullanıcı onayladığında kapanır.
Her faz, sonraki hiç başlamasa bile kullanılabilir bir ürün bırakır.

Aktif faz ve sıradaki adım `docs/STATUS.md`'dedir.

> **Language (user decision 2026-10-29):** cards and every instruction for the agent are English. Cards still written in Turkish are being translated by Claude; until then their Turkish text is equally binding. Turkish appears only in UI strings (copied literally) and in chat with the user.

---

## Ürün hedefi ve yön (kullanıcı, 2026-10-29) — bütün kartların üstündedir

**Hedef:** Öğretmen cep telefonundan Pardus ETAP akıllı tahtaya **her türlü ders materyalini en kolay yoldan gönderir** ve gösterimi yerinden yönetir: PDF, Word, PowerPoint, Excel, fotoğraf/görsel, video, ses ve web adresi. Fotoğraf çekmek bu türlerden yalnız biridir; ana iş telefondaki herhangi bir ders dosyasını tahtada açmaktır. Bu iş kusursuz ve sorunsuz yapılır; 2026-12-14'ten beri sınıf araçları ve başka özellikler de eklenir (aşağıda "Kapsam").

**İçerik türleri ve tahtada açılış yolu** (ETAP 23'ün kendi kurduğu yazılımla; Docker ETAP 23 ölçümü `tools/etap-docker/RESULTS.md`):

| Tür | Kabul edilen dosyalar | Tahtada |
|---|---|---|
| PDF | `.pdf` | Sahne içinde pdf.js (saha p95 65 ms) |
| Word | `.docx` `.doc` `.odt` `.rtf` `.txt` | Tahtanın **kendi LibreOffice'i** ile PDF'e çevrilir, sonra pdf.js |
| PowerPoint | `.pptx` `.ppt` `.ppsx` `.odp` | LibreOffice → PDF (her slayt bir sayfa; slayt animasyonu yok, bilinçli sadelik) |
| Excel | `.xlsx` `.xls` `.ods` | LibreOffice → PDF |
| Görsel | `.jpg` `.jpeg` `.png` `.webp` `.gif` (iPhone HEIC telefonda JPEG'e çevrilir) | Sahne içinde görsel |
| Video | `.mp4` (H.264/AAC) `.webm` (VP8/VP9) `.mov` (iPhone, D69) | Sahne içinde `<video>` (WebKitGTK + GStreamer) |
| Ses | `.mp3` `.m4a` `.wav` `.ogg` | Sahne içinde `<audio>`, büyük oynat/duraklat |
| Web adresi | `http://` `https://` (YouTube, EBA, herhangi bir sayfa) | Tahtanın tarayıcısı, telefondan onayla (AGENTS.md §6.5) |

Dönüştürme **tahtada** yapılır: ETAP 23 her tahtaya LibreOffice kurar (`eta-cinnamon-desktop`), Türkçe yazı tipleri (`fonts-maarif`) tahtadadır; sunucuya ek yazılım ve dosya içeriği okuyan bir hizmet gerekmez.

**Değişmez kullanıcı koşulları** (her kart bunlara uyar; uymayan kart öneri olur):
1. **Giriş ve şifre yok.** Telefon bir kez tahtadaki QR ile tanınır (cihaz anahtarı, D5). Hesap, e-posta, SMS kodu ya da şifre hiçbir zaman sorulmaz.
2. **Uygulama kurulumu yok.** Kumanda telefonun **normal tarayıcı sekmesinde** eksiksiz çalışır (Android Chrome, iPhone Safari). "Ana ekrana ekle" ve Share Target yalnız isteğe bağlı kolaylıktır; hiçbir özellik ve hiçbir kapı ölçütü kuruluma bağlı olamaz.
3. **Öğretmenin kendi mobil verisi** kullanılır, MEB ağına bağlanılmaz (D9). Telefondan çıkan bayt az tutulur: görseller telefonda küçültülür (Adım 2.5), aynı içerik ikinci kez yüklenmez (Adım 2.2).
4. **Okul kimliği ve geliştirici.** Tahtada ve telefonda okulun logosu (tema paketi) ve "Geliştiren: Taylan Soylu" imzası görünür (Adım 1.15). İmza ve logo ders içeriğinin üstüne çıkmaz (UX §1.1).

**Günlük akış (hedef):**
1. Öğretmen tahtanın kenar tutamacından **"Telefonla bağlan"**a dokunur ve QR'ı telefon kamerasıyla okutur. Daha önce tanınmış telefon onay beklemeden doğrudan Canlı ekranına girer (Adım 1.8d). Telefonda sayfa zaten açıksa ya da kayıtlı sekme açılırsa aynı yere çıkılır.
2. Öğretmen **"Dosya gönder"**e dokunur ve telefondaki herhangi bir ders dosyasını seçer (İndirilenler, WhatsApp belgeleri, Drive, Galeri). İsterse **"Web adresi gönder"** ya da **"Fotoğraf çek"**i kullanır. İçerik tahtada kendiliğinden açılır (Adım 2.4).
3. Sayfa/slayt, yakınlaştırma, video/ses oynat-duraklat ve kapatma telefondan yönetilir.

**Saha raporundan (gerçek ETAP, 2026-10-27, `tools/etap-spike/RESULTS.md`) bağlayıcı dersler:**
- **TLS:** MEB ara katmanı TLS'yi açıp yeniden imzalar (`CN=fatihca … mebca`). Pinning yapılmaz; bütünlük Ed25519 imzasıyla sağlanır (D8, ADR 0006). Bu karar korunur.
- **Geçici 503:** Aynı Cloudflare alan adında bazı yollar ve ilk istekler cf-ray'siz `503 "MEB Erişim Engeli"` döndü, kısa süre sonra aynı yol geçti. Bu yüzden her tahta isteği **geçici 503'ü yeniden dener ve yedek uca geçer**.
- **WebSocket:** workers.dev yedeği bütün bekletmelerde geçti ama orada WebSocket geçmedi. Tahta tarafında hiçbir özellik WebSocket'e bağlı olamaz (D4).
- **Yeni bağlantı pahalı:** DNS ≈ 2 sn, TCP ≈ 2 sn sürüyor. Tahta HTTP istemcisi bağlantıları **yeniden kullanır** (tek `http.Client`, keep-alive). İçerik indirme de aynı istemciyle yapılır ve Range ile kaldığı yerden devam eder.
- **Ekran ve PDF:** Ekran 3840 × 2160, ölçek 2, kullanılabilir yükseklik 2040 (görev çubuğu 120 px). pdf.js sayfa geçişi p95 65 ms; PDF tahtada sorun değildir, darboğaz ağdır.
- **Docker ETAP 23 ölçümü (2026-10-29):** tahtanın LibreOffice'i Word'ü 1,2 sn'de, PowerPoint'i 0,9 sn'de doğru PDF'e çevirdi (Türkçe karakterler tam). WebM ve MP3 çözüldü; H.264 MP4 yalnız WebKit'in tavsiye ettiği `gstreamer1.0-libav` ile çözüldü (`tools/etap-docker/RESULTS.md`).
- **Ölçülmemiş risk:** İçeriğin (PDF/Office/JPEG/MP4, 1–50 MiB) MEB ara katmanından **inip inmediği henüz ölçülmedi**. Adım 1.16 bunu, tahtadaki LibreOffice dönüştürmesini ve video/ses çözümünü **gerçek tahtada** ölçer. Aynı denetimlerin Docker ETAP 23 sonuçları `tools/etap-docker/RESULTS.md`'dedir (ağ ve dokunmatik dışında her şey).

**Kapsam (kullanıcı, 2026-12-14, "Ve çok daha fazla özellik"):** Faz 3 (sınıf araçları) yeniden açıldı, Faz 4 (pilot hazırlığı) başladı, ölçüm ve sağlık kartları eklendi; Claude yeni özellikler de önerir. 2026-10-29'daki "çok gelişmiş değil" sınırı kalktı; içerik gönderimi yine önce gelir ve kusursuz kalır, her özellik ürün kurallarına uyar (giriş, şifre, kurulum, öğretmene ayar yaptırmak yok; öğrenci verisi tahtadan çıkmaz). Sınıf tahtası artık sürekli açıktır; kartların saha denetimleri laboratuvardan her an yapılabilir.

---

## Ajan çalışma döngüsü (her adım için aynı)

1. `docs/STATUS.md` → "Sıradaki adım"ı al. **Bir seferde tek adım.**
2. Adımın "Oku" listesindeki belgeleri oku.
3. Önce testi yaz (kırmızı). Sonra kodu yaz (yeşil). Sonra sadeleştir.
4. `pnpm check` tam hali geçsin.
5. `docs/STATUS.md`'yi güncelle: adım `[x]`, kanıt (test adı / komut çıktısı özeti), sıradaki adım.
6. Tek commit: `feat(<scope>): <adım no> <kısa açıklama>`.
7. Adımın "Kabul" maddesi saha gerektiriyorsa `[~]` işaretle ve kullanıcıdan kanıt iste. Kendi başına `[x]` yapma.

**Yeni dosya satır sonu (P-1 kararı, tüm kartlar):** Repo LF'dir (`.gitattributes`, `.editorconfig`). Talvora'da yeni dosya yalnız `talvora_apply_patch` Talvora biçimindeki `*** Add File: <yol>` bloğuyla oluşturulur ve başlığın **hemen altındaki satır** `*** Newline: lf` olur (içerik `+` satırlarından önce). Birleşik diff (`--- /dev/null`) ile yeni dosya oluşturma. `*** Newline:` yalnız Add File bloğunda geçerlidir; `*** Update File:` bloğunda yazılmaz — güncelleme mevcut dosyanın satır sonunu korur. Her yeni dosyadan sonra `talvora_read_source` ile `newline=lf` doğrulanır; yine `crlf` görünürse dosya silinir, öneri yazılır. `gofmt -w` veya başka bir biçimlendiriciyle dosya yeniden yazmak yasaktır.

Adım şablonu: **Dosyalar** (dokunulacak yerler) · **Yap** · **Yapma** · **Varlıklar** (`packages/assets`'ten kullanılacaklar) · **Kabul**.

İşaretler: `[ ]` yapılacak · `[x]` yapıldı · `[~]` kullanıcı/saha doğrulaması bekliyor.

---

## Faz 0 — İskelet ve keşif

**Amaç:** Teknoloji kararlarını gerçek ETAP tahtasında ve MEB ağında doğrulamak.

### Temel (iskeleti kuran tarafından yapıldı)
- [x] Repo iskeleti, `AGENTS.md`, `docs/`, ADR 0001–0006.
- [x] `contracts/` şemaları ve fixture'lar; Go + TS + ajv fixture doğrulaması.
- [x] `packages/core`: reducer (Faz 1 niyetleri), `SceneEngine`, `IntentLedger`, patch.
- [x] `internal/identity`, `internal/reqsign`, `internal/config`, uç nokta seçici, IPC iskeleti.
- [x] Sunucu: `/healthz`, `/v1/probe/hold`, `/v1/probe/ws`; Faz 1 uçları 501.
- [x] `cmd/tp-netprobe` ağ ölçüm aracı.
- [x] `packages/assets`: 38 ikon, 9 illüstrasyon, 17 animasyon sınıfı, uygulama ikonu, galeri.
- [x] Kumanda ve Sahne uygulama iskeletleri (yalnız yerel demo; ağ yok).
- [x] `pnpm check`, `scripts/guards.mjs`.

### Adım 0.1 — Geliştirme ortamı ve Tauri ikonları  [x]
- **Dosyalar:** `apps/sahne/src-tauri/icons/`
- **Yap:** `pnpm install`; `pnpm --filter @tahtapilot/sahne tauri icon ../../packages/assets/brand/png/app-icon-1024.png`; `pnpm check`.
- **Yapma:** İkonu elle çizme veya değiştirme.
- **Kabul:** `pnpm check` tam hali (cargo dahil) temiz.

### Adım 0.2 — VPS + Cloudflare Tunnel (kullanıcı yapar)
- **Dosyalar:** `infra/vps/*` (yalnız gerekiyorsa düzelt)
- **Yap:** Kullanıcıya `infra/vps/README.md` adımlarını uygulat; çıkan alan adını `docs/STATUS.md`'ye yaz.
- **Yapma:** VPS'e SSH ile bağlanma, kullanıcının yerine komut çalıştırma, VPS IP'sini repoya yazma.
- **Kabul:** `curl https://<tunnel-alan-adı>/healthz` → `ok:true` (kullanıcı çıktısı).

### Adım 0.3 — workers.dev yedek girişi (kullanıcı yapar)
- **Dosyalar:** `infra/edge-forwarder/wrangler.jsonc` (`TP_ORIGIN`)
- **Yap:** `TP_ORIGIN`'i ayarla; kullanıcı `pnpm --filter @tahtapilot/edge-forwarder run deploy` çalıştırır.
- **Yapma:** Worker'a doğrulama, önbellek, KV, log gibi **hiçbir** mantık ekleme.
- **Kabul:** `https://<ad>.workers.dev/healthz` → `ok:true`.

### Adım 0.4 — MEB ağı ölçümü [~]
- **Oku:** ADR 0006, `tools/etap-spike/README.md` §A
- **Yap:** `tp-netprobe` Linux binary'sini üret, kullanıcıya ver; rapor `RESULTS.md` §A'ya.
- [x] **0.4a:** `build-netprobe.mjs`, derleme entegrasyon testi ve beş adımlık `NETPROBE-KART.md`; USB paketi `tools/etap-spike/dist/` içinde üretilir.
- [x] **0.4b:** Gerçek ETAP raporu 2026-10-27 (`RESULTS.md` → 0.8b ikinci oturum): workers.dev'de `/healthz` ve 10/25/55/90 sn long-poll geçti.
- **Yapma:** Rapor gelmeden `TP_POLL_HOLD`'u veya uç nokta sırasını değiştirme.
- **Kabul [x]:** En az bir uç noktada `/healthz` tamam ve 25 sn long-poll kesilmiyor (ya da kesilme süresi kayıtlı).

### Adım 0.5 — Tauri deneme paketi [x]
- **Dosyalar:** `tools/etap-spike/build-sahne.sh` (yeni), gerekirse `apps/sahne/src-tauri/tauri.conf.json`
- **Yap:** Debian 12 Docker container'ında `pnpm --filter @tahtapilot/sahne tauri build` ile `.deb` üret. Betik Windows'tan `docker run` ile çağrılabilir olsun.
- **Yapma:** Sahne'ye yeni özellik ekleme. Avalonia'ya dönme. Wayland denemesi yapma.
- **Kabul:** `.deb` üretildi; temiz Debian 12 container'da `apt install ./x.deb` başarılı.
- **Kanıt:** `pnpm exec vitest run tools/etap-spike/build-sahne.test.ts` → gerçek Debian 12 amd64 derlemesi ve ayrı temiz Debian 12 kurulum/`ldd` kontrolü geçti. Çıktılar ve günlükler `tools/etap-spike/dist/sahne/` içinde (Git dışında).

### Adım 0.6 — Pencere davranışı sahada
- **Oku:** `tools/etap-spike/README.md` §B, `docs/UX.md` §2
- **Yap:** Kullanıcı `.deb`'i tahtaya kurar ve §B listesini doldurur.
- **Kabul [x]:** §B'nin tüm maddeleri geçti — gerçek ETAP raporları 2026-10-26/27; dokunuş fare olarak geldi, ADR 0008 ile kabul.

### Adım 0.7 — pdf.js sahada [~]
- **Dosyalar:** `tools/etap-spike/pdf/` (yalnız deneme sayfası; ürüne girmez)
- **Yap:** pdf.js (worker dahil) gömülü, ağsız bir deneme sayfası; Sahne'nin geliştirme menüsünden açılır.
- [x] **0.7a:** `tools/etap-spike/pdf/` sayfası, yerel worker / font / CMap / decoder kaynakları, 19 geçiş ölçümü ve rapor indirme; Sahne geliştirme menüsüne bağlı. Normal üretim derlemesinden çıkarılır; `VITE_ETAP_SPIKE=1` saha paketi üretir.
- [x] **0.7b:** Gerçek ETAP raporları 2026-10-26/27: gömülü 20 sayfalık PDF, 19 geçiş, en uzun 65 ms; yalnız yerel kaynak (CSP self-only) kullanıldığından ağ kapatılmadı (`RESULTS.md` → Kapı 0 değerlendirmesi).
- **Yapma:** pdf.js'i CDN'den yükleme (AGENTS.md §6.12).
- **Kabul [x]:** 20 sayfalık PDF'te sayfa geçişi < 300 ms.

### Adım 0.8 — Tek uygulamada ayarsız saha testleri [x]
- **Kullanıcı kararı (onaylandı, denetim 2026-10-17-03; kalıcı kural AGENTS §6.19):** Ayrı saha paketleri ve elle doldurulan kartlar yerine tek uygulama, test düğmeleri ve otomatik tek rapor. Bundan sonraki saha testleri de aynı merkeze eklenir.
- **Dosyalar:** `apps/sahne/src/dev/FieldCenter.tsx`, `FieldStage.tsx`, `AutoPdf.tsx`, rapor/kanıt modelleri; Rust'ta yalnız sabit Go yardımcısı, pencere ve rapor dosyası köprüsü; `internal/fieldtests/`; `tools/etap-spike/saha/` ve tek `.deb` üretimi.
- **Yap:** Ortam/model/tarih otomatik; gömülü hedefler ve 20 sayfalık PDF; ağ/pencere/dokunmatik/PDF düğmeleri; her aşamada Masaüstü'ne aynı rapor. Fiziksel/görsel adımlar yalnız uygulama içindeki kısa kontrollerle kaydedilir.
- **Yapma:** Kullanıcıdan URL/token/ayar, örnek PDF, terminal komutu veya Markdown tablosu isteme. Eksik/sahte/fare kanıtını saha kabulü sayma (istisna: ADR 0008 — Decenta S24 ETAP'ta güvenilir fare olayı + `good` gözlem kabul). Başka projenin sunucusunu TahtaPilot backend'i olarak kullanma.
- **Kabul:** Tek paket üretildi, Debian 12'de kuruldu; gerçek yerel Tauri → Go → otomatik rapor ve WebKit PDF akışı doğrulandı; `pnpm check` tam hali temiz. Gerçek ETAP raporu/Kapı 0 ayrıca kullanıcıdan beklenir.

### Kapı 0 beklerken izinli ön çalışma
Saha sonuçları gelene kadar ajan boş kalmasın diye **yalnız** Faz 1'in sahadan bağımsız Adım 1.1, 1.2 ve 1.3'ü yapılabilir. Bunlar ağ ölçümüne ve pencere kararına bağlı değildir. Başka hiçbir Faz 1 adımı Kapı 0 onayından önce başlamaz.

### Denetim 2026-10-17-03 — D1: kayıt kesintisinde hizmet sürekliliği [x]
- **Kaynak:** `docs/audits/2026-10-17-03.md` B-1 ve STATUS D1. Mevcut Adım 1.3'ün hata düzeltmesidir; Kapı 0 veya sonraki faz özelliklerini açmaz.
- **Dosyalar:** `internal/board/daemon.go`, `enroll.go`, testleri; kayıt durumunu ve ilk dinlemeyi bildirmek için `ipc.go`'da dar kapsamlı ek.
- **Yap:** IPC ağdan önce dinler; kabuğa kayıtsız/kayıtlı durum bildirilir. Geçici hatalarda aynı kimlikle içeriden yeniden deneme, 1–60 saniye taban üstel bekleme ve ±%20 jitter. Yapılandırma hataları süreç hatasıdır; HTTP 401/403 tek logla yeniden denemeyi durdurur, IPC açık kalır. İptalde temiz kapanış.
- **Yapma:** systemd `Restart`/`StartLimit*` değiştirmek; yeniden denemede kimlik değiştirmek; 1.4 taşıyıcısını başlatmak.
- **Kanıt:** Önce kapalı sunucuda `Run`'ın çıktığı kırmızı test; sonra en az üç başarısız denemeyi takiben açılan sunucuya kayıt, önceden dinleyen gerçek Unix soketi, aynı kimlikle yedek uçtan toparlanma, 401/403 ve <1 sn iptal testleri geçti. Windows `go test -race ./internal/board/`, yetkisiz Debian 12'de CGO'suz tahta testleri, Linux vet/daemon derlemesi ve tam `pnpm check` temiz.

### Denetim 2026-10-17-03 — D2: replay önbelleği ve açılış eşiği [x]
- **Kaynak:** `docs/audits/2026-10-17-03.md` B-3 ve STATUS D2; Adım 1.2'nin denetim düzeltmesidir.
- **Dosyalar:** `internal/server/authcache.go`, başlangıç anını alan `server.go`, sunucu testleri ve `docs/SECURITY.md` §3.
- **Yap:** Min-heap ile yalnız süresi dolmuş kayıtları temizle; 6 dakika/son an dahil saklama, 16.384 canlı kayıt sınırı ve doluyken 503 aynen kalır. Bu sunucu örneğinin açılışından eski imza zamanı 401 üretir; istemci yeni zamanla yeniden imzalar. Açılış eşiğinin ileri tarihli istekler için sınırı SECURITY ve STATUS'ta belirtilir.
- **Yapma:** Saat penceresini büyütmek, canlı kaydı atmak veya kapasite sınırını kaldırmak.
- **Kanıt:** Yeniden başlatmada aynı imzayı kabul eden kırmızı test; 1 sn ve aynı saniye içindeki 500 ms yeniden başlatmada ret, yeni zamanla kabul, sınır/doluluk/sırasız süre sonu testleri geçti. Windows yarış testi ve yetkisiz Debian 12'de CGO'suz sunucu testleri temiz. 16.384 canlı kayıtta yinelenen kontrol benchmark'ı yaklaşık 207 µs → 0,04 µs; tek süre sonu + yeni kayıt yaklaşık 0,86 µs (yerel örnek, HTTP/DB maliyeti hariç).

### Denetim 2026-10-17-03 — D3: denetim aracında test atlama eşleşmesi [x]
- **Kaynak:** `docs/audits/2026-10-17-03.md` B-5 ve STATUS D3; korumalı `scripts/audit.mjs` dosyasının yalnız 81. satırı için izinlidir.
- **Yap:** `xit` ve `xdescribe` desenlerinin başına `\b` ekle; `process.exit(2)` ve başka tanımlayıcıların içindeki parçalar test atlama sayılmasın.
- **Yapma:** Betiğin başka satırını veya koruma kurallarını değiştirmek; gerçek test atlama denetimini kaldırmak.
- **Kanıt:** Önce gerçek betiğin yalıtılmış geçici Git deposundaki raporunda `process.exit(2)` sahte pozitifi kırmızıydı. Düzeltmeden sonra altı olgu geçti: `exit` ve önekli tanımlayıcılar temiz; gerçek `xit`, `xdescribe`, `it.skip` ve `t.Skip` hâlâ yakalanır. Geçici depo/dosyalar silindi; `node --check` ve tam `pnpm check` temiz. Betikte yalnız tek satır değişti.

### Denetim 2026-10-17-03 — D4: sunucu açık anahtarı paketle gelir [x]
- **Kaynak:** STATUS D4 ve kabul edilmiş ADR 0007; ADR 0006 madde 3'e bu güven kaynağı eklendi.
- **Dosyalar:** `internal/config/config.go`, `internal/board/enroll.go` ve testleri; `packaging/server-pubkey.txt`, Debian hazırlayıcısı/şablonu, Tauri paketleme kancası ve `.deb` üretim/testleri; SECURITY, PROTOCOL, ARCHITECTURE.
- **Yap:** `TP_SERVER_PUBKEY` zorunlu, kanonik base64url 32 bayt. Yanıt ve yerel kayıt anahtarı ham baytlarda sabit zamanlı karşılaştırılır; uyuşmazlıkta yeni kayıt dosyası/anahtar benimseme yok. Paket anahtarı otomatik `board.env` içine gömer; eksik/geçersiz girdide üretim başarısız olur. Gerçek sunucu doğrulanana kadar dosya **GELİŞTİRME** uyarılıdır; gerçek anahtar 0.2'de geliştirici tarafından yalnız okunarak güncellenir.
- **Yapma:** TLS pinning, özel CA veya TLS denetimini kapatmak; kullanıcıya anahtar/ayar girişi yaptırmak; 1.12 son ürün paketleyicisini/1.4 taşıyıcısını erkenden uygulamak.
- **Kanıt:** Yanlış anahtar ve çevrimdışı eski kayıt önce kırmızıydı; eksik/bozuk anahtarda ağ/disk öncesi hata, doğru anahtarda kayıt, uyuşmazlıkta dosya yok/değişmez ve birleşik yanlış boardId+anahtar kalıcı hatası testleri geçti. 11 paket hazırlama testi, Windows yarış testi, yetkisiz Debian 12 Go testleri, strict TS ve tam `pnpm check` temiz. Gerçek Debian 12 `.deb` üretimi ve temiz kurulum/X11/WebKit testi gömülü anahtarı ve tek raporu doğruladı. Bu geliştirme kanıtıdır; gerçek sunucu/ETAP/Kapı 0 kabulü değildir.

### Kapı 0
1. **Ağ:** Adım 0.4 kabulü.
2. **Pencere:** Adım 0.6 kabulü.
3. **PDF:** Adım 0.7 kabulü.
4. `pnpm check` temiz.

**Başarısızlık:** Ağ başarısızsa → DUR, kullanıcıya rapor. Pencere başarısızsa → ADR 0002 "Geri dönüş" (kullanıcı onayıyla).

---

## Faz 1 — Bağlantı ve içerik gönderimi (ilk okul teslimi)

**Amaç:** Öğretmen telefonu (mobil veri) MEB ağındaki tahtaya kopmadan bağlanır ve **her türlü ders materyalini gönderip yönetir**. İlk okul teslimi ürünün asıl işini yapar (kullanıcı kararı, 2026-10-29: içerik gönderimi ayrı bir faza bırakılmaz). Eski Faz 2 kartları (2.1–2.5, 2.7) bu fazın kuyruğundadır.
**Ön koşul:** Kapı 0 geçti.

### Faz 1 — General acceptance rules (every card, Classroom/Talvora style)
These rules apply to every card and are not repeated in the cards; if a card's own text contradicts them, the card wins.
- **Language (user decisions 2026-10-29):** everything between Claude and the agent is English: cards, proposals, STATUS entries, code, comments, logs. Commit messages and every text published on GitHub are Turkish in the developer's own voice (AGENTS.md §8: short plain subject, no `feat(...)` prefix, no lists, no AI/tool names, last line `Card: <ID>`). Only two things are Turkish: (1) every text the board or the phone shows, which lives in `packages/theme/src/strings.ts` and is copied **character for character** from the card, and (2) the agent's chat report to the user. Turkish UI text follows TDK spelling and grammar: typographic quotes “…”, a suffix after a quoted word is written without an apostrophe (“Onayla”ya), proper nouns take an apostrophe (Cloudflare’e), the ellipsis is the single character …, units `MB`, `dk`, `sn`, the percent sign before the number (%45), and the informal second person singular throughout (dokun, gönder). Never translate, reword or "fix" a Turkish string yourself; if one looks wrong, write a finding.
- **Order:** take the first `[ ]` card in the STATUS agent queue; one card per message; stop and report when done. The queue is written in advance; there is no audit after every card. Claude audits several commits at a time; fixes enter the **top** of the queue as `D<n>` cards.
- **Tests first:** write the tests named in Kabul/Acceptance first and see them fail, then the code.
- **Gate:** full `check.mjs`, last line `Hepsi geçti.`; for Go changes also `go test -race -count=1` on the card's packages and Linux `go vet` (CGO_ENABLED=0). GitHub Actions `ci` runs the same gate on Linux after every push; a red CI run on your commit is a blocker you report.
- **Values:** every observable value in a card (names, signatures, HTTP codes, error/log text, durations, limits, file names/permissions, frame fields, Turkish text) is literal; code blocks are literal. Anything observable a card does not specify → proposal (AGENTS.md 6–7).
- **Visuals (AGENTS.md 9–10c):** only `packages/assets` (at the place ASSETS.md names) and `packages/theme` tokens (D10). New CSS classes go into the app's existing CSS file with its prefix (`k-` phone, `s-`/`h-` stage, `tp-` shared scenes).
- **Security:** signatures, replay cache, rate limits, validation and the peer policy are never loosened. Keys, tokens, invites, `pairingId`s and envelope contents are never logged.
- **Public text (user decision 2026-10-29):** release notes, the release page, package descriptions, field-app texts and anything else published must never mention Cloudflare, `workers.dev`, tunnels, the MEB filter or how the board reaches the server. Describe what the product does for the teacher, never the network path.
- **Records:** STATUS queue line `[x]` + one-sentence evidence, a Log entry (newest first, ≤ 8 lines, ends with `Filled gaps: <minor layout choices or none>`), and in ROADMAP the card heading gets ` [x]` plus one `- **Evidence:** …` line. Each as a **separate small** `talvora_apply_patch` call; if a record patch is rejected, verified code is not reverted and the rejected item goes to "Findings for Claude" (P-3).
- **Visual checks:** cards whose acceptance needs a screen end as `[~] visual check pending (Claude)`; field cards as `[~]` plus a "User queue" line.

### Adım 1.1 — Sunucu veri katmanı [x]
- **Dosyalar:** `internal/server/store/` (yeni), `internal/server/store/migrations/*.sql`
- **Yap:** `modernc.org/sqlite`; WAL modu; sıralı migration'lar (`0001_init.sql`); tablolar: `boards(id, public_key, name, enrolled_at, last_seen_at)`, `devices(id, board_id, public_key, name, approved_at, revoked_at)`, `invites(id, board_id, expires_at, used_at)`, `pairings(id, board_id, device_public_key, device_name, status, created_at)`, `leases(id, board_id, device_id, granted_at, last_heartbeat_at, ended_at, end_reason)`, `queue(board_id, seq, envelope, created_at)`.
- **Yapma:** ORM ekleme. Öğrenci adı, IP adresinin tamamı veya içerik saklayan kolon açma.
- **Kabul:** Migration testleri (boş DB → son şema; ikinci çalıştırma no-op).
- **Kanıt:** `go test -v ./internal/server/store` → 8 ana / 15 alt test; boş DB, yeniden açılış/veri korunması, migration sırası/no-op/rollback ve ilişki kuralları temiz. CGO'suz Linux test binary'si yetkisiz kullanıcıyla temiz Debian 12'de aynı testleri geçti; `GOOS=linux go vet ./...` ve tam `pnpm check` temiz. HTTP bağlantısı sonraki adımlardadır; Kapı 0 kapanmadı.

### Adım 1.2 — Tahta kaydı ve imza doğrulama [x]
- **Oku:** `docs/SECURITY.md` §3, §4.1
- **Dosyalar:** `internal/server/boardauth.go`, `internal/server/keys.go`
- **Yap:** `POST /v1/board/enroll` (aktivasyon kodu sabit-zaman karşılaştırma + açık anahtar). Sunucunun kendi Ed25519 anahtarı (`TP_DB` yanında, 0600); enroll yanıtında sunucu açık anahtarı. Middleware: `internal/reqsign.Verify` + tekrar (replay) önbelleği (board, time, sig) 6 dk. Hız sınırı için istemci IP'si = `CF-Connecting-IP` başlığı (sunucu yalnız Tunnel'dan erişilebilir olduğu için güvenilir).
- **Yapma:** TLS'e güvenen kısayol; imzasız tahta isteğine 2xx.
- **Kabul:** İmzasız, yanlış imzalı, saat farkı 181 sn, tekrar edilen istek → 401 (tablo testleri).
- **Kanıt:** Windows'ta 17 ana / 18 alt sunucu testi, yetkisiz temiz Debian 12'de CGO'suz aynı testler + Linux izin/symlink kontrolleri (18 ana / 20 alt) geçti. Ortak kayıt fixture'ları Go/TS'de; TS protokol 31 test temiz. Linux vet/derleme ve tam `pnpm check` geçti. Kayıt sonrası diğer tahta uçları yalnız imza doğrulamasını tamamlar, halen 501 döner; sonraki adımlar başlamadı.

### Adım 1.3 — Tahta enroll istemcisi [x]
- **Dosyalar:** `internal/board/enroll.go`
- **Yap:** Kimlik zaten diskte (`identity.LoadOrCreate`); enroll; sunucu açık anahtarını `server_key.json`'a atomik yaz; tekrar başlatmada enroll atlanır.
- **Yapma:** Kimliği enroll'dan sonra yazmak; aktivasyon kodunu loglamak.
- **Kabul:** `httptest` sunucusuyla: ilk açılış enroll eder, ikinci açılış etmez; çökme sonrası aynı anahtarla tekrar dener.
- **Kanıt:** `httptest` ile ilk kayıt ve çevrimdışı yeniden açılış, yanıt kaybı/yerel yazma hatası sonrası aynı kimlikle tekrar ve gerçek daemon iki açılış testi geçti. Kayıt/sağlık yönlendirmeleri engelli; başka ürünün HTTP 200 yanıtı kabul edilmez. CGO'suz tahta testleri yetkisiz temiz Debian 12'de 19 ana / 28 alt test geçti; Linux vet/daemon derlemesi ve tam `pnpm check` temiz. Kapı 0 halen açık; 1.4 başlamadı.

### Adım 1.4 — Long-poll taşıyıcı (iki taraf) [x]
- **Neden:** Tahta MEB ağından yalnız dışarı bağlanabilir (D4, ADR 0004). Telefondan gelen niyetler sunucu kuyruğunda bekler; tahta onları `GET /v1/board/poll` ile alır, kendi çıktısını (`ack`/`state`) `POST /v1/board/events` ile gönderir. MEB TLS'i açtığı için (ADR 0006) sunucu yanıtları da imzalanır. Bu adım yalnız taşıyıcıyı ve sunucu uçlarını kurar; daemon'a bağlama 1.5'tedir.
- **Oku:** ADR 0004, ADR 0006 §3–4, `docs/PROTOCOL.md` §2, §7, §9, `docs/SECURITY.md` §3, `tools/etap-spike/RESULTS.md` → "0.8b — İkinci ETAP oturumu".
- **Saha girdisi (Kapı 0, `RESULTS.md` 2026-10-27):** MEB filtresi ilk görülen URL'lere geçici "MEB Erişim Engeli" 503'ü dönebilir. Tahta tek bir 503'ü kalıcı hata saymaz; geri çekilerek yeniden dener ve sıradaki uca (workers.dev) geçer. Yol sabit kalır (`/v1/board/poll`); yol başına rastgele parça eklenmez.
- **P-1 (2026-10-27):** Bu karttaki "(yeni)" dosyaların hepsi "Ajan çalışma döngüsü" altındaki **Yeni dosya satır sonu** kuralıyla oluşturulur (`*** Add File:` + hemen altında `*** Newline: lf`). Önceki denemenin testleri geçmişti; tek engel CRLF'ti.
- **Dosyalar:**
  - `internal/protocol/board.go` (yeni) — paylaşılan HTTP tipleri ve yanıt imzası kanonik metni.
  - `internal/server/store/migrations/0002_queue_seq.sql` (yeni).
  - Mevcut testlerde **kasıtlı** değişiklikler (yalnız aşağıdaki "Mevcut testler" bloğundakiler): `internal/server/boardauth_test.go`, `internal/server/enrollment_test.go`, `internal/server/store/store_test.go`, `internal/server/store/migrate_test.go`.
  - `internal/server/queue.go` (yeni) — `pollHub`, `eventSink`, `Enqueue`.
  - `internal/server/poll.go` (yeni) — `handlePoll`, `handleEvents`, `readQueue`, `writeSigned`.
  - `internal/server/server.go` — `Server` alanları (`hub`, `events`), `New` içinde `events: discardEvents{}`, iki rota.
  - `internal/board/transport.go` — `LongPoll` uygulaması, `PollRetryDelay`.
  - `internal/board/endpoints.go` — `Skip` yöntemi.
  - Testler: `internal/server/poll_test.go` (yeni), `internal/board/transport_test.go` (yeni), `internal/e2e/longpoll_test.go` (yeni, yalnız test paketi `e2e`).
  - Belgeler: `docs/PROTOCOL.md` (§7.1 yeni, §9 son madde), `docs/SECURITY.md` (§3 sonuna "Sunucu yanıt imzası"), `docs/STATUS.md`, bu kart.

- **Yap — sözleşme (birebir):**
  - Poll: `GET /v1/board/poll?cursor=N`. `N` ondalık, baştaki sıfırsız, `0 ≤ N ≤ 2^53−1`; tek `cursor` parametresi. Aksi halde **400** `{"error":"bad_cursor"}` (imzasız).
  - `N` = tahtanın teslim aldığı son `seq`. Sunucu her poll'un başında `seq ≤ N` kayıtlarını siler (onay budur), sonra `seq > N` kayıtları sıra ile en çok **64** tane döner. Kayıt yoksa `TP_POLL_HOLD` kadar ya da yeni kayıt gelene kadar bekler, sonra bir kez daha okur.
  - **200** gövde: `{"cursor":<son seq ya da N>,"envelopes":[<zarf>,…]}`; boşta `"envelopes":[]` (asla `null`).
  - `N` > tahtanın `queue_seq` değeri → **409** `{"error":"cursor_ahead","cursor":<queue_seq>}` (imzalı). Tahta imleci **0** yapar.
  - Events: `POST /v1/board/events`, gövde `{"envelopes":[…]}`, 1–32 zarf, her biri `protocol.Decode` ile geçerli ve `kind` yalnız `ack` veya `state`; bilinmeyen alan yok. Aksi halde **400** `{"error":"bad_envelope"}` ve hiçbir zarf iletilmez. Başarı: **204**, gövdesiz, imzalı. Gövde sınırı mevcut ara katmanın 64 KiB'idir (413).
  - Kuyruğa yalnız `intent` ve `sync` zarfı girer; tahta başına en çok **1024** bekleyen kayıt.
  - **Sunucu yanıt imzası:** 200, 204 ve 409 yanıtlarında `X-TP-Server-Sig: base64url(ed25519_sign(server_key, CANON))`, `CANON = "tahtapilot-response-v1\n" METHOD "\n" REQUEST_URI "\n" X-TP-Time(isteğin) "\n" STATUS "\n" hex(sha256(body))`. İstek yolu ve zamanı imzaya girdiği için eski bir yanıt başka bir poll'a yeniden oynatılamaz. 4xx/5xx (409 hariç) imzasızdır; tahta onların gövdesine güvenmez. Tüm yanıtlarda `Cache-Control: no-store`.

- **Tam uygulama — `internal/protocol/board.go`:**
  ```go
  package protocol

  import (
  	"crypto/sha256"
  	"encoding/hex"
  	"encoding/json"
  	"strconv"
  	"strings"
  )

  // HTTP messages between the board daemon and the server (Adım 1.4). They wrap
  // envelopes; they are not envelopes themselves.
  const (
  	HeaderServerSig   = "X-TP-Server-Sig"
  	MaxPollEnvelopes  = 64
  	MaxEventEnvelopes = 32
  	MaxEventsBody     = 64 * 1024
  	MaxPollBody       = 1 << 20
  	MaxCursor         = 1<<53 - 1
  )

  type PollResponse struct {
  	Cursor    int64             `json:"cursor"`
  	Envelopes []json.RawMessage `json:"envelopes"`
  }

  type EventsRequest struct {
  	Envelopes []json.RawMessage `json:"envelopes"`
  }

  type CursorAhead struct {
  	Error  string `json:"error"`
  	Cursor int64  `json:"cursor"`
  }

  // ResponseCanonical is the byte string the server signs for a board response.
  // It binds the response to the exact signed request (path, query and time).
  func ResponseCanonical(method, requestURI, requestTime string, status int, body []byte) []byte {
  	sum := sha256.Sum256(body)
  	return []byte("tahtapilot-response-v1\n" + strings.ToUpper(method) + "\n" + requestURI + "\n" +
  		requestTime + "\n" + strconv.Itoa(status) + "\n" + hex.EncodeToString(sum[:]))
  }
  ```

- **Tam uygulama — `0002_queue_seq.sql`:**
  ```sql
  ALTER TABLE boards ADD COLUMN queue_seq INTEGER NOT NULL DEFAULT 0;
  ```
  `queue_seq` tahta başına hiç geri gitmeyen sayaçtır; kuyruk boşalsa veya sunucu yeniden başlasa da `seq` tekrar kullanılmaz.

- **Tam uygulama — `internal/server/queue.go`:**
  ```go
  package server

  import (
  	"context"
  	"database/sql"
  	"encoding/json"
  	"errors"
  	"sync"

  	"github.com/taylansoylu/tahtapilot/internal/protocol"
  )

  // MaxQueuedPerBoard bounds undelivered envelopes per board.
  const MaxQueuedPerBoard = 1024

  var (
  	ErrUnknownBoard = errors.New("unknown board")
  	ErrQueueFull    = errors.New("board queue full")
  	ErrBadEnvelope  = errors.New("envelope not allowed in board queue")
  )

  // pollHub wakes long-polls when a board's queue grows. Waiting never holds a
  // database connection (SetMaxOpenConns(1), audit B-4).
  type pollHub struct {
  	mu      sync.Mutex
  	waiters map[string]chan struct{}
  }

  func (h *pollHub) wait(board string) <-chan struct{} {
  	h.mu.Lock()
  	defer h.mu.Unlock()
  	if h.waiters == nil {
  		h.waiters = make(map[string]chan struct{})
  	}
  	ch, ok := h.waiters[board]
  	if !ok {
  		ch = make(chan struct{})
  		h.waiters[board] = ch
  	}
  	return ch
  }

  func (h *pollHub) notify(board string) {
  	h.mu.Lock()
  	defer h.mu.Unlock()
  	if ch, ok := h.waiters[board]; ok {
  		close(ch)
  		delete(h.waiters, board)
  	}
  }

  // eventSink receives ack/state envelopes from boards. Adım 1.10 replaces the
  // discard sink with the controller fan-out.
  type eventSink interface {
  	Publish(boardID string, envs []json.RawMessage)
  }

  type discardEvents struct{}

  func (discardEvents) Publish(string, []json.RawMessage) {}

  // Enqueue appends an intent or sync envelope to a board's queue and wakes its long-poll.
  func (s *Server) Enqueue(ctx context.Context, boardID string, env []byte) (int64, error) {
  	decoded, err := protocol.Decode(env)
  	if err != nil || (decoded.Kind != protocol.KindIntent && decoded.Kind != protocol.KindSync) {
  		return 0, ErrBadEnvelope
  	}
  	tx, err := s.db.BeginTx(ctx, nil)
  	if err != nil {
  		return 0, err
  	}
  	defer func() { _ = tx.Rollback() }()
  	var pending int
  	if err := tx.QueryRowContext(ctx, "SELECT COUNT(*) FROM queue WHERE board_id = ?", boardID).Scan(&pending); err != nil {
  		return 0, err
  	}
  	if pending >= MaxQueuedPerBoard {
  		return 0, ErrQueueFull
  	}
  	var seq int64
  	err = tx.QueryRowContext(ctx, "UPDATE boards SET queue_seq = queue_seq + 1 WHERE id = ? RETURNING queue_seq", boardID).Scan(&seq)
  	if errors.Is(err, sql.ErrNoRows) {
  		return 0, ErrUnknownBoard
  	}
  	if err != nil {
  		return 0, err
  	}
  	if _, err := tx.ExecContext(ctx, "INSERT INTO queue (board_id, seq, envelope, created_at) VALUES (?, ?, ?, ?)",
  		boardID, seq, env, s.now().Unix()); err != nil {
  		return 0, err
  	}
  	if err := tx.Commit(); err != nil {
  		return 0, err
  	}
  	s.hub.notify(boardID)
  	return seq, nil
  }
  ```

- **Tam uygulama — `internal/server/poll.go`:**
  ```go
  package server

  import (
  	"context"
  	"crypto/ed25519"
  	"encoding/base64"
  	"encoding/json"
  	"net/http"
  	"strconv"
  	"time"

  	"github.com/taylansoylu/tahtapilot/internal/protocol"
  	"github.com/taylansoylu/tahtapilot/internal/reqsign"
  )

  func (s *Server) handlePoll(w http.ResponseWriter, r *http.Request) {
  	board := authenticatedBoard(r)
  	raw := r.URL.Query()["cursor"]
  	if len(raw) != 1 {
  		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
  		return
  	}
  	cursor, err := strconv.ParseInt(raw[0], 10, 64)
  	if err != nil || cursor < 0 || cursor > protocol.MaxCursor || strconv.FormatInt(cursor, 10) != raw[0] {
  		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_cursor"})
  		return
  	}
  	var head int64
  	if err := s.db.QueryRowContext(r.Context(), "SELECT queue_seq FROM boards WHERE id = ?", board).Scan(&head); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	if cursor > head {
  		body, _ := json.Marshal(protocol.CursorAhead{Error: "cursor_ahead", Cursor: head})
  		s.writeSigned(w, r, http.StatusConflict, body)
  		return
  	}
  	if _, err := s.db.ExecContext(r.Context(), "DELETE FROM queue WHERE board_id = ? AND seq <= ?", board, cursor); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	wake := s.hub.wait(board) // before reading: an enqueue after the read still wakes us
  	resp, err := s.readQueue(r.Context(), board, cursor)
  	if err == nil && len(resp.Envelopes) == 0 {
  		timer := time.NewTimer(s.cfg.PollHold)
  		defer timer.Stop()
  		select {
  		case <-r.Context().Done():
  			return
  		case <-timer.C:
  		case <-wake:
  		}
  		resp, err = s.readQueue(r.Context(), board, cursor)
  	}
  	if err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	body, err := json.Marshal(resp)
  	if err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	s.writeSigned(w, r, http.StatusOK, body)
  }

  // readQueue never keeps rows open after it returns, so the hold does not pin
  // the single database connection.
  func (s *Server) readQueue(ctx context.Context, board string, cursor int64) (protocol.PollResponse, error) {
  	rows, err := s.db.QueryContext(ctx, "SELECT seq, envelope FROM queue WHERE board_id = ? AND seq > ? ORDER BY seq LIMIT ?",
  		board, cursor, protocol.MaxPollEnvelopes)
  	if err != nil {
  		return protocol.PollResponse{}, err
  	}
  	defer rows.Close()
  	out := protocol.PollResponse{Cursor: cursor, Envelopes: []json.RawMessage{}}
  	for rows.Next() {
  		var seq int64
  		var env []byte
  		if err := rows.Scan(&seq, &env); err != nil {
  			return protocol.PollResponse{}, err
  		}
  		out.Cursor = seq
  		out.Envelopes = append(out.Envelopes, json.RawMessage(env))
  	}
  	return out, rows.Err()
  }

  func (s *Server) handleEvents(w http.ResponseWriter, r *http.Request) {
  	board := authenticatedBoard(r)
  	bad := func() { writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_envelope"}) }
  	var req protocol.EventsRequest
  	dec := json.NewDecoder(r.Body)
  	dec.DisallowUnknownFields()
  	if err := dec.Decode(&req); err != nil || dec.More() || len(req.Envelopes) == 0 || len(req.Envelopes) > protocol.MaxEventEnvelopes {
  		bad()
  		return
  	}
  	for _, raw := range req.Envelopes {
  		env, err := protocol.Decode(raw)
  		if err != nil || (env.Kind != protocol.KindAck && env.Kind != protocol.KindState) {
  			bad()
  			return
  		}
  	}
  	s.events.Publish(board, req.Envelopes)
  	s.writeSigned(w, r, http.StatusNoContent, nil)
  }

  func (s *Server) writeSigned(w http.ResponseWriter, r *http.Request, status int, body []byte) {
  	canon := protocol.ResponseCanonical(r.Method, r.URL.RequestURI(), r.Header.Get(reqsign.HeaderTime), status, body)
  	h := w.Header()
  	h.Set(protocol.HeaderServerSig, base64.RawURLEncoding.EncodeToString(ed25519.Sign(s.key.Private, canon)))
  	h.Set("Cache-Control", "no-store")
  	if len(body) > 0 {
  		h.Set("Content-Type", "application/json")
  	}
  	w.WriteHeader(status)
  	_, _ = w.Write(body)
  }
  ```

- **Tam uygulama — mevcut testler (kasıtlı; başka satıra dokunma):** `poll` ve `events` artık 501 dönmediği için "imzalı istek işleyiciye ulaştı = 501" yoklamaları hâlâ 501 olan `POST /v1/board/invite`'a taşınır; 0002 migration'ı sürümü 2 yapar.
  - `boardauth_test.go` → `signed()` yardımcısında `httptest.NewRequest("POST", "/v1/board/events", …)` → `"/v1/board/invite"`. Aynı dosyada tablo satırı `{"tampered path", 0, func(r *http.Request) { r.URL.Path = "/v1/board/invite" }, 401}` → `r.URL.Path = "/v1/board/events"`.
  - `enrollment_test.go` → `TestSignedQueryAndBodyLimit`: `r.Method = "GET"` → `"POST"`, `r.URL.Path = "/v1/board/poll"` → `"/v1/board/invite"` (`RawQuery = "cursor=7"` aynı kalır).
  - `store_test.go` → beklenen kolonlar `"boards": {"id", "public_key", "name", "enrolled_at", "last_seen_at", "queue_seq"}`; `PRAGMA user_version` beklentisi `"2"`; konumsal `INSERT INTO boards VALUES (…, 1, NULL)` satırlarının sonuna `, 0` eklenir (üç yer).
  - `migrate_test.go` → `TestMigrationsOrderedAndIdempotent`: kaynağa gerçek `migrations/0002_queue_seq.sql` (`fs.ReadFile(migrations, …)`) eklenir; `0002_marker.sql` → `0003_marker.sql`, `0003_broken.sql` → `0004_broken.sql` (hata metni beklentisi dahil); `version != 2` beklentileri (iki yer) `3` olur.
  - Claude bu blok ve yukarıdaki tam kodla geçici bir kopyada `go test -race ./internal/...` çalıştırdı: hepsi geçti; imza, < 150 ms uyanma ve beklerken DB bağlantısı tutulmaması doğrulandı (2026-10-27).
- **server.go:** `Server` yapısına `hub pollHub` ve `events eventSink` alanları; `New` dönüşünde `events: discardEvents{}`; rotalar `mux.Handle("GET /v1/board/poll", s.withBoardAuth(http.HandlerFunc(s.handlePoll)))` ve `mux.Handle("POST /v1/board/events", s.withBoardAuth(http.HandlerFunc(s.handleEvents)))`. `invite` 501 kalır.

- **Yap — tahta (`internal/board`):**
  - `endpoints.go`: `func (s *EndpointSelector) Skip(ctx context.Context, failed *url.URL) (*url.URL, error)`. `failed`'ın listedeki sırasından sonraki uçları (sona gelince başa dönerek, `failed` hariç) sırayla `healthy` ile dener; ilk sağlıklı olanı `current` yapar ve döner. Hiçbiri sağlıklı değilse `current` değişmez ve `ErrNoEndpoint` (diğer hatalarla `errors.Join`) döner. `current` yalnız `mu` altında yazılır; sağlık denemeleri kilit dışında yapılır.
  - `transport.go` — `LongPoll` (mevcut `Transport` arayüzü değişmez):
    ```go
    // PollRequestTimeout covers the longest server hold (TP_POLL_HOLD ≤ 110 s) plus transfer.
    const PollRequestTimeout = 130 * time.Second

    var (
    	ErrServerSignature = errors.New("server response signature invalid")
    	ErrPollStatus      = errors.New("unexpected server status")
    	ErrTooManyEvents   = errors.New("too many events in one request")
    )

    type LongPoll struct {
    	Endpoints *EndpointSelector
    	Identity  *identity.Identity
    	BoardID   string
    	ServerKey ed25519.PublicKey
    	StateDir  string
    	Client    *http.Client     // nil: Timeout PollRequestTimeout, redirects not followed
    	Now       func() time.Time // nil: time.Now
    	Log       *slog.Logger     // nil: slog.Default()

    	mu        sync.Mutex
    	loaded    bool
    	cursor    int64 // last seq handed to the caller
    	persisted int64
    	failures  int // consecutive failures on the current endpoint
    }
    ```
  - **İmleç dosyası:** `<StateDir>/poll_cursor.json`, içerik tam `{"cursor":N}` + `\n`, `identity.WriteFileAtomic(path, data, 0o600)`. İlk `Receive`'de yüklenir: dosya yok → 0; bozuk/negatif → 0 ve tek `Warn` log (`"poll cursor reset"`), sessiz hata yok. Çift teslim zararsızdır: kabuk son 256 niyet kimliğini hatırlar (PROTOCOL §6).
  - **`Receive(ctx)` sırası:** (1) imleci yükle; (2) `cursor != persisted` ise dosyaya yaz (önceki parti çağırana teslim edilmiş demektir), yazma hatası → hata dön, istek atma; (3) uç: `Endpoints.Current()`, `nil` ise `Endpoints.Select(ctx)`; (4) `path := "/v1/board/poll?cursor=" + strconv.FormatInt(cursor, 10)`, URL = `endpointRequestURL(u, "/v1/board/poll")` + `"?cursor=…"`; (5) `reqsign.Sign(Identity.Private, "GET", path, Now(), nil)`, başlıklar `X-TP-Board`, `X-TP-Time`, `X-TP-Sig`; (6) gövdeyi en çok `protocol.MaxPollBody` bayt oku (fazlası hata); (7) 200 ve 409'da `X-TP-Server-Sig` tam bir kez bulunmalı ve `ed25519.Verify(ServerKey, protocol.ResponseCanonical("GET", path, timeHeader, status, body), sig)` geçmeli, yoksa `ErrServerSignature`; (8) **409**: gövde `cursor_ahead` → `cursor = 0`, hemen dosyaya yaz, `Warn` log, `failures = 0`, `nil, nil` dön; (9) **200**: `PollResponse`'u bilinmeyen alan reddederek çöz; `len(Envelopes) ≤ 64`, `Cursor ≥ cursor`, zarf varsa `Cursor > cursor` olmalı (yoksa `ErrPollStatus`); her zarfı `protocol.Decode` ile çöz, geçersizi atla ve yalnız sırası ile `Warn` logla (içerik loglanmaz); `cursor = resp.Cursor`, `failures = 0`, zarfları dön (boşsa `nil, nil`); (10) diğer her durum (ağ hatası, zaman aşımı, MEB'in imzasız 503 HTML'i dahil) → `failures++`, `failures ≥ 3` ise `Endpoints.Skip(ctx, u)` ve `failures = 0`; hata dön (`ErrPollStatus` + HTTP kodu). `Receive` kendisi beklemez/yeniden denemez.
  - **`Send(ctx, envs)`:** `len(envs)` 1–32 değilse istek atmadan `ErrTooManyEvents`; her zarf `json.Marshal`; gövde `{"envelopes":[…]}` ≤ `MaxEventsBody`; `POST /v1/board/events` aynı imzayla; yalnız **204** + geçerli `X-TP-Server-Sig` (gövde boş) başarıdır. Hata sayımı ve `Skip` `Receive` ile aynı.
  - **Geri çekilme (çağıran kullanır):** `func PollRetryDelay(attempt int, sample float64) time.Duration` — taban 1 sn, her denemede iki katı, en çok 30 sn; sonuç `taban × (0.8 + 0.4×sample)` (`enrollmentRetryDelay` ile aynı biçim).

- **Yapma:**
  - Zarfı yeniden bağlanmada kaybetmek; kuyruktan imleç onayı gelmeden silmek.
  - Long-poll beklerken DB bağlantısı veya işlemi tutmak (`SetMaxOpenConns(1)`, denetim B-4) — `readQueue` beklemeden önce kapanır.
  - Daemon'a bağlamak (`daemon.go`'daki `TODO(faz-1)` 1.5'te); telefon/lease/IPC işi.
  - `contracts/`, `reqsign`, tekrar önbelleği, hız sınırı, `TP_POLL_HOLD` varsayılanı, uç nokta sırası veya enroll davranışını değiştirmek; yeni bağımlılık eklemek; WSS.
  - Tek 503'ü kalıcı hata saymak; yola rastgele parça, önbellek kırıcı veya ek query eklemek.
  - Zarf içeriğini, `args`'ı veya imzaları loglamak (yalnız `kind`, `seq` ve sayılar).
  - İmza doğrulamasını testte veya üretimde atlayan bir seçenek eklemek.

- **Kabul (hepsi test olarak, önce kırmızı):**
  - Sunucu (`poll_test.go`, `PollHold` testte kısa verilebilir): (S1) 3 zarf → `cursor=0` poll'u sıralı 3 zarf ve `cursor:3`; imza sunucu açık anahtarıyla doğrulanır, gövdede tek bayt değişince doğrulanmaz. (S2) `cursor=3` poll'undan sonra kuyrukta kayıt yok. (S3) Boş kuyrukta yanıt `PollHold` dolunca `"envelopes":[]`. (S4) Bekleyen poll, `Enqueue`'den sonra < 150 ms içinde döner (`PollHold` 5 sn). (S5) Bir tahta beklerken başka tahtaya `Enqueue` < 500 ms'de biter (bağlantı tutulmuyor). (S6) `queue_seq`'ten büyük imleç → imzalı 409 `cursor_ahead`. (S7) Kuyruk boşaldıktan ve sunucu aynı DB ile yeniden açıldıktan sonra `seq` geri gitmez. (S8) `cursor` eksik, `-1`, `01`, `abc`, `9007199254740992`, iki kez → 400. (S9) 70 kayıt → 64 + 6. (S10) `Enqueue`: `ack` → `ErrBadEnvelope`; bilinmeyen tahta → `ErrUnknownBoard`; 1024 bekleyen + 1 → `ErrQueueFull`. (S11) Events: 2 geçerli `ack/state` → 204 + geçerli imza ve kaydedici sırasıyla alır; `intent`, 0 zarf, 33 zarf, bilinmeyen alan → 400 ve kaydedici boş. Mevcut imzasız/tekrar → 401 testleri değişmeden geçer.
  - Tahta (`transport_test.go`, test imzalayıcısı olan sahte sunucu): (B1) İmleç dosyası ikinci `Receive`'den önce yazılır ve istek `cursor=<önceki>` taşır. (B2) İmzasız, yanlış anahtarlı veya gövdesi değişmiş yanıt → `ErrServerSignature`, imleç değişmez. (B3) 409 → imleç 0 ve dosyada 0. (B4) Birinci uç sürekli imzasız 503 HTML (sağlık 200), ikinci uç sağlam → 3. hatadan sonra `Current()` ikinci uç ve sonraki `Receive` zarfları alır. (B5) Bozuk imleç dosyası → 0 ve tek uyarı. (B6) `PollRetryDelay` 1/2/4/8/16/30/30 sn ve ±%20. (B7) `Send`: imzalı 204 → nil; 33 zarf → istek atılmadan `ErrTooManyEvents`.
  - Uçtan uca (`internal/e2e/longpoll_test.go`, `package e2e`; üretim kodu `internal/board` ↛ `internal/server` kuralını bozmaz, yalnız bu test paketi ikisini de içe aktarır): gerçek `server.New` (geçici DB, `PollHold` 200 ms, aktivasyon kodu) + gerçek `board.Enroll`; araya istekleri sabit tohumlu rastgele ~%20 oranda kesen bir vekil (istek iletilmeden bağlantıyı kapatma **ve** iletip yanıtı yazmadan kapatma). **1000** `intent` zarfı 50'lik gruplarla kuyruğa girer; tüketici `Receive` döngüsü (hata sonrası 10 ms) hepsini **tam bir kez ve sırayla** alır, < 60 sn. Sonra aynı `StateDir` ile yeni `LongPoll` + 1 yeni zarf → yalnız o zarf gelir.
  - `go test -race -count=1 ./internal/server/ ./internal/board/ ./internal/e2e/` temiz; Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.**
  - `docs/PROTOCOL.md` §7.1 ve `docs/SECURITY.md` §3 bu kartın sözleşmesini anlatır; §9'daki "poll, events 501 döner" cümlesi güncellenir.
- **Kanıt (2026-10-28):** Sunucu S1–S11, tahta B1–B7 ve 1000 niyetin `%20 kesintide tek kez/sıralı taşınması test edildi; üç pakette `-race`, CGO'suz Linux `go vet` ve tam `scripts/check.mjs` → **Hepsi geçti.** Yeni dosyalar LF, `gofmt -l` boş; gerçek ETAP denemesi 1.5 ve sonraki adımlardan önce istenmiyor.

### Denetim 2026-10-28 — D5: `Send` bekleyen poll'u beklemesin [x]
- **Bulgu (YÜKSEK):** `LongPoll.Receive` `mu` kilidini sunucu bekletmesi (`TP_POLL_HOLD`, varsayılan 25 sn) boyunca tutuyordu; `Send` aynı kilidi aldığı için kabuğun `ack`/`state` çıktısı 25 sn'ye kadar gecikiyordu. Kanıt: kopya depoda 2 sn bekleten sahte sunucuyla `Send` 1,8 sn bekledi.
- **Düzeltme (DONE by Claude, AGENTS.md madde 7):** `recv` kilidi yalnız `Receive`'i sıralar; `mu` yalnız imleç/hata sayacını korur ve ağ isteği sırasında tutulmaz. Test: `TestLongPollSendDoesNotWaitForHeldPoll`.

### Denetim 2026-10-28 — D6: yanıt imzası isteğe tam bağlı olsun [x]
- **Bulgu (ORTA):** Yanıt kanonik metni tahta kimliğini içermiyordu; araya giren bir vekil (ADR 0006), aynı saniyede aynı imleçle poll yapan başka bir tahtanın imzalı yanıtını bu tahtaya verebilirdi (başka tahtanın niyetleri uygulanırdı).
- **Düzeltme (DONE by Claude):** `ResponseCanonical(method, requestURI, board, requestTime, requestSig, status, body)`; kanonik metne `X-TP-Board` ve isteğin `X-TP-Sig`'i girer (SECURITY §3). Test: `TestLongPollRejectsResponseForAnotherRequest`.

### Adım 1.5 — IPC: etkin oturum politikası ve çerçeveler [x]
- **Kanıt:** Testler, yarış testi, Linux vet ve tam kapı geçti.
- **Neden:** Kabuk bilinmeyen masaüstü kullanıcısı olarak bağlanır; tek kapı `SO_PEERCRED` uid'inin logind'deki etkin yerel X11 oturumunun uid'iyle eşleşmesidir (SECURITY §5). Hizmet son durumu saklar ve yeniden bağlanan kabuğa verir; sunucudan gelen niyetleri kabuğa iletecek API'yi sağlar.
- **P-2 kararı (2026-10-28):** (1) `/run/systemd/seats/seat0` **okunmaz** (systemd: "Do not parse"); logind'in genel arayüzü `/usr/bin/loginctl` ile sorulur (yalnız stdlib `os/exec`, D-Bus kütüphanesi yok). (2) `welcome.theme` bu kartta **gönderilmez**; kabuk `defaultTheme` ile açılır, tema dosyasının kurulum yeri ve gönderimi Adım 1.13'te. (3) Daemon taşıyıcı döngüsü (Receive → lease → `ForwardIntent`, `shell_offline` ack, `out` → `Send`) bu kartta **yok**; Adım 1.9b'de.
- **Oku:** `docs/SECURITY.md` §5, `docs/PROTOCOL.md` §8, `internal/board/ipc.go`, `internal/board/daemon.go`.
- **Dosyalar:** `internal/board/session.go` (yeni, tüm platformlar — mantık sahte `Run` ile Windows'ta da test edilir), `internal/board/session_test.go` (yeni), `internal/board/ipc.go`, `internal/board/ipc_snapshot_test.go` (yeni; `ipc_test.go` değişmez), `internal/board/daemon.go`, `docs/PROTOCOL.md` (§8), `docs/SECURITY.md` (§5), `docs/STATUS.md`, bu kart. `session_linux.go` **oluşturulmaz**.
- **Tam uygulama — `internal/board/session.go` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ```go
  package board

  import (
  	"bytes"
  	"context"
  	"errors"
  	"fmt"
  	"os/exec"
  	"strconv"
  	"strings"
  	"time"
  )

  // LoginctlPath is the systemd CLI the daemon asks for the active seat session.
  // systemd marks /run/systemd/seats/* as private ("Do not parse"), so the
  // policy uses logind's public interface instead (P-2).
  const LoginctlPath = "/usr/bin/loginctl"

  // ErrNoActiveSession means seat0 has no active, local X11 user session.
  var ErrNoActiveSession = errors.New("no active local graphical session on seat0")

  const maxLoginctlOutput = 4096

  // ActiveSessionPolicy admits only the uid of the active, local X11 user
  // session on seat0 (docs/SECURITY.md §5). Every failure rejects the peer.
  type ActiveSessionPolicy struct {
  	// Run executes loginctl with args and returns its stdout. nil runs LoginctlPath.
  	Run func(ctx context.Context, args ...string) ([]byte, error)
  	// Timeout bounds both loginctl calls together. 0 means 2 s.
  	Timeout time.Duration
  }

  // Check is a PeerPolicy.
  func (p ActiveSessionPolicy) Check(uid int) error {
  	if uid < 0 {
  		return fmt.Errorf("peer uid unavailable")
  	}
  	active, err := p.ActiveUID()
  	if err != nil {
  		return err
  	}
  	if uid != active {
  		return fmt.Errorf("peer uid %d is not the active session uid %d", uid, active)
  	}
  	return nil
  }

  // ActiveUID returns the uid of the active, local X11 user session on seat0.
  func (p ActiveSessionPolicy) ActiveUID() (int, error) {
  	timeout := p.Timeout
  	if timeout <= 0 {
  		timeout = 2 * time.Second
  	}
  	ctx, cancel := context.WithTimeout(context.Background(), timeout)
  	defer cancel()
  	run := p.Run
  	if run == nil {
  		run = runLoginctl
  	}

  	out, err := run(ctx, "show-seat", "seat0", "--property=ActiveSession")
  	if err != nil {
  		return -1, fmt.Errorf("loginctl show-seat: %w", err)
  	}
  	if len(bytes.TrimSpace(out)) == 0 { // loginctl may omit an empty property
  		return -1, ErrNoActiveSession
  	}
  	seat, err := parseLoginctlProperties(out, "ActiveSession")
  	if err != nil {
  		return -1, err
  	}
  	id := seat["ActiveSession"]
  	if id == "" {
  		return -1, ErrNoActiveSession
  	}
  	if !validSessionID(id) {
  		return -1, fmt.Errorf("loginctl: invalid session id")
  	}

  	out, err = run(ctx, "show-session", id,
  		"--property=User", "--property=Type", "--property=Class",
  		"--property=Active", "--property=Remote", "--property=State")
  	if err != nil {
  		return -1, fmt.Errorf("loginctl show-session: %w", err)
  	}
  	s, err := parseLoginctlProperties(out, "User", "Type", "Class", "Active", "Remote", "State")
  	if err != nil {
  		return -1, err
  	}
  	if s["Type"] != "x11" || s["Class"] != "user" || s["Active"] != "yes" ||
  		s["Remote"] != "no" || s["State"] != "active" {
  		return -1, ErrNoActiveSession
  	}
  	uid, err := strconv.Atoi(s["User"])
  	if err != nil || uid < 0 || strconv.Itoa(uid) != s["User"] {
  		return -1, fmt.Errorf("loginctl: invalid session user")
  	}
  	return uid, nil
  }

  func runLoginctl(ctx context.Context, args ...string) ([]byte, error) {
  	cmd := exec.CommandContext(ctx, LoginctlPath, append([]string{"--no-pager"}, args...)...)
  	cmd.Env = []string{"LC_ALL=C"}
  	var stdout bytes.Buffer
  	cmd.Stdout = &stdout
  	if err := cmd.Run(); err != nil {
  		return nil, err
  	}
  	return stdout.Bytes(), nil
  }

  // parseLoginctlProperties accepts exactly the wanted Key=Value lines, each once.
  func parseLoginctlProperties(out []byte, keys ...string) (map[string]string, error) {
  	if len(out) > maxLoginctlOutput {
  		return nil, fmt.Errorf("loginctl: output too large")
  	}
  	want := make(map[string]bool, len(keys))
  	for _, k := range keys {
  		want[k] = true
  	}
  	got := make(map[string]string, len(keys))
  	for _, line := range strings.Split(strings.TrimRight(string(out), "\n"), "\n") {
  		k, v, ok := strings.Cut(line, "=")
  		if !ok || !want[k] {
  			return nil, fmt.Errorf("loginctl: unexpected output line")
  		}
  		if _, dup := got[k]; dup {
  			return nil, fmt.Errorf("loginctl: duplicate property %s", k)
  		}
  		got[k] = v
  	}
  	for _, k := range keys {
  		if _, ok := got[k]; !ok {
  			return nil, fmt.Errorf("loginctl: missing property %s", k)
  		}
  	}
  	return got, nil
  }

  func validSessionID(id string) bool {
  	if len(id) > 64 {
  		return false
  	}
  	for _, r := range id {
  		if !(r >= 'a' && r <= 'z' || r >= 'A' && r <= 'Z' || r >= '0' && r <= '9') {
  			return false
  		}
  	}
  	return true
  }
  ```
- **Tam uygulama — `ipc.go` ve `daemon.go` (birebir; Claude kopya depoda `go test -race ./internal/board/` ve Linux vet ile doğruladı; birleşik diff `talvora_apply_patch`'e olduğu gibi verilebilir):**
  ```diff
  diff --git a/internal/board/daemon.go b/internal/board/daemon.go
  index a6f8a06..1001c2f 100644
  --- a/internal/board/daemon.go
  +++ b/internal/board/daemon.go
  @@ -40,7 +40,7 @@ func (d *Daemon) Run(parent context.Context) (runErr error) {
   	endpoints := NewEndpointSelector(d.Cfg.ServerURLs, nil)
   	ctx, cancel := context.WithCancel(parent)
   
  -	policy := PeerPolicy(DenyAll)
  +	policy := PeerPolicy(ActiveSessionPolicy{}.Check)
   	if d.Cfg.Dev {
   		d.Log.Warn("TP_DEV=1: IPC peer policy relaxed, never use in production")
   		policy = AllowAnyForDev
  @@ -49,6 +49,7 @@ func (d *Daemon) Run(parent context.Context) (runErr error) {
   		Path:      d.Cfg.IPCSocket,
   		Policy:    policy,
   		BoardName: d.Cfg.BoardName,
  +		StateDir:  d.Cfg.StateDir,
   		Log:       d.Log,
   		ready:     make(chan struct{}),
   	}
  diff --git a/internal/board/ipc.go b/internal/board/ipc.go
  index ec9dbf6..7bff5a2 100644
  --- a/internal/board/ipc.go
  +++ b/internal/board/ipc.go
  @@ -2,6 +2,7 @@ package board
   
   import (
   	"bufio"
  +	"bytes"
   	"context"
   	"encoding/json"
   	"errors"
  @@ -11,12 +12,24 @@ import (
   	"os"
   	"path/filepath"
   	"sync"
  +	"time"
  +
  +	"github.com/taylansoylu/tahtapilot/internal/identity"
   )
   
   // IPC framing (docs/PROTOCOL.md §8): newline-delimited JSON over a Unix
   // socket, one frame per line, at most MaxFrameBytes per line.
   const MaxFrameBytes = 64 * 1024
   
  +const (
  +	// MaxSnapshotBytes leaves room for the other welcome fields in one frame.
  +	MaxSnapshotBytes = 60 * 1024
  +	// SnapshotFile is the last persisted BoardState inside StateDir.
  +	SnapshotFile = "state.json"
  +	// IPCWriteTimeout bounds one frame write; a shell that stops reading is dropped.
  +	IPCWriteTimeout = 2 * time.Second
  +)
  +
   // Frame is one IPC message. T selects the meaning; other fields depend on T.
   type Frame struct {
   	T            string          `json:"t"`
  @@ -32,11 +45,11 @@ type Frame struct {
   // PeerPolicy decides whether the process on the other end of the socket may
   // act as the Sahne shell. uid is -1 where the platform cannot report it.
   //
  -// Production policy (docs/SECURITY.md §5): uid must equal the uid of the
  -// active graphical logind session. TODO(faz-1): implement ActiveSessionPolicy.
  +// Production policy (docs/SECURITY.md §5): ActiveSessionPolicy.Check — uid
  +// must equal the uid of the active, local X11 logind session on seat0.
   type PeerPolicy func(uid int) error
   
  -// DenyAll is the safe default until the logind policy exists.
  +// DenyAll rejects every peer (tests).
   func DenyAll(uid int) error {
   	return fmt.Errorf("peer uid %d rejected: active-session policy not implemented (faz-1)", uid)
   }
  @@ -54,6 +67,7 @@ type IPCServer struct {
   	Path      string
   	Policy    PeerPolicy
   	BoardName string
  +	StateDir  string // holds SnapshotFile; "" disables snapshots
   	Handler   ShellHandler
   	Log       *slog.Logger
   
  @@ -102,10 +116,30 @@ func (s *IPCServer) Serve(ctx context.Context) error {
   func (s *IPCServer) Send(f Frame) error {
   	s.mu.Lock()
   	defer s.mu.Unlock()
  +	return s.writeLocked(f)
  +}
  +
  +// ForwardIntent hands an intent envelope from the server to the shell.
  +// ErrShellOffline tells the caller to answer with a shell_offline ack.
  +func (s *IPCServer) ForwardIntent(origin string, env json.RawMessage) error {
  +	if origin != "controller" && origin != "system" {
  +		return fmt.Errorf("ipc: invalid intent origin %q", origin)
  +	}
  +	return s.Send(Frame{T: "intent", Origin: origin, Env: env})
  +}
  +
  +// writeLocked writes one frame; a failed write closes the connection because
  +// a partial line would corrupt the stream. Caller holds s.mu.
  +func (s *IPCServer) writeLocked(f Frame) error {
   	if s.conn == nil {
   		return ErrShellOffline
   	}
  -	return writeFrame(s.conn, f)
  +	if err := writeFrame(s.conn, f); err != nil {
  +		_ = s.conn.Close()
  +		s.conn = nil
  +		return err
  +	}
  +	return nil
   }
   
   // Connected reports whether a shell is attached.
  @@ -123,16 +157,13 @@ func (s *IPCServer) welcomeLocked() Frame {
   	if s.registered {
   		state = "registered"
   	}
  -	return Frame{T: "welcome", BoardName: s.BoardName, Enrollment: state}
  +	return Frame{T: "welcome", BoardName: s.BoardName, Enrollment: state, Snapshot: s.loadSnapshot()}
   }
   
   func (s *IPCServer) sendWelcome() error {
   	s.mu.Lock()
   	defer s.mu.Unlock()
  -	if s.conn == nil {
  -		return ErrShellOffline
  -	}
  -	return writeFrame(s.conn, s.welcomeLocked())
  +	return s.writeLocked(s.welcomeLocked())
   }
   
   func (s *IPCServer) markEnrolled() {
  @@ -140,12 +171,57 @@ func (s *IPCServer) markEnrolled() {
   	defer s.mu.Unlock()
   	s.registered = true
   	if s.conn != nil {
  -		if err := writeFrame(s.conn, s.welcomeLocked()); err != nil {
  +		if err := s.writeLocked(s.welcomeLocked()); err != nil {
   			s.Log.Warn("ipc enrollment notification failed", "err", err)
   		}
   	}
   }
   
  +// validSnapshot accepts one JSON object of at most MaxSnapshotBytes, compacted.
  +func validSnapshot(raw []byte) ([]byte, bool) {
  +	if len(raw) > MaxSnapshotBytes {
  +		return nil, false
  +	}
  +	var buf bytes.Buffer
  +	if err := json.Compact(&buf, raw); err != nil || buf.Len() == 0 || buf.Bytes()[0] != '{' {
  +		return nil, false
  +	}
  +	return buf.Bytes(), true
  +}
  +
  +// loadSnapshot returns the last persisted snapshot or nil. Caller holds s.mu.
  +func (s *IPCServer) loadSnapshot() json.RawMessage {
  +	if s.StateDir == "" {
  +		return nil
  +	}
  +	data, err := os.ReadFile(filepath.Join(s.StateDir, SnapshotFile))
  +	if errors.Is(err, os.ErrNotExist) {
  +		return nil
  +	}
  +	snap, ok := validSnapshot(bytes.TrimSpace(data))
  +	if err != nil || !ok {
  +		s.Log.Warn("state snapshot ignored")
  +		return nil
  +	}
  +	return snap
  +}
  +
  +func (s *IPCServer) persist(raw json.RawMessage) {
  +	snap, ok := validSnapshot(raw)
  +	if !ok {
  +		s.Log.Warn("ipc persist rejected", "bytes", len(raw))
  +		return
  +	}
  +	if s.StateDir == "" {
  +		return
  +	}
  +	s.mu.Lock()
  +	defer s.mu.Unlock()
  +	if err := identity.WriteFileAtomic(filepath.Join(s.StateDir, SnapshotFile), append(snap, '\n'), 0o600); err != nil {
  +		s.Log.Warn("state snapshot write failed", "err", err)
  +	}
  +}
  +
   func (s *IPCServer) handle(ctx context.Context, c net.Conn) {
   	defer c.Close()
   	stopClose := context.AfterFunc(ctx, func() { _ = c.Close() })
  @@ -184,12 +260,15 @@ func (s *IPCServer) handle(ctx context.Context, c net.Conn) {
   			s.Log.Warn("ipc bad frame", "err", err)
   			return
   		}
  -		if f.T == "hello" {
  -			// TODO(faz-1): include theme and last persisted snapshot.
  +		switch f.T {
  +		case "hello":
   			if err := s.sendWelcome(); err != nil {
   				return
   			}
   			continue
  +		case "persist":
  +			s.persist(f.Snapshot)
  +			continue
   		}
   		if s.Handler != nil {
   			s.Handler.OnShellFrame(f)
  @@ -205,6 +284,9 @@ func writeFrame(c net.Conn, f Frame) error {
   	if len(data) >= MaxFrameBytes {
   		return fmt.Errorf("ipc frame too large: %d bytes", len(data))
   	}
  +	if err := c.SetWriteDeadline(time.Now().Add(IPCWriteTimeout)); err != nil {
  +		return err
  +	}
   	_, err = c.Write(append(data, '\n'))
   	return err
   }
  ```
- **Belgeler:** PROTOCOL §8 tablosunda `welcome` satırı `{ boardName, enrollment, snapshot? }` olur; tablonun altına: "`theme` Adım 1.13'te eklenir. `persist.snapshot` en çok 60 KiB'lik tek JSON nesnesidir; `/var/lib/tahtapilot/state.json`'a (0600, atomik) yazılır, geçersizi yok sayılır. Hizmet bir çerçeveyi 2 sn'de yazamazsa kabuk bağlantısını kapatır." Son cümle "Tema ve anlık görüntünün doldurulması Adım 1.5'tedir." silinir. SECURITY §5 ikinci maddenin sonuna: "Etkin oturum `loginctl show-seat seat0` → `show-session` ile okunur; yalnız `Type=x11`, `Class=user`, `Active=yes`, `Remote=no`, `State=active` kabul edilir; her hata (komut yok, zaman aşımı 2 sn, beklenmeyen çıktı) reddedir."
- **Yapma:** seat dosyasını okumak; D-Bus kütüphanesi; `loginctl`'ı kabuk (`sh -c`) ile veya `PATH`'ten çağırmak; `AllowAnyForDev`'i `TP_DEV` olmadan seçmek; tema dosyası okumak; `daemon.go`'ya taşıyıcı döngüsü eklemek; anlık görüntü içeriğini loglamak (yalnız bayt sayısı).
- **Kabul (P-3, 2026-10-28 — testler de birebir; önce iki test dosyası eklenir ve derleme hatasıyla kırmızı görülür, sonra kod):**
  - **Tam uygulama — `internal/board/session_test.go` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ``go
  package board

  import (
  	"context"
  	"errors"
  	"reflect"
  	"strings"
  	"testing"
  	"time"
  )

  func fakeLoginctl(seat, session string, calls *[][]string) func(context.Context, ...string) ([]byte, error) {
  	return func(_ context.Context, args ...string) ([]byte, error) {
  		*calls = append(*calls, args)
  		if args[0] == "show-seat" {
  			return []byte(seat), nil
  		}
  		return []byte(session), nil
  	}
  }

  const goodSession = "User=1000\nType=x11\nClass=user\nActive=yes\nRemote=no\nState=active\n"

  func TestActiveSessionPolicy(t *testing.T) {
  	var calls [][]string
  	p := ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", goodSession, &calls)}
  	if err := p.Check(1000); err != nil {
  		t.Fatal(err)
  	}
  	want := [][]string{{"show-seat", "seat0", "--property=ActiveSession"},
  		{"show-session", "3", "--property=User", "--property=Type", "--property=Class", "--property=Active", "--property=Remote", "--property=State"}}
  	if !reflect.DeepEqual(calls, want) {
  		t.Fatalf("calls %v", calls)
  	}
  	if p.Check(1001) == nil || p.Check(-1) == nil {
  		t.Fatal("other uid accepted")
  	}
  	for _, seat := range []string{"", "ActiveSession=\n"} {
  		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl(seat, goodSession, new([][]string))}).ActiveUID(); !errors.Is(err, ErrNoActiveSession) {
  			t.Fatalf("seat %q: %v", seat, err)
  		}
  	}
  	for _, bad := range []string{"Type=wayland", "Class=greeter", "Active=no", "Remote=yes", "State=online"} {
  		k := strings.SplitN(bad, "=", 2)[0]
  		s := strings.Replace(goodSession, k+"="+map[string]string{"Type": "x11", "Class": "user", "Active": "yes", "Remote": "no", "State": "active"}[k], bad, 1)
  		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", s, new([][]string))}).ActiveUID(); !errors.Is(err, ErrNoActiveSession) {
  			t.Fatalf("%s: %v", bad, err)
  		}
  	}
  	for _, s := range []string{"User=abc\nType=x11\nClass=user\nActive=yes\nRemote=no\nState=active", goodSession + "User=0\n", "garbage", "User=1000\n"} {
  		if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=3\n", s, new([][]string))}).ActiveUID(); err == nil {
  			t.Fatalf("%q accepted", s)
  		}
  	}
  	var c2 [][]string
  	if _, err := (ActiveSessionPolicy{Run: fakeLoginctl("ActiveSession=-x\n", goodSession, &c2)}).ActiveUID(); err == nil || len(c2) != 1 {
  		t.Fatalf("bad id: %v %v", err, c2)
  	}
  	block := func(ctx context.Context, _ ...string) ([]byte, error) { <-ctx.Done(); return nil, ctx.Err() }
  	start := time.Now()
  	if _, err := (ActiveSessionPolicy{Run: block, Timeout: 50 * time.Millisecond}).ActiveUID(); err == nil || time.Since(start) > time.Second {
  		t.Fatalf("timeout: %v", err)
  	}
  }
  ``
  - **Tam uygulama — `internal/board/ipc_snapshot_test.go` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ``go
  package board

  import (
  	"bufio"
  	"context"
  	"encoding/json"
  	"errors"
  	"io"
  	"log/slog"
  	"net"
  	"os"
  	"path/filepath"
  	"strings"
  	"testing"
  	"time"
  )

  func TestIPCSnapshotPersistAndForward(t *testing.T) {
  	dir := t.TempDir()
  	path := shortSocketPath(t)
  	srv := &IPCServer{Path: path, Policy: AllowAnyForDev, BoardName: "B", StateDir: dir, Log: slog.New(slog.NewTextHandler(io.Discard, nil))}
  	ctx, cancel := context.WithCancel(context.Background())
  	defer cancel()
  	go func() { _ = srv.Serve(ctx) }()
  	for i := 0; i < 200; i++ {
  		if _, err := os.Stat(path); err == nil {
  			break
  		}
  		time.Sleep(10 * time.Millisecond)
  	}
  	if err := srv.ForwardIntent("controller", json.RawMessage(`{}`)); !errors.Is(err, ErrShellOffline) {
  		t.Fatal(err)
  	}
  	c, _ := net.Dial("unix", path)
  	r := bufio.NewReader(c)
  	_, _ = c.Write([]byte(`{"t":"persist","snapshot":{ "rev" : 3 }}` + "\n"))
  	_, _ = c.Write([]byte(`{"t":"persist","snapshot":[1]}` + "\n"))
  	_, _ = c.Write([]byte(`{"t":"hello"}` + "\n"))
  	line, err := r.ReadBytes('\n')
  	if err != nil {
  		t.Fatal(err)
  	}
  	var f Frame
  	_ = json.Unmarshal(line, &f)
  	if string(f.Snapshot) != `{"rev":3}` {
  		t.Fatalf("welcome %s", line)
  	}
  	data, _ := os.ReadFile(filepath.Join(dir, SnapshotFile))
  	if string(data) != "{\"rev\":3}\n" {
  		t.Fatalf("file %q", data)
  	}
  	if err := srv.ForwardIntent("board", json.RawMessage(`{}`)); err == nil {
  		t.Fatal("board origin accepted")
  	}
  	if err := srv.ForwardIntent("controller", json.RawMessage(`{"a":1}`)); err != nil {
  		t.Fatal(err)
  	}
  	line, _ = r.ReadBytes('\n')
  	if string(line) != `{"t":"intent","origin":"controller","env":{"a":1}}`+"\n" {
  		t.Fatalf("intent %s", line)
  	}
  	// Stop reading: writes must time out and drop the shell.
  	big := json.RawMessage(`{"x":"` + strings.Repeat("a", 60*1024) + `"}`)
  	deadline := time.Now().Add(15 * time.Second)
  	for srv.Connected() && time.Now().Before(deadline) {
  		_ = srv.ForwardIntent("controller", big)
  	}
  	if srv.Connected() {
  		t.Fatal("stuck shell not dropped")
  	}
  	_ = os.WriteFile(filepath.Join(dir, SnapshotFile), []byte("corrupt"), 0o600)
  	c2, _ := net.Dial("unix", path)
  	_, _ = c2.Write([]byte(`{"t":"hello"}` + "\n"))
  	line, _ = bufio.NewReader(c2).ReadBytes('\n')
  	f = Frame{}
  	_ = json.Unmarshal(line, &f)
  	if f.T != "welcome" || f.Snapshot != nil {
  		t.Fatalf("corrupt welcome %s", line)
  	}
  }
  ``
  - Mevcut `TestIPCHelloWelcome` ve `TestIPCDenyAllClosesConnection` değişmeden geçer.
  - `go test -race -count=1 ./internal/board/` temiz; Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.** Gerçek ETAP'ta `loginctl` doğrulaması Adım 1.13 saha paketindedir (bu kart `[x]` olabilir).
- **Kayıt (P-3) — her biri ayrı ve küçük bir `talvora_apply_patch` çağrısı, metinler birebir:**
  1. `docs/STATUS.md` kuyruk satırı: `- [x] **1.5** — IPC oturum politikası ve çerçeveler tamamlandı; testler, yarış testi, Linux vet ve tam kapı geçti.`
  2. `docs/STATUS.md` Günlük (en üste): başlık `### 2026-10-29 — 1.5 tamamlandı (ChatGPT/Talvora)` ve tek satır `- Kart kodu ve testleri birebir uygulandı; yarış testi, Linux vet ve tam kapı geçti. Doldurulan boşluklar: yok.`
  3. Bu kartın başlığına ` [x]` ve bu satırın altına `- **Kanıt:** Testler, yarış testi, Linux vet ve tam kapı geçti.`
  4. `docs/PROTOCOL.md` ve `docs/SECURITY.md` değişiklikleri **ayrı** çağrılarla, yukarıdaki "Belgeler" metniyle.
  - Kayıt çağrılarından biri araç tarafından reddedilirse **kodu geri alma**: diğer kayıt çağrılarını yap, reddedileni atla, commit'le ve push et; reddedilen maddeyi ve hata metnini STATUS "Claude için bulgular"a tek satır yaz (Claude kaydı tamamlar). Kod/test çağrısı reddedilirse AGENTS.md kural 7 geçerlidir.
### Adım 1.6a — Sahne IPC köprüsü: Rust soket aktarıcısı [x]
- **Kanıt:** Rust testi ve tam kapı geçti.
- **P-4 kararı (2026-10-29):** Eski 1.6 ikiye bölündü: 1.6a yalnız Rust aktarıcısı, 1.6b sahne tarafı. `tools/fake-daemon` **yazılmaz**; uçtan uca bağlantı 1.13 saha paketinde ve 1.14'te doğrulanır.
- **Neden:** Kabuk daemon'un Unix soketine bağlanmalı; Rust yalnız satır taşır, çerçeve ayrıştırmaz/üretmez (AGENTS.md §3 Rust). `hello` gönderimi ve `welcome` işleme sahnededir (1.6b).
- **Sözleşme (birebir):** Soket `TP_IPC_SOCKET` ortam değişkeni, yoksa `/run/tahtapilot/sahne.sock`. Daemon'dan gelen her satır (sonundaki `\n` olmadan, geçerli UTF-8) `emit_to("stage", "tp://ipc-in", <dize>)`. Sahnenin `emit("tp://ipc-out", <dize>)` olayı tek satır olarak sokete yazılır; 64 KiB'ye ulaşan veya `\n` içeren dize atılır; bağlı değilken atılır. Her bağlanmada `tp://ipc-status` = `true`, her kopmada `false` (yalnız `stage`). Yazma zaman aşımı 2 sn; yazma hatası bağlantıyı kapatır. 64 KiB'yi aşan gelen satır bağlantıyı kapatır. Yeniden bağlanma 1, 2, 4, 8, 16, 30, 30… sn; başarılı bağlantıdan sonra 1 sn'den başlar. Windows/macOS geliştirme derlemesinde `start` hiçbir şey yapmaz.
- **Oku:** `docs/PROTOCOL.md` §8, `apps/sahne/src-tauri/src/main.rs`.
- **Dosyalar:** `apps/sahne/src-tauri/src/ipc.rs` (yeni), `apps/sahne/src-tauri/src/main.rs`, `docs/PROTOCOL.md` (§8), `docs/STATUS.md`, bu kart. `Cargo.toml`, `Cargo.lock` ve `capabilities/` **değişmez** (yalnız `std` + mevcut `tauri`/`serde_json`; `core:default` olay iznini içerir).
- **Tam uygulama — `apps/sahne/src-tauri/src/ipc.rs` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ```rust
  // Daemon link (docs/PROTOCOL.md §8). Thin glue only: Rust moves whole NDJSON
  // lines between the Unix socket and the "stage" webview and never parses,
  // builds or changes a frame. The stage owns hello/welcome handling.

  #![cfg_attr(not(unix), allow(dead_code))]

  /// Socket lines from the daemon, emitted to the stage as a JSON string.
  pub const EVT_IPC_IN: &str = "tp://ipc-in";
  /// Lines from the stage (a JSON string payload) written to the socket.
  pub const EVT_IPC_OUT: &str = "tp://ipc-out";
  /// `true` after each connect, `false` after each disconnect.
  pub const EVT_IPC_STATUS: &str = "tp://ipc-status";
  /// One frame per line, at most this many bytes including the newline (PROTOCOL §8).
  pub const MAX_FRAME_BYTES: usize = 64 * 1024;
  pub const DEFAULT_SOCKET: &str = "/run/tahtapilot/sahne.sock";

  /// Reconnect delay: 1 s doubling to at most 30 s; reset after a successful connect.
  pub fn retry_delay(attempt: u32) -> std::time::Duration {
      std::time::Duration::from_secs(1u64 << attempt.min(5)).min(std::time::Duration::from_secs(30))
  }

  #[cfg(unix)]
  pub fn start(app: &tauri::AppHandle) {
      use std::io::{BufRead, BufReader, Read, Write};
      use std::os::unix::net::UnixStream;
      use std::sync::{Arc, Mutex};
      use std::time::Duration;
      use tauri::{Emitter, Listener};

      let path = std::env::var("TP_IPC_SOCKET").unwrap_or_else(|_| DEFAULT_SOCKET.to_string());
      let writer: Arc<Mutex<Option<UnixStream>>> = Arc::new(Mutex::new(None));

      let out = Arc::clone(&writer);
      app.listen_any(EVT_IPC_OUT, move |event| {
          let Ok(line) = serde_json::from_str::<String>(event.payload()) else { return };
          if line.len() >= MAX_FRAME_BYTES || line.contains('\n') {
              return;
          }
          let mut guard = out.lock().unwrap_or_else(|e| e.into_inner());
          let failed = match guard.as_mut() {
              Some(stream) => stream.write_all(format!("{line}\n").as_bytes()).is_err(),
              None => false, // not connected: the stage resends state after the next welcome
          };
          if failed {
              if let Some(stream) = guard.take() {
                  let _ = stream.shutdown(std::net::Shutdown::Both);
              }
          }
      });

      let app = app.clone();
      std::thread::spawn(move || {
          let mut attempt = 0u32;
          loop {
              if let Ok(stream) = UnixStream::connect(&path) {
                  attempt = 0;
                  let reader = stream.try_clone();
                  let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                  if let Ok(reader) = reader {
                      *writer.lock().unwrap_or_else(|e| e.into_inner()) = Some(stream);
                      let _ = app.emit_to("stage", EVT_IPC_STATUS, true);
                      let mut lines = BufReader::new(reader);
                      let mut buf = Vec::new();
                      loop {
                          buf.clear();
                          match lines.by_ref().take(MAX_FRAME_BYTES as u64).read_until(b'\n', &mut buf) {
                              Ok(n) if n > 0 && buf.ends_with(b"\n") => {
                                  buf.pop();
                                  if let Ok(line) = std::str::from_utf8(&buf) {
                                      let _ = app.emit_to("stage", EVT_IPC_IN, line);
                                  }
                              }
                              _ => break, // EOF, error or an over-long line
                          }
                      }
                      if let Some(stream) = writer.lock().unwrap_or_else(|e| e.into_inner()).take() {
                          let _ = stream.shutdown(std::net::Shutdown::Both);
                      }
                      let _ = app.emit_to("stage", EVT_IPC_STATUS, false);
                  }
              }
              std::thread::sleep(retry_delay(attempt));
              attempt = attempt.saturating_add(1);
          }
      });
  }

  /// Windows/macOS development builds have no daemon socket.
  #[cfg(not(unix))]
  pub fn start(_app: &tauri::AppHandle) {}

  #[cfg(test)]
  mod tests {
      use super::retry_delay;
      use std::time::Duration;

      #[test]
      fn retry_delay_doubles_to_thirty_seconds() {
          let got: Vec<u64> = (0..8).map(|a| retry_delay(a).as_secs()).collect();
          assert_eq!(got, vec![1, 2, 4, 8, 16, 30, 30, 30]);
          assert_eq!(retry_delay(u32::MAX), Duration::from_secs(30));
      }
  }
  ```
- **Tam uygulama — `main.rs` (birleşik diff, birebir):**
  ```diff
  diff --git a/apps/sahne/src-tauri/src/main.rs b/apps/sahne/src-tauri/src/main.rs
  index e13dd74..4103c45 100644
  --- a/apps/sahne/src-tauri/src/main.rs
  +++ b/apps/sahne/src-tauri/src/main.rs
  @@ -1,21 +1,20 @@
   // Thin glue only (AGENTS.md §3 Rust). No business logic here: state lives in
  -// packages/core inside the "stage" webview.
  -//
  -// TODO(faz-1): IPC bridge. Connect to the daemon's Unix socket
  -// (TP_IPC_SOCKET, default /run/tahtapilot/sahne.sock), speak NDJSON frames
  -// (docs/PROTOCOL.md §8) and relay them to/from the "stage" window as Tauri
  -// events. Reconnect with backoff; never parse or change envelopes here.
  +// packages/core inside the "stage" webview. The daemon link is ipc.rs.
   
   #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
   
   #[cfg(feature = "field-tests")]
   mod field_tests;
  +mod ipc;
   
   #[cfg(feature = "field-tests")]
   use tauri::Manager;
   
   fn main() {
  -    let builder = tauri::Builder::default();
  +    let builder = tauri::Builder::default().setup(|app| {
  +        ipc::start(app.handle());
  +        Ok(())
  +    });
       #[cfg(feature = "field-tests")]
       let builder = builder
           .invoke_handler(tauri::generate_handler![
  ```
- **Belgeler:** PROTOCOL §8'in sonuna şu paragraf: "Kabukta Rust yalnız aktarıcıdır: daemon satırlarını `tp://ipc-in` olayıyla (yük: satırın kendisi, JSON dizesi) `stage` penceresine verir, `tp://ipc-out` olayındaki dizeyi tek satır olarak yazar, bağlantı durumunu `tp://ipc-status` (`true`/`false`) ile bildirir. Yeniden bağlanma 1 sn'den 30 sn'ye iki katına çıkar. `hello` gönderimi ve çerçeve ayrıştırması sahnededir."
- **Yapma:** Rust'ta JSON çerçevesi ayrıştırmak, `hello` üretmek, durum tutmak; yeni crate (`tokio`, `serde` özellikleri dahil); `capabilities`'e izin eklemek; `handle` penceresine IPC olayı göndermek.
- **Kabul:** `cargo test --manifest-path apps/sahne/src-tauri/Cargo.toml --locked ipc` → `retry_delay_doubles_to_thirty_seconds` geçer; tam kapı **Hepsi geçti.** (Windows `cargo check`). Linux derlemesi: Claude kart yazımında Debian 12 Docker'da `cargo check --locked` ve aynı testle doğruladı; ajan Linux Rust derlemesi çalıştırmaz. Gerçek soket bağlantısı 1.13 saha paketinde doğrulanır (bu kart `[x]` olabilir).
- **Kayıt (P-3 kuralı, ayrı küçük yamalar, metinler birebir):** STATUS: `- [x] **1.6a** — Rust IPC aktarıcısı eklendi; Rust testi ve tam kapı geçti.` · Günlük: `### 2026-10-29 — 1.6a tamamlandı (ChatGPT/Talvora)` + `- Kart kodu birebir uygulandı; Rust testi ve tam kapı geçti. Doldurulan boşluklar: yok.` · Bu başlığa ` [x]` ve `- **Kanıt:** Rust testi ve tam kapı geçti.` Kayıt yaması reddedilirse kod geri alınmaz (P-3 kararı).

### Adım 1.6b — Sahne IPC istemcisi: welcome, niyet, out ve persist [x]
- **Kanıt:** Testler ve tam kapı geçti.
- **Neden:** Durumun tek sahibi sahnedeki `SceneEngine`'dir (ADR 0003). Sahne daemon'dan gelen niyetleri aynı motorla işler, `ack`/`state` çıktısını geri yollar, son durumu 5 sn'de bir kalıcılaştırır ve yeniden açılışta daemon'un sakladığı daha yeni durumu benimser.
- **Sözleşme (birebir):** (1) Sahne açılınca ve her `tp://ipc-status` = `true` olayında `{"t":"hello","shellVersion":"0.0.0"}` gönderir. (2) `welcome`: geçerli `snapshot` motorun `rev`'inden büyükse `SceneEngine.restore` ile benimsenir (niyet defteri korunur); her `welcome`'dan sonra `out` olarak tam `engine.snapshot()` gönderilir. Geçersiz anlık görüntü yok sayılır. (3) `intent` (`origin` yalnız `controller`/`system`, zarf `parseEnvelope` ile `intent`): `engine.handle` → önce `out` `ack`, varsa `out` `state`. (4) Tahtadaki yerel niyetlerin ve zamanlayıcı `tick`'inin `state` yamaları `out` ile gider; yerel niyetin `ack`'ı gitmez. (5) Her 5 sn'de `rev` son gönderilenden farklıysa `{"t":"persist","snapshot":<BoardState>}`. (6) Bilinmeyen/geçersiz satır sessizce atılır.
- **Oku:** `docs/PROTOCOL.md` §2, §8, `packages/core/src/engine.ts`, `apps/sahne/src/StageWindow.tsx`, Adım 1.6a.
- **Dosyalar:** `packages/core/src/engine.ts`, `packages/core/src/restore.test.ts` (yeni), `apps/sahne/src/ipcLink.ts` (yeni), `apps/sahne/src/ipcLink.test.ts` (yeni), `apps/sahne/src/StageWindow.tsx`, `docs/PROTOCOL.md` (§8), `docs/STATUS.md`, bu kart.
- **Tam uygulama — `packages/core/src/engine.ts` (birleşik diff):**
  ```diff
  diff --git a/packages/core/src/engine.ts b/packages/core/src/engine.ts
  index 7b28ac8..3eaddbd 100644
  --- a/packages/core/src/engine.ts
  +++ b/packages/core/src/engine.ts
  @@ -35,6 +35,16 @@ export class SceneEngine {
       return this.current
     }
   
  +  /**
  +   * Adopts the daemon's persisted state after a shell restart (IPC welcome).
  +   * Only a newer revision replaces the current state; the intent ledger stays.
  +   */
  +  restore(saved: BoardState): boolean {
  +    if (saved.rev <= this.current.rev) return false
  +    this.current = clone(saved)
  +    return true
  +  }
  +
     snapshot(): StateEnvelope {
       return { v: 1, kind: 'state', rev: this.current.rev, snapshot: clone(this.current) }
     }
  ```
- **Tam uygulama — `apps/sahne/src/ipcLink.ts` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ```ts
  // Stage side of the daemon link (docs/PROTOCOL.md §8). Rust relays raw NDJSON
  // lines as strings; this module is the only place that reads or builds frames.
  // Pure functions: StageWindow wires them to Tauri events.

  import {
    LIMITS,
    parseEnvelope,
    type AckEnvelope,
    type BoardState,
    type IntentEnvelope,
    type StateEnvelope,
  } from '@tahtapilot/protocol'

  export const EVT_IPC_IN = 'tp://ipc-in'
  export const EVT_IPC_OUT = 'tp://ipc-out'
  export const EVT_IPC_STATUS = 'tp://ipc-status'

  /** The shell persists at most this often, and only after the revision changed. */
  export const PERSIST_INTERVAL_MS = 5000
  export const SHELL_VERSION = '0.0.0'

  export type Inbound =
    | { t: 'welcome'; enrollment: 'unregistered' | 'registered'; snapshot: BoardState | null }
    | { t: 'intent'; origin: 'controller' | 'system'; env: IntentEnvelope }

  type Obj = Record<string, unknown>
  const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v)
  const isInt = (v: unknown, min: number, max = Number.MAX_SAFE_INTEGER): v is number =>
    Number.isSafeInteger(v) && (v as number) >= min && (v as number) <= max
  const onlyKeys = (o: Obj, keys: string[]) => Object.keys(o).every((k) => keys.includes(k))

  export function helloFrame(): string {
    return JSON.stringify({ t: 'hello', shellVersion: SHELL_VERSION })
  }

  export function outFrame(env: AckEnvelope | StateEnvelope): string {
    return JSON.stringify({ t: 'out', env })
  }

  export function persistFrame(state: BoardState): string {
    return JSON.stringify({ t: 'persist', snapshot: state })
  }

  /** Strict BoardState check (contracts/schema/state.schema.json) for a persisted snapshot. */
  export function parseBoardState(raw: unknown): BoardState | null {
    if (!isObj(raw) || !onlyKeys(raw, ['rev', 'scene', 'overlays', 'controller']) || !isInt(raw.rev, 0)) return null
    const scene = raw.scene
    if (!isObj(scene)) return null
    if (scene.kind === 'idle') {
      if (!onlyKeys(scene, ['kind'])) return null
    } else if (scene.kind === 'attention') {
      if (!onlyKeys(scene, ['kind', 'message']) || typeof scene.message !== 'string' ||
        scene.message.length < 1 || scene.message.length > LIMITS.attentionMessageMax) return null
    } else return null
    const overlays = raw.overlays
    if (!isObj(overlays) || !onlyKeys(overlays, ['timer'])) return null
    const timer = overlays.timer
    if (timer !== null) {
      if (!isObj(timer) || !isInt(timer.durationMs, LIMITS.timerMinMs, LIMITS.timerMaxMs)) return null
      if (timer.status === 'running') {
        if (!onlyKeys(timer, ['status', 'durationMs', 'endsAt']) || !isInt(timer.endsAt, 0)) return null
      } else if (timer.status === 'paused') {
        if (!onlyKeys(timer, ['status', 'durationMs', 'remainingMs']) || !isInt(timer.remainingMs, 0)) return null
      } else if (timer.status === 'done') {
        if (!onlyKeys(timer, ['status', 'durationMs'])) return null
      } else return null
    }
    const controller = raw.controller
    if (controller !== null) {
      if (!isObj(controller) || !onlyKeys(controller, ['name', 'since']) ||
        typeof controller.name !== 'string' || controller.name.length < 1 ||
        controller.name.length > LIMITS.controllerNameMax ||
        typeof controller.since !== 'string' || Number.isNaN(Date.parse(controller.since))) return null
    }
    return raw as BoardState
  }

  /** Parses one line from the daemon. Unknown or invalid frames return null. */
  export function parseInbound(line: string): Inbound | null {
    let raw: unknown
    try {
      raw = JSON.parse(line)
    } catch {
      return null
    }
    if (!isObj(raw)) return null
    if (raw.t === 'welcome') {
      if (raw.enrollment !== 'unregistered' && raw.enrollment !== 'registered') return null
      if (raw.snapshot === undefined) return { t: 'welcome', enrollment: raw.enrollment, snapshot: null }
      const snapshot = parseBoardState(raw.snapshot)
      return { t: 'welcome', enrollment: raw.enrollment, snapshot }
    }
    if (raw.t === 'intent') {
      if (raw.origin !== 'controller' && raw.origin !== 'system') return null
      const parsed = parseEnvelope(raw.env)
      if (!parsed.ok || parsed.env.kind !== 'intent') return null
      return { t: 'intent', origin: raw.origin, env: parsed.env }
    }
    return null
  }
  ```
- **Tam uygulama — `apps/sahne/src/StageWindow.tsx` (birleşik diff):**
  ```diff
  diff --git a/apps/sahne/src/StageWindow.tsx b/apps/sahne/src/StageWindow.tsx
  index b45f4ad..cb419f4 100644
  --- a/apps/sahne/src/StageWindow.tsx
  +++ b/apps/sahne/src/StageWindow.tsx
  @@ -1,5 +1,5 @@
   import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react'
  -import { emitTo, listen } from '@tauri-apps/api/event'
  +import { emit, emitTo, listen } from '@tauri-apps/api/event'
   import { getCurrentWindow } from '@tauri-apps/api/window'
   import { SceneEngine } from '@tahtapilot/core'
   import { newIntentId, type BoardState, type IntentType } from '@tahtapilot/protocol'
  @@ -7,6 +7,7 @@ import { ScenePresenter, useNow } from '@tahtapilot/scenes'
   import { strings, type ThemePack } from '@tahtapilot/theme'
   import { EVT_BOARD_INTENT, EVT_STATE, EVT_STATE_REQUEST, EVT_PDF_SPIKE, type BoardIntentPayload } from './bridge.ts'
   import { FIELD_REQUEST, FIELD_RESULT, validRequest, type FieldRequest } from './dev/fieldBridge.ts'
  +import { EVT_IPC_IN, EVT_IPC_OUT, EVT_IPC_STATUS, PERSIST_INTERVAL_MS, helloFrame, outFrame, parseInbound, persistFrame } from './ipcLink.ts'
   import { applyStageWindow } from './windowBehavior.ts'
   
   const PdfSpike = __ETAP_SPIKE__ ? lazy(() => import('./dev/PdfSpike.tsx')) : null
  @@ -21,6 +22,11 @@ function isVisible(s: BoardState): boolean {
    * stage takes input whenever it is visible. Click-through (setIgnoreCursorEvents)
    * is for corner-only overlays (Faz 3: pointer/laser) and is verified in the Kapı 0 spike.
    */
  +/** Frames to the daemon; Rust drops them while the socket is down. */
  +function sendToDaemon(line: string): void {
  +  void emit(EVT_IPC_OUT, line)
  +}
  +
   function needsInput(s: BoardState): boolean {
     return isVisible(s)
   }
  @@ -62,8 +68,10 @@ export function StageWindow({ theme }: { theme: ThemePack }) {
         'board',
         Date.now(),
       )
  -    if (out.state) setState(engine.state)
  -    // TODO(faz-1): forward out.ack / out.state to the daemon over IPC.
  +    if (out.state) {
  +      setState(engine.state)
  +      sendToDaemon(outFrame(out.state))
  +    }
     }
   
     // Board intents from the handle window.
  @@ -80,11 +88,50 @@ export function StageWindow({ theme }: { theme: ThemePack }) {
     // Clock: settle finished timers.
     useEffect(() => {
       const id = setInterval(() => {
  -      if (engine.tick(Date.now())) setState(engine.state)
  +      const patch = engine.tick(Date.now())
  +      if (patch) {
  +        setState(engine.state)
  +        sendToDaemon(outFrame(patch))
  +      }
       }, 1000)
       return () => clearInterval(id)
     }, [engine])
   
  +  // Daemon link (docs/PROTOCOL.md §8): welcome restores a newer saved state,
  +  // intents from the server run through the same engine as board intents.
  +  useEffect(() => {
  +    const unIn = listen<string>(EVT_IPC_IN, (e) => {
  +      const frame = parseInbound(e.payload)
  +      if (!frame) return
  +      if (frame.t === 'welcome') {
  +        if (frame.snapshot && engine.restore(frame.snapshot)) setState(engine.state)
  +        sendToDaemon(outFrame(engine.snapshot()))
  +        return
  +      }
  +      const out = engine.handle(frame.env, frame.origin, Date.now())
  +      sendToDaemon(outFrame(out.ack))
  +      if (out.state) {
  +        setState(engine.state)
  +        sendToDaemon(outFrame(out.state))
  +      }
  +    })
  +    const unStatus = listen<boolean>(EVT_IPC_STATUS, (e) => {
  +      if (e.payload) sendToDaemon(helloFrame())
  +    })
  +    void Promise.all([unIn, unStatus]).then(() => sendToDaemon(helloFrame()))
  +    let persistedRev = -1
  +    const id = setInterval(() => {
  +      if (engine.state.rev === persistedRev) return
  +      persistedRev = engine.state.rev
  +      sendToDaemon(persistFrame(engine.state))
  +    }, PERSIST_INTERVAL_MS)
  +    return () => {
  +      void unIn.then((f) => f())
  +      void unStatus.then((f) => f())
  +      clearInterval(id)
  +    }
  +  }, [engine])
  +
     // Publish state to the handle window and apply window behaviour.
     useEffect(() => {
       void emitTo('handle', EVT_STATE, state)
  ```
- **Tam uygulama — testler (önce bunlar eklenir; derleme/aktarma hatasıyla kırmızı görülür):**
  - `packages/core/src/restore.test.ts` (yeni, `*** Add File:` + `*** Newline: lf`):
  ```ts
  import { describe, expect, it } from 'vitest'
  import type { BoardState } from '@tahtapilot/protocol'
  import { SceneEngine } from './engine.ts'

  const NOW = 1_800_000_000_000
  const saved: BoardState = {
    rev: 5,
    scene: { kind: 'attention', message: 'Bana bakın' },
    overlays: { timer: null },
    controller: null,
  }

  describe('SceneEngine.restore', () => {
    it('adopts only a newer revision and keeps counting from it', () => {
      const e = new SceneEngine({ defaultAttentionMessage: 'Bana bakın' })
      expect(e.restore(saved)).toBe(true)
      expect(e.state).toEqual(saved)
      expect(e.state).not.toBe(saved)
      expect(e.restore({ ...saved, scene: { kind: 'idle' } })).toBe(false)
      const out = e.handle({ v: 1, kind: 'intent', id: 'restore-test-0001', baseRev: 5, type: 'scene.idle', args: {} }, 'controller', NOW)
      expect(out.ack).toEqual({ v: 1, kind: 'ack', id: 'restore-test-0001', ok: true, rev: 6 })
    })

    it('keeps the intent ledger across a restore', () => {
      const e = new SceneEngine({ defaultAttentionMessage: 'Bana bakın' })
      const env = { v: 1, kind: 'intent', id: 'restore-test-0002', baseRev: 0, type: 'attention.show', args: {} } as const
      const first = e.handle(env, 'controller', NOW)
      expect(e.restore({ ...saved, rev: 9 })).toBe(true)
      expect(e.handle(env, 'controller', NOW)).toEqual({ ack: first.ack, state: null })
    })
  })
  ```
  - `apps/sahne/src/ipcLink.test.ts` (yeni, `*** Add File:` + `*** Newline: lf`):
  ```ts
  import { describe, expect, it } from 'vitest'
  import type { BoardState } from '@tahtapilot/protocol'
  import { helloFrame, outFrame, parseBoardState, parseInbound, persistFrame } from './ipcLink.ts'

  const saved: BoardState = {
    rev: 7,
    scene: { kind: 'attention', message: 'Bana bakın' },
    overlays: { timer: { status: 'running', durationMs: 60_000, endsAt: 1_900_000_000_000 } },
    controller: { name: 'Öğretmen', since: '2026-10-29T08:00:00Z' },
  }
  const intent = { v: 1, kind: 'intent', id: 'abcdefghijklmnop', baseRev: 0, type: 'scene.idle', args: {} }

  describe('ipcLink', () => {
    it('builds hello, out and persist frames', () => {
      expect(helloFrame()).toBe('{"t":"hello","shellVersion":"0.0.0"}')
      expect(outFrame({ v: 1, kind: 'ack', id: 'abcdefghijklmnop', ok: true, rev: 1 }))
        .toBe('{"t":"out","env":{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":true,"rev":1}}')
      expect(JSON.parse(persistFrame(saved))).toEqual({ t: 'persist', snapshot: saved })
    })

    it('parses welcome with and without a valid snapshot', () => {
      expect(parseInbound(JSON.stringify({ t: 'welcome', boardName: 'B', enrollment: 'registered', snapshot: saved })))
        .toEqual({ t: 'welcome', enrollment: 'registered', snapshot: saved })
      expect(parseInbound('{"t":"welcome","boardName":"B","enrollment":"unregistered"}'))
        .toEqual({ t: 'welcome', enrollment: 'unregistered', snapshot: null })
      expect(parseInbound(JSON.stringify({ t: 'welcome', enrollment: 'registered', snapshot: { ...saved, extra: 1 } })))
        .toEqual({ t: 'welcome', enrollment: 'registered', snapshot: null })
      expect(parseInbound('{"t":"welcome","enrollment":"maybe"}')).toBeNull()
    })

    it('parses intents only from controller or system', () => {
      expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'controller', env: intent })))
        .toEqual({ t: 'intent', origin: 'controller', env: intent })
      expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'board', env: intent }))).toBeNull()
      expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'system', env: { ...intent, kind: 'ack' } }))).toBeNull()
      expect(parseInbound('not json')).toBeNull()
      expect(parseInbound('{"t":"other"}')).toBeNull()
    })

    it('rejects malformed snapshots', () => {
      expect(parseBoardState(saved)).toEqual(saved)
      for (const bad of [
        { ...saved, rev: -1 },
        { ...saved, scene: { kind: 'attention', message: '' } },
        { ...saved, scene: { kind: 'other' } },
        { ...saved, overlays: { timer: { status: 'running', durationMs: 999, endsAt: 1 } } },
        { ...saved, overlays: {} },
        { ...saved, controller: { name: 'x', since: 'not a date' } },
        { rev: 1, scene: { kind: 'idle' }, overlays: { timer: null } },
        [],
      ]) expect(parseBoardState(bad)).toBeNull()
    })
  })
  ```
- **Belgeler:** PROTOCOL §8'in sonuna: "Sahne açılışta ve her yeniden bağlanmada `hello` gönderir. `welcome.snapshot` sahnedeki durumdan yeniyse benimsenir; ardından sahne tam `state` anlık görüntüsünü `out` ile yollar. Yerel niyetlerin `ack`'ı dışarı çıkmaz, `state` yamaları çıkar. `persist` yalnız `rev` değiştiyse ve en çok 5 sn'de bir gönderilir."
- **Yapma:** ikinci bir durum sahibi; `restore`'da niyet defterini silmek; `origin: "board"` niyetini daemon'dan kabul etmek; telefon/lease/tema işi; görsel değişiklik (D10).
- **Kabul:** `pnpm exec vitest run packages/core/src/restore.test.ts apps/sahne/src/ipcLink.test.ts` → 6 test geçer; tam kapı **Hepsi geçti.** Görsel değişiklik yok; gerçek bağlantı 1.13 saha paketinde.
- **Kayıt (ayrı küçük yamalar, metinler birebir):** STATUS: `- [x] **1.6b** — Sahne IPC istemcisi eklendi; testler ve tam kapı geçti.` · Günlük: `### 2026-10-29 — 1.6b tamamlandı (ChatGPT/Talvora)` + `- Kart kodu ve testleri birebir uygulandı; tam kapı geçti. Doldurulan boşluklar: yok.` · Bu başlığa ` [x]` ve `- **Kanıt:** Testler ve tam kapı geçti.` Kayıt yaması reddedilirse kod geri alınmaz.
### Denetim 2026-10-29 — D7: reddedilen kabuk saniyede bir yeniden bağlanmasın [x]
- **Bulgu (ORTA):** `ipc.rs` geri çekilmeyi her başarılı `connect`'te sıfırlıyordu. Daemon politikası kabuğu reddedip bağlantıyı hemen kapatırsa kabuk her 1 sn'de yeniden bağlanıyor, daemon her seferinde `loginctl` çalıştırıp uyarı logluyordu (sonsuz log/CPU).
- **Düzeltme (DONE by Claude):** `attempt` yalnız daemon'dan ilk satır alınınca sıfırlanır. Windows tam kapı ve Debian 12 Docker `cargo check`/`cargo test` geçti.

### Denetim 2026-10-29 — D8: niyet yalnız `hello`'dan sonra iletilsin [x]
- **Bulgu (ORTA, 1.9b'de ortaya çıkardı):** `IPCServer` bağlantı kabul edilir edilmez `ForwardIntent`'e izin veriyordu; sahne penceresi henüz dinlemiyorken gelen niyet ack'siz kaybolurdu.
- **Düzeltme (DONE by Claude):** `greeted` alanı; `welcome` yazılınca `true`, bağlantı değişince/kapanınca `false`; öncesinde `ForwardIntent` → `ErrShellOffline`. Test: `TestIPCForwardIntentWaitsForHello`.

### Adım 1.7a — Sunucu: imzalı davet üretimi [x]
- **P-5 kararı (2026-10-29):** Eski 1.7 üçe bölündü. **1.7a** (bu kart) yalnız sunucuda daveti üretir. **1.7b** (daemon ↔ sahne davet çerçeveleri, daemon'un imzalı `invite` isteği) ve **1.7c** (QR kartı, `uqr`, metinler) Claude tarafından 1.9b ile birlikte yazılacak; ajan atlar. Kullanılmış/süresi dolmuş davetin **410** kabulü davet tüketen `POST /v1/pair/redeem`'e, yani **1.8**'e taşındı.
- **Sözleşme (birebir):** `POST /v1/board/invite` imzalı, **gövdesiz** (gövde varsa 400 `{"error":"bad_request"}`, değişiklik yok). Başarı 200, D6 imzalı (`X-TP-Server-Sig`), gövde `{"invite":"<22 karakter base64url, 16 rastgele bayt>","url":"<TP_PUBLIC_URL sonundaki / olmadan>/e/<invite>","expiresAt":<şimdi+60, Unix sn>}`. Veritabanında davet **jetonu tutulmaz**; `invites.id` = `hex(sha256(jeton))`. Yeni davet, aynı tahtanın kullanılmamış davetlerini siler (kullanılmışlar kalır). Tek işlem (transaction).
- **Oku:** `docs/SECURITY.md` §2, ADR 0005, `internal/server/poll.go` (`writeSigned`), `internal/server/server.go`.
- **Dosyalar:** `internal/server/invite.go` (yeni), `internal/server/invite_test.go` (yeni), `internal/server/server.go`, mevcut testlerde **kasıtlı** değişiklik: `authcache_test.go`, `boardauth_test.go`, `enrollment_test.go`, `replay_restart_test.go` (aşağıdaki diff; `signed()` gövdeli istek gönderdiği için "işleyiciye ulaştı" yoklaması 501 yerine 400, gövdesiz yoklama 200 olur), `docs/PROTOCOL.md` (§9 cümlesi), `docs/SECURITY.md` (§2), `docs/STATUS.md`, bu kart.
- **Tam uygulama — `internal/server/invite.go` (yeni, `*** Add File:` + `*** Newline: lf`):**
  ```go
  package server

  import (
  	"crypto/rand"
  	"crypto/sha256"
  	"encoding/base64"
  	"encoding/hex"
  	"encoding/json"
  	"io"
  	"net/http"
  	"strings"
  	"time"
  )

  // InviteTTL is how long a QR invite stays valid (ADR 0005).
  const InviteTTL = 60 * time.Second

  // InviteResponse is the signed body of POST /v1/board/invite.
  type InviteResponse struct {
  	Invite    string `json:"invite"`
  	URL       string `json:"url"`
  	ExpiresAt int64  `json:"expiresAt"`
  }

  // inviteID is the stored form of an invite token: the database never holds
  // the token itself, so a leaked database cannot be replayed into a pairing.
  func inviteID(token string) string {
  	sum := sha256.Sum256([]byte(token))
  	return hex.EncodeToString(sum[:])
  }

  // handleInvite issues a new single-use invite and retires the board's unused ones.
  func (s *Server) handleInvite(w http.ResponseWriter, r *http.Request) {
  	board := authenticatedBoard(r)
  	if body, err := io.ReadAll(r.Body); err != nil || len(body) != 0 {
  		writeJSON(w, http.StatusBadRequest, map[string]string{"error": "bad_request"})
  		return
  	}
  	raw := make([]byte, 16)
  	if _, err := rand.Read(raw); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	token := base64.RawURLEncoding.EncodeToString(raw)
  	expires := s.now().Add(InviteTTL).Unix()

  	tx, err := s.db.BeginTx(r.Context(), nil)
  	if err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	defer func() { _ = tx.Rollback() }()
  	if _, err := tx.ExecContext(r.Context(), "DELETE FROM invites WHERE board_id = ? AND used_at IS NULL", board); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	if _, err := tx.ExecContext(r.Context(), "INSERT INTO invites (id, board_id, expires_at) VALUES (?, ?, ?)",
  		inviteID(token), board, expires); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	if err := tx.Commit(); err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	body, err := json.Marshal(InviteResponse{
  		Invite:    token,
  		URL:       strings.TrimRight(s.cfg.PublicURL, "/") + "/e/" + token,
  		ExpiresAt: expires,
  	})
  	if err != nil {
  		writeJSON(w, http.StatusInternalServerError, map[string]string{"error": "internal"})
  		return
  	}
  	s.writeSigned(w, r, http.StatusOK, body)
  }
  ```
- **Tam uygulama — `server.go` ve mevcut testler (birleşik diff, birebir):**
  ```diff
  diff --git a/internal/server/authcache_test.go b/internal/server/authcache_test.go
  index 76fd647..cbb6921 100644
  --- a/internal/server/authcache_test.go
  +++ b/internal/server/authcache_test.go
  @@ -15,7 +15,7 @@ func TestReplayCacheFailsClosedUntilExpiry(t *testing.T) {
   	s, id, board, now := authFixture(t)
   	w := httptest.NewRecorder()
   	s.Handler().ServeHTTP(w, signed(id, board, *now))
  -	if w.Code != 501 {
  +	if w.Code != 400 {
   		t.Fatal("initial authenticated request failed")
   	}
   	for i := range 16383 {
  @@ -43,7 +43,7 @@ func TestReplayCacheFailsClosedUntilExpiry(t *testing.T) {
   	*now = now.Add(6*time.Minute + time.Second)
   	w = httptest.NewRecorder()
   	s.Handler().ServeHTTP(w, signed(id, board, *now))
  -	if w.Code != 501 || len(s.auth.seen) != 1 {
  +	if w.Code != 400 || len(s.auth.seen) != 1 {
   		t.Fatal("expired replay entries did not clear")
   	}
   }
  diff --git a/internal/server/boardauth_test.go b/internal/server/boardauth_test.go
  index fb047c8..6da3053 100644
  --- a/internal/server/boardauth_test.go
  +++ b/internal/server/boardauth_test.go
  @@ -130,7 +130,7 @@ func TestBoardRequestAuthentication(t *testing.T) {
   		mutate func(*http.Request)
   		want   int
   	}{
  -		{"valid", 0, nil, 501},
  +		{"valid", 0, nil, 400},
   		{"unsigned", 0, func(r *http.Request) { r.Header = http.Header{} }, 401},
   		{"wrong signature", 0, func(r *http.Request) {
   			r.Header.Set(reqsign.HeaderSig, base64.RawURLEncoding.EncodeToString(make([]byte, 64)))
  @@ -138,8 +138,8 @@ func TestBoardRequestAuthentication(t *testing.T) {
   		{"unknown board", 0, func(r *http.Request) { r.Header.Set(reqsign.HeaderBoard, strings.Repeat("f", 64)) }, 401},
   		{"181 seconds old", -181 * time.Second, nil, 401},
   		{"181 seconds ahead", 181 * time.Second, nil, 401},
  -		{"180 seconds old", -180 * time.Second, nil, 501},
  -		{"180 seconds ahead", 180 * time.Second, nil, 501},
  +		{"180 seconds old", -180 * time.Second, nil, 400},
  +		{"180 seconds ahead", 180 * time.Second, nil, 400},
   		{"tampered body", 0, func(r *http.Request) { r.Body = io.NopCloser(strings.NewReader(`{"items":[1]}`)) }, 401},
   		{"tampered path", 0, func(r *http.Request) { r.URL.Path = "/v1/board/events" }, 401},
   		{"tampered query", 0, func(r *http.Request) { r.URL.RawQuery = "cursor=2" }, 401},
  @@ -217,7 +217,7 @@ func TestFutureReplayRetainedForSixMinutes(t *testing.T) {
   	at := now.Add(180 * time.Second)
   	w := httptest.NewRecorder()
   	s.Handler().ServeHTTP(w, signed(id, board, at))
  -	if w.Code != 501 {
  +	if w.Code != 400 {
   		t.Fatalf("initial status %d", w.Code)
   	}
   	*now = now.Add(6 * time.Minute)
  diff --git a/internal/server/enrollment_test.go b/internal/server/enrollment_test.go
  index 8b99fbc..b46ebed 100644
  --- a/internal/server/enrollment_test.go
  +++ b/internal/server/enrollment_test.go
  @@ -93,7 +93,7 @@ func TestInvalidRequestDoesNotConsumeSignatureOrTouchLastSeen(t *testing.T) {
   	}
   	w = httptest.NewRecorder()
   	s.Handler().ServeHTTP(w, signed(id, board, *now))
  -	if w.Code != 501 {
  +	if w.Code != 400 {
   		t.Fatal("invalid request consumed the valid signature")
   	}
   	if err := s.db.QueryRow("SELECT last_seen_at FROM boards WHERE id = ?", board).Scan(&seen); err != nil {
  @@ -117,7 +117,7 @@ func TestSignedQueryAndBodyLimit(t *testing.T) {
   	r.Header.Set(reqsign.HeaderSig, sig)
   	w := httptest.NewRecorder()
   	s.Handler().ServeHTTP(w, r)
  -	if w.Code != 501 {
  +	if w.Code != 200 {
   		t.Fatal("correctly signed query rejected")
   	}
   	r = signed(id, board, *now)
  diff --git a/internal/server/replay_restart_test.go b/internal/server/replay_restart_test.go
  index 3175271..1b2456b 100644
  --- a/internal/server/replay_restart_test.go
  +++ b/internal/server/replay_restart_test.go
  @@ -15,7 +15,7 @@ func TestBoardReplayRejectedAfterRestart(t *testing.T) {
   			original := *now
   			first := httptest.NewRecorder()
   			s.Handler().ServeHTTP(first, signed(id, board, original))
  -			if first.Code != 501 {
  +			if first.Code != 400 {
   				t.Fatalf("original signed request failed: %d", first.Code)
   			}
   			if err := s.Close(); err != nil {
  @@ -51,7 +51,7 @@ func TestBoardReplayRejectedAfterRestart(t *testing.T) {
   			*now = freshTime
   			fresh := httptest.NewRecorder()
   			next.Handler().ServeHTTP(fresh, signed(id, board, *now))
  -			if fresh.Code != 501 {
  +			if fresh.Code != 400 {
   				t.Fatalf("new timestamp was not accepted after restart: %d", fresh.Code)
   			}
   			duplicate := httptest.NewRecorder()
  diff --git a/internal/server/server.go b/internal/server/server.go
  index 010cf9d..38ba5b9 100644
  --- a/internal/server/server.go
  +++ b/internal/server/server.go
  @@ -73,7 +73,7 @@ func (s *Server) Handler() http.Handler {
   
   	// Faz 1: board API (signed requests, docs/SECURITY.md §3).
   	mux.HandleFunc("POST /v1/board/enroll", s.handleEnroll)
  -	mux.Handle("POST /v1/board/invite", s.withBoardAuth(notImplemented(1)))
  +	mux.Handle("POST /v1/board/invite", s.withBoardAuth(http.HandlerFunc(s.handleInvite)))
   	mux.Handle("GET /v1/board/poll", s.withBoardAuth(http.HandlerFunc(s.handlePoll)))
   	mux.Handle("POST /v1/board/events", s.withBoardAuth(http.HandlerFunc(s.handleEvents)))
   
  ```
- **Tam uygulama — `internal/server/invite_test.go` (yeni, önce eklenir ve derleme hatasıyla kırmızı görülür):**
  ```go
  package server

  import (
  	"encoding/base64"
  	"encoding/json"
  	"net/http/httptest"
  	"strings"
  	"testing"
  	"time"
  )

  func TestBoardInviteIssuesSignedSingleUseToken(t *testing.T) {
  	s, id, board, clock := authFixture(t)
  	s.cfg.PublicURL = "https://tahta.example/"
  	w := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", nil)
  	if w.Code != 200 {
  		t.Fatalf("invite = %d %s", w.Code, w.Body.String())
  	}
  	verifyPollSigned(t, s, id, board, "POST", "/v1/board/invite", *clock, nil, w)
  	var got InviteResponse
  	dec := json.NewDecoder(strings.NewReader(w.Body.String()))
  	dec.DisallowUnknownFields()
  	if err := dec.Decode(&got); err != nil {
  		t.Fatal(err)
  	}
  	raw, err := base64.RawURLEncoding.DecodeString(got.Invite)
  	if err != nil || len(raw) != 16 || len(got.Invite) != 22 {
  		t.Fatalf("token %q", got.Invite)
  	}
  	if got.URL != "https://tahta.example/e/"+got.Invite || got.ExpiresAt != clock.Add(60*time.Second).Unix() {
  		t.Fatalf("response %+v", got)
  	}
  	var storedID string
  	var expires int64
  	if err := s.db.QueryRow("SELECT id, expires_at FROM invites WHERE board_id = ?", board).Scan(&storedID, &expires); err != nil {
  		t.Fatal(err)
  	}
  	if storedID != inviteID(got.Invite) || storedID == got.Invite || expires != got.ExpiresAt {
  		t.Fatalf("stored %s %d", storedID, expires)
  	}

  	// A new invite retires the unused one but keeps used ones.
  	if _, err := s.db.Exec("INSERT INTO invites (id, board_id, expires_at, used_at) VALUES ('used', ?, 1, 1)", board); err != nil {
  		t.Fatal(err)
  	}
  	*clock = clock.Add(time.Second)
  	second := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", nil)
  	var next InviteResponse
  	if second.Code != 200 || json.Unmarshal(second.Body.Bytes(), &next) != nil || next.Invite == got.Invite {
  		t.Fatalf("second invite = %d %s", second.Code, second.Body.String())
  	}
  	var ids []string
  	rows, err := s.db.Query("SELECT id FROM invites WHERE board_id = ? ORDER BY id", board)
  	if err != nil {
  		t.Fatal(err)
  	}
  	for rows.Next() {
  		var v string
  		_ = rows.Scan(&v)
  		ids = append(ids, v)
  	}
  	_ = rows.Close()
  	if len(ids) != 2 || !(ids[0] == inviteID(next.Invite) || ids[1] == inviteID(next.Invite)) || !(ids[0] == "used" || ids[1] == "used") {
  		t.Fatalf("invites after second = %v", ids)
  	}

  	// A body is rejected and changes nothing; an unsigned request is 401.
  	*clock = clock.Add(time.Second)
  	bad := pollSigned(t, s, id, board, *clock, "POST", "/v1/board/invite", []byte("{}"))
  	if bad.Code != 400 || !strings.Contains(bad.Body.String(), "bad_request") {
  		t.Fatalf("body = %d %s", bad.Code, bad.Body.String())
  	}
  	var count int
  	_ = s.db.QueryRow("SELECT COUNT(*) FROM invites WHERE board_id = ?", board).Scan(&count)
  	if count != 2 {
  		t.Fatalf("bad request changed invites: %d", count)
  	}
  	unsigned := httptest.NewRecorder()
  	s.Handler().ServeHTTP(unsigned, httptest.NewRequest("POST", "/v1/board/invite", nil))
  	if unsigned.Code != 401 {
  		t.Fatalf("unsigned = %d", unsigned.Code)
  	}
  }
  ```
- **Belgeler:** PROTOCOL §9'daki "`invite` hâlâ 501 döner" cümlesi şu olur: "`invite` Adım 1.7a'dan beri gövdesiz imzalı istekle 60 sn'lik tek kullanımlık davet üretir (200, imzalı `{invite,url,expiresAt}`); gövdeli istek 400'dür." SECURITY §2 madde 1'in sonuna: "Jeton 16 rastgele bayttır; sunucu yalnız SHA-256 özetini saklar; yeni davet aynı tahtanın kullanılmamış davetlerini geçersiz kılar."
- **Yapma:** jetonu veritabanına veya loga yazmak; `/e/<invite>` sayfası, `pair/redeem`, 410 (1.8); daemon/sahne/QR işi (1.7b/1.7c); yeni bağımlılık; `TP_PUBLIC_URL` varsayılanını değiştirmek.
- **Kabul:** `go test -race -count=1 ./internal/server/` temiz (`TestBoardInviteIssuesSignedSingleUseToken` dahil, mevcut testler yukarıdaki diff ile); Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.** Claude kart yazımında kopya depoda `-race` (server/board/e2e) ve Linux vet ile doğruladı.
- **Kayıt (ayrı küçük yamalar, metinler birebir):** STATUS: `- [x] **1.7a** — Sunucu imzalı davet üretimi eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.` · Günlük: `### 2026-10-29 — 1.7a tamamlandı (ChatGPT/Talvora)` + `- Kart kodu ve testleri birebir uygulandı; yarış testi, Linux vet ve tam kapı geçti. Doldurulan boşluklar: yok.` · Bu başlığa ` [x]` ve `- **Kanıt:** Testler, yarış testi, Linux vet ve tam kapı geçti.` Kayıt yaması reddedilirse kod geri alınmaz.

- **Kanıt:** Testler, yarış testi, Linux vet ve tam kapı geçti.

### Adım 1.8a — Sözleşme ve reducer: tahtada eşleştirme onayı [x]
- **P-5/1.8 kararı (2026-10-29):** Eski 1.8 dörde bölündü: **1.8a** sözleşme + reducer (bu kart), **1.8b** sunucu (`pair/redeem` + 410, `pair/status`, tahtanın imzalı kararı), **1.8c** sahne onay kartı ve kararın daemon'a iletilmesi, **1.8d** telefon eşleştirme ekranı. 1.8b–1.8d'yi Claude yöntem kartı olarak sırayla yazacak; ajan atlar.
- **Neden:** İlk kez görülen cihaz yalnız tahtada fiziksel onayla sahip cihaz olur (ADR 0005, SECURITY §2). Bekleyen onay tahtanın durumudur; telefon kendini asla onaylayamaz.
- **Oku:** ADR 0005, `docs/SECURITY.md` §2, `docs/CONVENTIONS.md` "Sözleşme değişikliği sırası", `docs/PROTOCOL.md` §3–§5, `packages/core/src/reduce.ts` (`system.controller` deseni).
- **Dosyalar (yalnız bunlar, CONVENTIONS sırasıyla):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/state-snapshot.json`, `contracts/fixtures/valid/intent-system-approval.json` (yeni), `contracts/fixtures/valid/intent-approval-decide-board.json` (yeni), `packages/protocol/src/state.ts`, `packages/protocol/src/intents.ts`, `packages/core/src/reduce.ts`, `packages/core/src/approval.test.ts` (yeni), `packages/core/src/restore.test.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `docs/PROTOCOL.md`, `docs/STATUS.md`, bu kart. `contracts/fixtures/invalid/` korumalıdır, **değişmez**.

- **Sözleşme (birebir değerler):**
  - Yeni niyet `system.approval` (yalnız `origin: "system"`): args ya `{pairingId, deviceName}` ya `{pairingId: null}` (kartı kapatır). Yeni niyet `approval.decide` (yalnız `origin: "board"`): args `{pairingId, accept}`, `accept` boolean.
  - `pairingId` deseni `^[A-Za-z0-9_-]{22}$` (16 rastgele bayt, padding'siz base64url). `deviceName` 1–40 karakter.
  - `BoardState`'e **zorunlu** alan `approval`: `null` ya da `{pairingId, deviceName}`; şemada `required` listesine eklenir, `additionalProperties: false` korunur.
  - Hata kodları mevcut kümeden: yanlış kaynak → `forbidden` (iletiler `"<type> is system-only"` / `"<type> is board-only"`); bozuk args → `bad_args`; bekleyen onay yok veya `pairingId` farklı → `invalid_state` (`"no such pending approval"`).

- **Yöntem (sırayla):**
  1. **Şema:** `intents.schema.json`'a `lease.end`'den sonra `approval.decide`, ardından `system.approval` girdisi. `system.approval` iki dallı `oneOf`'tur — `system.controller` girdisini örnek al (null dal yalnız `pairingId: {"type":"null"}`). `state.schema.json`'da `properties` içine `approval` (`oneOf` null | nesne), `required`'a `"approval"`.
  2. **Fixture:** `state-snapshot.json`'da `controller`'dan sonra `"approval": null`. İki yeni geçerli fixture: `intent-system-approval.json` (`baseRev` 0, `pairingId` `Qm9hcmRQYWlyaW5nMDAwMQ`, `deviceName` `Ayşe'nin telefonu`) ve `intent-approval-decide-board.json` (`baseRev` 3, aynı `pairingId`, `accept: true`); kimlikler mevcut fixture'larla aynı biçimde (26 karakter, mevcutlardan farklı). `node scripts/validate-contracts.mjs` ve iki dilin fixture testleri geçer.
  3. **`packages/protocol`:** `state.ts`'e `export type Approval = { pairingId: string; deviceName: string }` ve `BoardState.approval: Approval | null`. `intents.ts`'e iki niyet (`IntentArgs`, `INTENT_TYPES` — `approval.decide` `lease.end`'den sonra, `system.approval` en sonda), `SYSTEM_ONLY`'ye `system.approval`, yeni `export const BOARD_ONLY: ReadonlySet<IntentType> = new Set<IntentType>(['approval.decide'])`, `LIMITS.deviceNameMax: 40`, `export const PAIRING_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/`.
  4. **Reducer:** `initialState()` `approval: null` döner. `reduce()`'da `SYSTEM_ONLY` satırının hemen altına `BOARD_ONLY` denetimi (aşağıdaki örnek). `apply()`'a iki `case`, `system.controller` deseniyle: önce `onlyKeys`, sonra tip/aralık, sonra durum. `approval.decide` başarıda yalnız `approval: null` yapar (karar sunucuya 1.8c'de gider); `accept` reducer'da başka bir şeyi değiştirmez.
  5. **Derleyicinin gösterdiği yerler:** `BoardState` alanı zorunlu olduğu için `tsc` `restore.test.ts` ve `ipcLink.test.ts`'deki nesne sabitlerini gösterir; her birine yalnız `approval` alanı eklenir. `ipcLink.ts` `parseBoardState`: `onlyKeys` listesine `'approval'`, `controller` denetiminden sonra `approval` denetimi (null ya da desen + 1–40 karakter ad, `PAIRING_ID_PATTERN` ve `LIMITS.deviceNameMax` ile).
  6. **Belge:** PROTOCOL §3 `BoardState` tablosuna `approval` satırı; §4 niyet tablosuna iki satır (kaynak sütununda `system` / `board`); "Telefon kendi onayını veremez; `approval.decide` yalnız tahtadaki dokunuştur" cümlesi.

- **Örnek kod (kaynak denetimi, birebir):**
  ```ts
  if (SYSTEM_ONLY.has(type) && ctx.origin !== 'system') return reject('forbidden', `${type} is system-only`)
  if (BOARD_ONLY.has(type) && ctx.origin !== 'board') return reject('forbidden', `${type} is board-only`)
  ```
  ```ts
  case 'approval.decide': {
    if (!onlyKeys(args, ['pairingId', 'accept'])) return reject('bad_args', 'unexpected args')
    // ... tip denetimi: PAIRING_ID_PATTERN ve typeof accept === 'boolean'
    if (state.approval?.pairingId !== args.pairingId) return reject('invalid_state', 'no such pending approval')
    return { ok: true, state: { ...state, approval: null } }
  }
  ```

- **Yapma:** `approval.decide`'ı `controller` veya `system` kaynağından kabul etmek; reducer'da cihaz kaydı, zaman aşımı veya sunucu işi; `contracts/fixtures/invalid/` değiştirmek; Go tarafında niyet tipi listesi eklemek (Go zarfı yalnız yapı olarak doğrular); sahne/telefon arayüzü (1.8c/1.8d); yeni bağımlılık.

- **Kabul (testleri ajan yazar; adlar birebir):**
  - `packages/core/src/approval.test.ts` → `describe('approval intents')`:
    - `it('system.approval opens and clears the card, system origin only')`: `system` kaynağıyla `{pairingId, deviceName:'Ayşe'}` → `approval` dolu durum; `{pairingId:null}` → `initialState()`; `controller` ve `board` kaynağı → `forbidden`; `pairingId:'short'`, boş ad, 41 karakter ad, `deviceName` eksik, `{pairingId:null, deviceName:'A'}` → `bad_args`.
    - `it('approval.decide closes the matching card, board origin only')`: bekleyen kartta `accept` `true` ve `false` → ikisi de `approval: null`; `controller`/`system` → `forbidden`; farklı `pairingId` ve onay yokken → `invalid_state`; `accept` eksik, `accept:'yes'`, fazla alan → `bad_args`.
  - `ipcLink.test.ts`: `saved` nesnesine dolu `approval`; `rejects malformed snapshots` listesine `approval` alanı olmayan nesne ve `pairingId:'short'` olan nesne eklenir (ikisi de `null`).
  - `node scripts/validate-contracts.mjs` → "fixture'lar şemayla uyumlu"; tam kapı **Hepsi geçti.**
  - Claude bu yöntemi kopya depoda denedi: aynı dosya listesiyle hızlı kapı geçti.

- **Kayıt (ayrı küçük yamalar):** STATUS: `- [x] **1.8a** — Eşleştirme onayı sözleşmesi ve reducer eklendi; testler ve tam kapı geçti.` · Günlük: `### 2026-10-29 — 1.8a tamamlandı (ChatGPT/Talvora)` + kısa kanıt + `Doldurulan boşluklar: <eklenen iç yardımcılar ya da yok>` · Bu başlığa ` [x]` ve `- **Kanıt:** …`. Kayıt yaması reddedilirse kod geri alınmaz.

- **Kanıt:** Onay niyetlerinin iki kabul testi, IPC testleri, geçerli fixture doğrulaması ve tam kalite kapısı geçti.

### Adım 1.8b — Sunucu: davet tüketimi (410), eşleştirme durumu, tahtanın kararı [x]
- **Neden:** Telefon QR'daki daveti kullanır; sunucu daveti tek seferde tüketir, tahtaya onay kartı (`system.approval`, 1.8a) gönderir. Tahta kararını imzalı olarak bildirir; onaylanan cihaz `devices`'a sahip cihaz olarak yazılır (ADR 0005, SECURITY §2).
- **Oku:** `docs/SECURITY.md` §2, ADR 0005, `internal/server/invite.go` (jeton/özet deseni), `internal/server/queue.go` (`Enqueue`), `internal/server/poll.go` (`writeSigned`), `internal/server/authcache.go` (`allowEnrollment`), `internal/server/store/migrations/0001_init.sql` (`invites`, `pairings`, `devices`).
- **Dosyalar (yalnız bunlar):** `internal/server/pair.go` (yeni), `internal/server/pair_test.go` (yeni), `internal/server/authcache.go`, `internal/server/server.go`, `internal/server/server_test.go` (kasıtlı tek değişiklik, aşağıda), `docs/PROTOCOL.md`, `docs/SECURITY.md`, `docs/STATUS.md`, bu kart. Migration **eklenmez** (tablolar 0001'de var).

- **Sözleşme (birebir değerler):**
  - **`POST /v1/pair/redeem`** (telefon, imzasız). Gövde en çok 4096 bayt, tek JSON nesnesi, bilinmeyen alan yok: `{"invite","devicePublicKey","deviceName"}`.
    - `invite`: `^[A-Za-z0-9_-]{22}$`. `devicePublicKey`: padding'siz base64url, sıkıştırılmamış P-256 noktası (65 bayt) — `crypto/ecdh` `P256().NewPublicKey` kabul etmeli. `deviceName`: 1–40 **UTF-16 birimi** (TS `string.length` ile aynı sayım), kontrol karakteri ve `U+FFFD` yok.
    - Hız sınırı: IP başına dakikada 5 (kapsam `"pair"`, kayıt kapsamından ayrı) → 429 `{"error":"rate_limited"}`. Doğrulama hatası → 400 `{"error":"bad_request"}`.
    - Davet bilinmiyor, kullanılmış veya süresi geçmiş → **410** `{"error":"invite_gone"}` (üçü ayırt edilmez).
    - Başarı 200 `{"pairingId":"<22 karakter>","status":"pending_approval"|"approved"}`. Aynı tahtada iptal edilmemiş `devices` kaydı olan anahtar → doğrudan `approved`, onay kartı **gönderilmez**.
    - `pending_approval` ise tahta kuyruğuna `system.approval` zarfı: `v:1, kind:"intent", id:<16 rastgele bayt base64url>, baseRev:0, args:{"pairingId","deviceName"}`. Kuyruğa yazılamazsa eşleştirme `expired` yapılır, Warn log `"pairing approval enqueue failed"` ve 503 `{"error":"board_unavailable"}`.
  - **`GET /v1/pair/status/{pairingId}`** (telefon): 200 `{"status":"pending_approval"|"approved"|"rejected"|"expired"}`; desen dışı veya bilinmeyen id → 404 `{"error":"not_found"}`. `pending_approval` olup `created_at`'tan bu yana **300 sn'den fazla** geçmişse `expired` döner (yazmadan hesaplanır).
  - **`POST /v1/board/pairing/decide`** (tahta, `withBoardAuth` ile imzalı). Gövde `{"pairingId","accept"}`, bilinmeyen alan yok, `accept` zorunlu boolean → aksi 400 `{"error":"bad_request"}`. Bu tahtaya ait değil/bilinmiyor → 404 `{"error":"not_found"}`. Süresi geçmiş → 409 `{"error":"expired"}`; zaten karar verilmiş → 409 `{"error":"already_decided"}`. Başarı **200, D6 imzalı** (`writeSigned`) gövde `{"status":"approved"}` veya `{"status":"rejected"}`. Hatalar imzasız (`writeJSON`).
  - Sabitler: `PairingTTL = 5 * time.Minute`; durum dizeleri `pending_approval`, `approved`, `rejected`, `expired` dışa açık sabitler olarak (`PairingPending` …).

- **Yöntem (sırayla):**
  1. **`authcache.go`:** `allowEnrollment`'ın gövdesini `allowPerIP(r *http.Request, now time.Time, scope string) bool`'a taşı; anahtar `sha256(scope + "\x00" + client)`; `allowEnrollment` yalnız `return s.allowPerIP(r, now, "enroll")`. Kayıt davranışı değişmez (mevcut 429 testleri değişmeden geçer).
  2. **`pair.go` — redeem:** sıra: hız sınırı → `MaxBytesReader(4096)` + `DisallowUnknownFields` + tek nesne → alan doğrulama → yeni `pairingId` → **tek işlem (transaction)**: daveti atomik tüket, bilinen cihazı ara, `pairings` satırını yaz, commit → (yalnız `pending` ise) **commit'ten sonra** `Enqueue`. `Enqueue` kendi işlemini açar ve `SetMaxOpenConns(1)` vardır: işlem açıkken çağırmak kilitlenir.
  3. **`pair.go` — status:** desen denetimi, tek `SELECT status, created_at`, süre hesabı yardımcı fonksiyonla (karar ucu da aynısını kullanır).
  4. **`pair.go` — decide:** tek işlem: `pairings` satırını **`id` ve `board_id` ile birlikte** oku (başka tahtanın eşleştirmesine karar verilemez) → süre/durum denetimi → kabulse `devices` upsert → `pairings.status` güncelle → commit → imzalı yanıt.
  5. **`server.go`:** `redeem` ve `status` rotaları `notImplemented(1)` yerine yeni işleyicilere; `POST /v1/board/pairing/decide` `withBoardAuth` ile, `events` rotasının altına.
  6. **`server_test.go`:** `TestPhaseOneEndpointsAreExplicitlyUnimplemented` artık `POST /v1/pair/redeem` yerine `GET /v1/controller/ws` yoklar (`http.Get(ts.URL + "/v1/controller/ws")`); başka satır değişmez.
  7. **Belgeler:** PROTOCOL §9'a üç ucun yukarıdaki sözleşmesi (kısa tablo). SECURITY §2 madde 3'ün sonuna: "Davet tek işlemde tüketilir; bilinmeyen/kullanılmış/süresi geçmiş davet aynı 410'u alır. Onay 5 dk içinde verilmezse eşleştirme düşer. Kayıtlı cihaz yeniden davetle gelirse onaysız `approved` olur."

- **Örnek kod (güvenlik açısından kritik; mantık ve SQL birebir):**
  ```go
  // Atomik tek kullanım: aynı davetle iki eşzamanlı istekten yalnız biri satır alır.
  err = tx.QueryRowContext(ctx,
      "UPDATE invites SET used_at = ? WHERE id = ? AND used_at IS NULL AND expires_at >= ? RETURNING board_id",
      now, inviteID(req.Invite), now).Scan(&board)
  if errors.Is(err, sql.ErrNoRows) { /* 410 invite_gone */ }
  ```
  ```go
  // Onay: aynı anahtar daha önce iptal edildiyse yeniden etkinleşir, ikinci satır oluşmaz.
  `INSERT INTO devices (id, board_id, public_key, name, approved_at) VALUES (?, ?, ?, ?, ?)
   ON CONFLICT (board_id, public_key) DO UPDATE SET name = excluded.name, approved_at = excluded.approved_at, revoked_at = NULL`
  ```
  ```go
  // TS LIMITS.deviceNameMax ile aynı sayım (string.length = UTF-16 birimi).
  n := len(utf16.Encode([]rune(name)))
  ```

- **Yapma:** daveti veya `pairingId`'yi loglamak; `pairings`'e jeton yazmak; `Enqueue`'yu işlem içinde çağırmak; `decide`'da `board_id` koşulunu atlamak; telefondan onay ucu; lease/WebSocket (1.9/1.10); 6 haneli kod yolu; yeni bağımlılık (yalnız stdlib `crypto/ecdh`, `unicode/utf16`); migration.

- **Kabul (testleri ajan yazar; adlar birebir, `pair_test.go`):**
  - `TestPairRedeemQueuesApprovalAndConsumesInvite`: geçerli redeem → 200 `pending_approval`, 22 karakterlik `pairingId`; tahta kuyruğunda tam bir zarf, `protocol.Decode` geçer, `type` `system.approval`, `args` tam `{"deviceName":"Ayşe'nin telefonu","pairingId":"<id>"}`; aynı davetle ikinci redeem → 410 `invite_gone`.
  - `TestPairRedeemRejectsBadInput`: kısa davet, 65 sıfır baytlık anahtar, boş ad, 41 × `ş`, fazla alan → 400; süresi geçmiş davet ve hiç verilmemiş davet → 410; aynı IP'den 5 istek sonrası 6.'sı → 429.
  - `TestPairingDecideRegistersDevice`: redeem → status `pending_approval` → imzalı karar `accept:true` → 200 gövde tam `{"status":"approved"}` ve imza `verifyPollSigned` ile geçer; `devices`'ta tek etkin satır; status `approved`; ikinci karar → 409 `already_decided`; aynı anahtarla yeni davet → doğrudan `approved` ve kuyruğa yeni zarf girmez.
  - `TestPairingDecideRejectAndExpiry`: `accept:false` → `{"status":"rejected"}`; 300 sn'den sonra karar → 409 `expired`; bilinmeyen id → 404; hiç `devices` satırı yok; `GET /v1/pair/status/not-a-valid-id` → 404.
  - Mevcut tüm sunucu testleri (kayıt 429 dahil) değişmeden geçer; `go test -race -count=1 ./internal/...` temiz; Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.**
  - Claude bu yöntemi kopya depoda denedi: dört test, `-race ./internal/...` ve Linux vet geçti.

- **Kayıt (ayrı küçük yamalar):** STATUS: `- [x] **1.8b** — Sunucu eşleştirme uçları eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.` · Günlük: `### <tarih> — 1.8b tamamlandı (ChatGPT/Talvora)` + kısa kanıt + `Doldurulan boşluklar: <eklenen iç yardımcılar ya da yok>` · Başlığa ` [x]` ve `- **Kanıt:** …`. Kayıt yaması reddedilirse kod geri alınmaz.
- **Kanıt:** Dört kabul testi, Go internal paketlerinde yarış testi, Linux vet ve tam kalite kapısı `Hepsi geçti.` sonucuyla tamamlandı.

### Adım 1.8c — Tahtanın kararı: sahne → daemon çerçevesi ve imzalı sunucu çağrısı [x]
- **Neden:** Öğretmen tahtadaki onay kartına dokununca (1.8a `approval.decide`, yalnız `board` kaynağı) karar sunucuya ulaşmalı (1.8b `POST /v1/board/pairing/decide`). Bu kart yalnız iki uçtaki parçaları kurar: sahnenin `decision` çerçevesi ve daemon'un imzalı istemci yöntemi. İkisini birbirine bağlayan daemon döngüsü 1.9b'dedir; onay kartının görünümü 1.8e'dedir.
- **Oku:** Adım 1.8a, 1.8b, `internal/board/transport.go` (`Send`: uç seçimi, imza, `verifySignature`), `internal/board/ipc.go` (`Frame`), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/StageWindow.tsx` (`dispatch`).
- **Dosyalar (yalnız bunlar):** `internal/board/pairing.go` (yeni), `internal/board/pairing_test.go` (yeni), `internal/board/ipc.go` (yalnız `Frame`'e iki alan), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/sahne/src/StageWindow.tsx`, `docs/PROTOCOL.md` (§8 tablosu), `docs/STATUS.md`, bu kart.

- **Sözleşme (birebir değerler):**
  - Yeni IPC çerçevesi (kabuk → hizmet): `{"t":"decision","pairingId":"<22 karakter>","accept":true|false}`. `Frame`'e `PairingID string `json:"pairingId,omitempty"`` ve `Accept *bool `json:"accept,omitempty"`` (yorum `// decision`). `IPCServer` bu çerçeveyi ayrıştırmaz; diğer çerçeveler gibi `Handler`'a gider.
  - `func Decision(f Frame) (pairingID string, accept bool, ok bool)`: `ok` yalnız `f.T == "decision"`, `pairingId` `^[A-Za-z0-9_-]{22}$` ve `Accept != nil` ise.
  - `var ErrPairingClosed = errors.New("pairing no longer pending")` — sunucu 404 veya 409 döndüğünde; çağıran yeniden denemez.
  - `func (l *LongPoll) DecidePairing(ctx context.Context, pairingID string, accept bool) (string, error)`: geçersiz id → istek atmadan hata. `POST /v1/board/pairing/decide`, gövde tam `{"pairingId":"…","accept":…}` (alan sırası bu). 200 dışı: 404/409 → `ErrPairingClosed`; diğer → `ErrPollStatus` + HTTP kodu. 200'de gövde en çok 1024 bayt; D6 imzası doğrulanmazsa `ErrServerSignature`; gövde bilinmeyen alansız `{"status":"approved"|"rejected"}` olmalı ve `approved` ⇔ `accept` (çelişki → `ErrPollStatus`). Dönen değer `"approved"` veya `"rejected"`. Hata sayacına (`failures`) ve `Skip`'e **dokunmaz**.
  - Sahne: `export function decisionFrame(pairingId: string, accept: boolean): string` → tam `{"t":"decision","pairingId":…,"accept":…}`. `StageWindow.dispatch` yalnız **`type === 'approval.decide'` ve `out.ack.ok`** ise, `state` gönderiminden sonra `decisionFrame` gönderir.

- **Yöntem (sırayla):**
  1. Testleri yaz (aşağıdaki adlarla) → kırmızı.
  2. `pairing.go`: `Send`'in uç seçme ve imzalama adımlarını izle (`l.endpoint`, `endpointRequestURL`, `reqsign.Sign`, aynı dört başlık, `l.httpClient()`); `l.mu`/`l.recv` kilitlerini **alma** (karar bekleyen bir poll'u beklememeli, D5). İmza doğrulamasında `l.verifySignature(res, "POST", path, when, sig, data)` (D6 bağlaması) kullan.
  3. Yanıt sırası: durum kodu → gövde sınırı → imza → JSON → `accept` tutarlılığı.
  4. `ipc.go`: yalnız iki `Frame` alanı; `handle` döngüsü değişmez.
  5. Sahne: `ipcLink.ts`'e `decisionFrame` (`persistFrame`'in üstüne), `StageWindow.tsx` import'u ve `dispatch` içinde yukarıdaki koşullu gönderim (örnek kod).
  6. PROTOCOL §8 tablosuna satır: `decision` | kabuk → hizmet | `{ pairingId, accept }` (yalnız tahtadaki başarılı `approval.decide` sonrası).

- **Örnek kod:**
  ```tsx
  // StageWindow.dispatch, state gönderiminden sonra:
  // Only a successful board touch reaches the server as a decision (ADR 0005).
  if (type === 'approval.decide' && out.ack.ok) {
    const { pairingId, accept } = args as { pairingId: string; accept: boolean }
    sendToDaemon(decisionFrame(pairingId, accept))
  }
  ```
  ```go
  // DecidePairing: tutarlılık denetimi — imzalı ama kararla çelişen gövde kabul edilmez.
  if err := dec.Decode(&out); err != nil || (out.Status != "approved" && out.Status != "rejected") ||
      (out.Status == "approved") != accept {
      return "", fmt.Errorf("%w: decision body", ErrPollStatus)
  }
  ```

- **Yapma:** `decision` çerçevesini `controller`/`system` kaynaklı niyetten üretmek; `IPCServer`'da kararı işlemek veya sunucuyu çağırmak; `daemon.go`'ya bağlamak (1.9b); yeniden deneme döngüsü; `failures`/`Skip`; onay kartı görünümü veya metni (1.8e); yeni bağımlılık.

- **Kabul (testleri ajan yazar; adlar birebir):**
  - `internal/board/pairing_test.go`:
    - `TestDecisionFrame`: geçerli kabul ve ret çerçeveleri doğru değer döner; kısa id, `accept` yok ve `T:"out"` → `ok=false`.
    - `TestDecidePairing` (tablo, `fakeLongPollServer`/`newFakePoll` ile): imzalı 200 `approved`+`accept:true` → `"approved"`; imzalı 200 `rejected`+`accept:false` → `"rejected"`; imzalı 200 `approved`+`accept:false` → `ErrPollStatus`; imzasız 200 → `ErrServerSignature`; 409 ve 404 → `ErrPairingClosed`; 503 HTML → `ErrPollStatus`; her durumda istek yolu `/v1/board/pairing/decide`; geçersiz id → istek atılmadan hata.
  - `ipcLink.test.ts` `builds hello, out and persist frames` testine: `decisionFrame('Qm9hcmRQYWlyaW5nMDAwMQ', false)` tam `{"t":"decision","pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","accept":false}`.
  - `go test -race -count=1 ./internal/board/` temiz; Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.**
  - Claude bu yöntemi kopya depoda denedi: iki Go testi (`-race`), vitest, tsc, hızlı kapı ve Linux vet geçti.

- **Kayıt (ayrı küçük yamalar):** STATUS: `- [x] **1.8c** — Tahtanın kararı için IPC çerçevesi ve imzalı sunucu çağrısı eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.` · Günlük: `### <tarih> — 1.8c tamamlandı (ChatGPT/Talvora)` + kısa kanıt + `Doldurulan boşluklar: …` · Başlığa ` [x]` ve `- **Kanıt:** …`. Kayıt yaması reddedilirse kod geri alınmaz.
- **Kanıt:** İki Go kabul testi ve sahne IPC testi geçti; Go yarış testi, Linux vet ve tam kalite kapısı `Hepsi geçti.` sonucunu verdi.

### Adım 1.9 — Lease: tek sahip cihaz, kalp atışı, devir, düşürme [x]
- **Neden:** Kontrol hakkı yalnız tahtanın sahip cihazındadır, aynı anda tektir ve zamanla bitmez (ADR 0005, SECURITY §4). Rozet `BoardState.controller` ile her an görünür; tahtadan dokunarak düşürülür.
- **Oku:** ADR 0005, `docs/SECURITY.md` §4, `internal/server/store/migrations/0001_init.sql` (`leases`, `devices`), `internal/server/pair.go` (rastgele jeton, işlem deseni), `internal/server/queue.go` (`Enqueue`), `internal/board/pairing.go` (`DecidePairing` deseni), `internal/board/link.go`, `apps/sahne/src/StageWindow.tsx` (`dispatch`).
- **Dosyalar:** `internal/server/lease.go` (yeni), `internal/server/lease_test.go` (yeni), `internal/server/server.go`, `cmd/tahtapilot-server/main.go`, `internal/board/lease.go` (yeni), `internal/board/lease_test.go` (yeni), `internal/board/link.go`, `internal/board/link_test.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/sahne/src/StageWindow.tsx`, `docs/PROTOCOL.md` (§8, §9), `docs/SECURITY.md` (§4).
- **Kararlar (birebir):**
  - Sabitler (`lease.go`): `LeaseHeartbeat = 30 * time.Second`, `LeaseTimeout = 2 * time.Minute`, `LeaseSweepInterval = 15 * time.Second`. Bitiş nedenleri (`leases.end_reason`): `"replaced"`, `"timeout"`, `"phone"`, `"board"`.
  - `func (s *Server) AcquireLease(ctx context.Context, board, deviceID string) (leaseID string, err error)`: tek işlem — cihaz bu tahtada etkin değilse (`devices.revoked_at IS NULL` değil/yok) `ErrDeviceUnknown = errors.New("device not approved for board")`; etkin lease varsa `ended_at = now, end_reason = 'replaced'`; yeni satır (`id` = 16 rastgele bayt base64url, `granted_at = last_heartbeat_at = now`). Commit'ten **sonra** tahta kuyruğuna `system.controller` `{name: <devices.name>, since: <now UTC, time.RFC3339>}`.
  - `func (s *Server) Heartbeat(ctx context.Context, leaseID string) bool` — yalnız `ended_at IS NULL` ise `last_heartbeat_at = now`; etkilenen satır 1 ise `true`.
  - `func (s *Server) EndLease(ctx context.Context, leaseID, reason string) bool` — yalnız açıksa kapatır. Kapattıysa ve neden `"phone"` **değilse** tahta kuyruğuna `system.controller` `{name: null}` (telefonun `lease.end` niyeti zaten tahtaya gider, 1.10a).
  - `func (s *Server) RunLeaseSweeper(ctx context.Context)`: her `LeaseSweepInterval`'da `last_heartbeat_at < now − 120` olan açık lease'leri `EndLease(…, "timeout")`. `cmd/tahtapilot-server/main.go` `ListenAndServe` goroutine'inden önce `go app.RunLeaseSweeper(ctx)`.
  - Tahtadan düşürme: imzalı `POST /v1/board/lease/end` (gövdesiz, gövde varsa 400 `{"error":"bad_request"}`) → tahtanın açık lease'i `EndLease(…, "board")`; açık lease yoksa da başarı. Yanıt **204, D6 imzalı** (`writeSigned`, gövdesiz). Rota `withBoardAuth` ile `pairing/decide`'ın altına.
  - Tahta tarafı: `func (l *LongPoll) EndLease(ctx context.Context) error` — `DecidePairing`'in deseni; yalnız imzalı 204 başarı; diğer durumlar `ErrPollStatus` (+ HTTP kodu) veya `ErrServerSignature`. Yeni IPC çerçevesi kabuk → hizmet `{"t":"release"}`; `link.OnShellFrame` onu ayrı goroutine'de `EndLease` ile en çok 3 deneme (`PollRetryDelay`), kayıttan önce Warn `"lease release before enrollment dropped"`, başarısızlıkta Warn `"lease release not delivered"`.
  - Sahne: `export function releaseFrame(): string` → tam `{"t":"release"}`. `StageWindow.dispatch` yalnız `type === 'lease.end' && out.ack.ok` ise (yerel dokunuş) `state`'ten sonra `releaseFrame()` gönderir.
- **Yap (sıra):** 1) testler; 2) sunucu `lease.go` + rota + `main.go`; 3) `board/lease.go` + `link.go` `release` dalı (`carrier` arayüzüne `EndLease` eklenir; sahte carrier güncellenir); 4) sahne çerçevesi; 5) belgeler: PROTOCOL §9'a `lease/end`, §8 tablosuna `release`; SECURITY §4'e sabitler ve "devir ilkini `replaced` ile kapatır, ilk cihaz 1.10a'da bilgilendirilir".
- **Yapma:** lease'i ders/zil ile bitirmek; sahip olmayan cihaza lease; WebSocket (1.10a); `system.controller`'ı işlem içinde kuyruğa yazmak (`SetMaxOpenConns(1)`); lease kimliğini loglamak.
- **Kabul:**
  - `lease_test.go`: `TestAcquireLeaseQueuesController` (kuyrukta `system.controller` `name` cihaz adı, `since` RFC3339), `TestAcquireLeaseReplacesPrevious` (ilk lease `replaced`, tek açık lease — `leases_active_board` dizini), `TestAcquireLeaseRejectsUnknownDevice` (iptal edilmiş cihaz dahil → `ErrDeviceUnknown`), `TestHeartbeatAndTimeout` (saat 119 sn → açık; 121 sn + süpürme → `timeout` ve kuyrukta `{name:null}`), `TestEndLeaseReasons` (`phone` → kuyruğa null yazılmaz; `board` → yazılır; ikinci `EndLease` `false`), `TestBoardLeaseEnd` (imzalı 204 + D6 imza; gövdeli 400; imzasız 401).
  - `internal/board/lease_test.go`: `TestEndLease` (tablo: imzalı 204 → nil; imzasız 204 → `ErrServerSignature`; 503 → `ErrPollStatus`; yol `/v1/board/lease/end`).
  - `link_test.go`: `TestLinkReleaseRetries` (başarı 1 çağrı, üç hata 3 çağrı, kayıttan önce düşer).
  - `ipcLink.test.ts`: `releaseFrame()` tam `{"t":"release"}`.

- **Kanıt:** Altı sunucu, bir tahta ve bir daemon release kabul testi, dört sahne IPC testi, iki Go paketinde yarış testi ve CGO'suz Linux vet geçti; tam kalite kapısı `Hepsi geçti.` sonucuyla tamamlandı.

### Adım 1.9b — Daemon taşıyıcı döngüsü (sunucu ↔ kabuk) [x]
- **Neden:** 1.4 (long-poll), 1.5 (IPC), 1.6 (kabuk köprüsü) ve 1.8c (karar) parçaları hazır ama birbirine bağlı değil. Bu kart daemon'da sunucudan gelen niyetleri kabuğa, kabuğun `ack`/`state` çıktısını ve onay kararlarını sunucuya taşır. **Lease denetimi bu kartta yok** (1.9); sunucu, telefonun `system.*` niyeti göndermesini 1.10'da reddeder.
- **Oku:** `internal/board/daemon.go`, `transport.go` (`Receive`, `Send`, `PollRetryDelay`), `ipc.go` (`ShellHandler`, `ForwardIntent`, `Send`), `pairing.go` (`Decision`, `DecidePairing`, `ErrPairingClosed`), `apps/sahne/src/ipcLink.ts`, `StageWindow.tsx`, PROTOCOL §2.4 (`sync`).
- **Dosyalar (yalnız bunlar):** `internal/board/link.go` (yeni), `internal/board/link_test.go` (yeni), `internal/board/daemon.go`, `internal/board/daemon_enroll_test.go` ve `internal/board/daemon_retry_test.go` (kasıtlı, aşağıda), `internal/e2e/daemon_link_test.go` (yeni), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/sahne/src/StageWindow.tsx`, `docs/PROTOCOL.md` (§8), `docs/STATUS.md`, bu kart.

- **Sözleşme (birebir değerler):**
  - Sabitler: `MaxPendingOut = 256` (sunucuya gitmeyi bekleyen kabuk çıktısı), `MaxDecisionAttempts = 3`.
  - **Kaynak kuralı:** sunucudan gelen niyetin `Type`'ı `system.` ile başlıyorsa `origin` = `"system"`, aksi halde `"controller"`. (Kuyruk imzalıdır ve yalnız sunucu `system.*` üretir.)
  - **Sunucu → kabuk:** `intent` → `ForwardIntent(origin, json(env))`. `ErrShellOffline` → kuyruğa `protocol.NewAckError(env.ID, protocol.CodeShellOffline, "shell not connected")`. Diğer hata → Warn `"intent not forwarded"`. `sync` zarfı → kabuğa `Frame{T: "sync"}` (kabuk yoksa sessiz). Diğer türler yok sayılır.
  - **Kabuk → sunucu (`ShellHandler.OnShellFrame`):** `out` → `protocol.Decode` geçmeli ve tür `ack` veya `state` olmalı, yoksa Warn `"ipc out frame rejected"`; geçerliyse sıraya eklenir. Sıra 256'yı aşarsa **en eski** atılır, Warn `"shell output dropped"`. `decision` → `Decision(f)` geçmezse Warn `"ipc decision frame rejected"`; kayıt bitmeden gelirse Warn `"pairing decision before enrollment dropped"`; aksi halde ayrı goroutine'de `DecidePairing`, en çok 3 deneme, aralarda `PollRetryDelay(attempt, rand)`, `ErrPairingClosed`'da hemen dur (Warn `"pairing decision refused: no longer pending"`), başarıda Info `"pairing decision delivered"` + `status`, 3 hatadan sonra Warn `"pairing decision not delivered"`.
  - **Gönderim:** sıradaki çıktı **sırasıyla** partiler hâlinde `Send`; parti en çok 32 zarf **ve** `{"envelopes":[…]}` gövdesi en çok `protocol.MaxEventsBody`. Başarısız parti sırada kalır, `PollRetryDelay` ile yeniden denenir (Warn `"shell output send failed"`). Başarıdan sonra yalnız gönderilen kayıtlar silinir.
  - **Alma:** `Receive` hata verirse Warn `"long-poll failed"` ve `PollRetryDelay(attempt, rand)`; başarıda `attempt = 0`. `ctx` bitince iki döngü de döner; `Run` dönmeden önce döngülerin bitmesini bekler.
  - **Sahne:** yeni gelen çerçeve `{"t":"sync"}` (başka alan yok) → `parseInbound` `{ t: 'sync' }`; `StageWindow` buna `outFrame(engine.snapshot())` ile cevap verir.

- **Yöntem (sırayla):**
  1. Testleri yaz (aşağıdaki adlar) → kırmızı.
  2. **`link.go`:** küçük iki iç arayüz tanımla — `carrier` (`Receive`, `Send`, `DecidePairing`; `*LongPoll` sağlar) ve `shell` (`ForwardIntent`, `Send`; `*IPCServer` sağlar) — testler sahtelerini kullanır. `link` yapısı: `shell`, `log`, test için değiştirilebilir `sleep func(ctx, d) bool`, `mu` altında `carrier` (kayıttan önce `nil`), sıra, `wake chan struct{}` (kapasite 1). Yöntemler: `OnShellFrame` (ShellHandler), `push`, `deliver`, `receive`, `send`, `decide`, ve `start(ctx, c)` (carrier'ı bağlar, `send`'i goroutine'de, `receive`'i yerinde çalıştırır).
  3. **Sıra kayıtları sıra numaralıdır** (aşağıdaki örnek): taşma sırasında atılan kayıtlar yüzünden gönderim yanlış kayıtları silmez. Parti seçimi ayrı saf bir fonksiyondur (örnek).
  4. **`daemon.go`:** `link`'i IPC'den **önce** oluştur, `IPCServer.Handler`'a ver, `shell` alanını `Serve` başlamadan ata. `enrollUntilReady` kayıt yanıtını (`protocol.EnrollmentResponse`) da döndürsün. Kayıttan sonra `LongPoll`'u kur: kimlik `identity.Load(<StateDir>/identity.json)`, `BoardID` kayıt yanıtından, `ServerKey` `config.ParseServerPublicKey(Cfg.ServerPublicKey)`, `StateDir`, `Log`. Kurulamazsa `Run` hatayla döner. `link.start` goroutine'de; `Run` dönerken `cancel()` + döngünün bitmesini bekle. Mevcut `TODO(faz-1)` yorumu `// TODO(faz-1, 1.9): lease check before forwarding controller intents.` olur.
  5. **Mevcut daemon testleri (kasıtlı):** `daemon_enroll_test.go` ve `daemon_retry_test.go`'daki sahte sunucular her yolu kayıt sanıyor; daemon artık poll ettiği için her `enrollmentPayload(t, r, cfg)` çağrısının hemen önüne: `if r.URL.Path != "/v1/board/enroll" { http.NotFound(w, r); return }` (yorum: `// Only enrollment is served; the daemon's long-poll (Adım 1.9b) gets 404.`). Başka satır değişmez.
  6. **Sahne:** `ipcLink.ts` `Inbound` birleşimine `{ t: 'sync' }`; `parseInbound`'da `intent`'ten önce `sync` (yalnız `t` anahtarı). `StageWindow` gelen çerçeve işleyicisinde `welcome`'dan önce `sync` dalı.
  7. **Belge:** PROTOCOL §8 tablosuna `sync` | hizmet → kabuk | `{}` (izleyici `rev` boşluğu gördü; kabuk tam `state` gönderir) satırı ve kaynak kuralı cümlesi.

- **Örnek kod:**
  ```go
  // Sıra numaralı kayıt: taşmada atılanlar gönderimden sonra yanlış silinmez.
  type pendingOut struct {
      seq uint64
      env protocol.Envelope
      raw int // json.Marshal(env) uzunluğu, push'ta bir kez hesaplanır
  }
  // send, başarıdan sonra:
  for len(l.out) > 0 && l.out[0].seq <= last { l.out = l.out[1:] }
  ```
  ```go
  // Parti: 32 büyük state zarfı 64 KiB'ye sığmaz; boyutla sınırla.
  func nextBatch(out []pendingOut) ([]protocol.Envelope, uint64) {
      size := len(`{"envelopes":[]}`)
      var batch []protocol.Envelope
      var last uint64
      for _, p := range out {
          if len(batch) == protocol.MaxEventEnvelopes || size+p.raw+1 > protocol.MaxEventsBody {
              break
          }
          size += p.raw + 1
          batch = append(batch, p.env)
          last = p.seq
      }
      return batch, last
  }
  ```
  ```go
  // originFor: kaynağı tür önekinden, yalnız sunucu kuyruğu için.
  if strings.HasPrefix(env.Type, "system.") { return "system" }
  return "controller"
  ```

- **Yapma:** lease denetimi (1.9); `ForwardIntent` dışında kabuğa niyet yazmak; başarısız partiyi atmak; sırayı sınırsız büyütmek; kararı ana okuma döngüsünde (bloklayarak) göndermek; `LongPoll`'a yeni dışa açık yöntem; davet/QR (1.7b); yeni bağımlılık; zarf içeriği veya `pairingId` loglamak.

- **Kabul (testleri ajan yazar; adlar birebir):**
  - `internal/board/link_test.go` (sahte `carrier`/`shell`, `sleep` anında döner):
    - `TestLinkOriginAndShellOffline`: `system.approval` → `system`, `timer.start` → `controller`; kabuk yokken niyet → sırada tek `ack`, aynı `id`, `ok:false`, `code:"shell_offline"`.
    - `TestLinkSendBatchesInOrderAndRetries`: 40 küçük `ack`, ilk `Send` hata → sonra tam iki parti 32 + 8, son zarfın `rev`'i 39 (sıra korunur).
    - `TestLinkBatchFitsEventsBody`: ~7 KiB'lik 20 `state` → `nextBatch` 0'dan fazla, 20'den az zarf; gövde ≤ `MaxEventsBody`; `last` = parti uzunluğu.
    - `TestLinkOverflowDropsOldest`: 266 kayıt → 256 kalır, ilkinin `seq`'i 11.
    - `TestLinkDecisionRetries`: kayıttan önce karar → düşer, panik yok; başarı → 1 çağrı; `ErrPairingClosed` → 1; üç geçici hata → 3; `out` çerçevesinde `intent` → sıraya girmez.
  - `internal/e2e/daemon_link_test.go` → `TestDaemonForwardsServerIntentsToShell`: gerçek `server.New` + gerçek `board.Daemon` (`Dev: true`, kısa soket yolu) + sokete bağlanan sahte kabuk (`hello`); kayıttan sonra sunucuya `Enqueue` ile `timer.start` ve `system.approval` → kabuk ikisini `intent` çerçevesi olarak sırasıyla `controller` ve `system` kaynağıyla alır, `out` ile `ack` yollar; `ctx` iptalinde `Run` hatasız döner.
  - `ipcLink.test.ts`: `{"t":"sync"}` → `{ t: 'sync' }`; `{"t":"sync","x":1}` → `null`.
  - Mevcut tüm daemon testleri yukarıdaki kasıtlı değişiklikle geçer. `go test -race -count=3 ./internal/board/ ./internal/e2e/` temiz (zamanlama kırılganlığı yok); Linux `go vet` (CGO_ENABLED=0) temiz; tam kapı **Hepsi geçti.**
  - Claude bu yöntemi kopya depoda denedi: beş link testi, uçtan uca test, `-race -count=3`, Linux vet ve tam kapı geçti. (Denemede bulunan iki tuzak örnek koddadır: taşmada yanlış silme ve 64 KiB'yi aşan parti.)

- **Kayıt (ayrı küçük yamalar):** STATUS: `- [x] **1.9b** — Daemon taşıyıcı döngüsü eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.` · Günlük: `### <tarih> — 1.9b tamamlandı (ChatGPT/Talvora)` + kısa kanıt + `Doldurulan boşluklar: …` · Başlığa ` [x]` ve `- **Kanıt:** …`. Kayıt yaması reddedilirse kod geri alınmaz.
- **Kanıt:** Beş link kabul testi, gerçek sunucu–daemon–kabuk uçtan uca testi ve `sync` sahne testleri geçti; yarış testi iki pakette üçer kez, Linux vet ve tam kalite kapısı `Hepsi geçti.` ile tamamlandı.

### Denetim 2026-10-29-07 — D9: tek büyük çıktı kuyruğu tıkamasın [x]
- **Bulgu (1.9b):** `link.push`, tek başına bir olay gövdesine (`MaxEventsBody`, 64 KiB) sığmayan bir `out` zarfını kuyruğa alıyordu. `nextBatch` böyle bir kuyruk başı için boş parti döndürür, `send` uyanma bekler; sonraki her çıktı onun arkasında kalır ve tahta→telefon durumu, 256 kayıt taşıp baş atılana kadar durur.
- **Düzeltme (DONE by Claude):** `push`, tek başına gövdeye sığmayan zarfı Warn `"shell output too large; dropped"` ile kuyruğa almadan atar. Test: `TestLinkDropsOutputLargerThanEventsBody`. Ayrıca `daemon.go`'daki eski `TODO(faz-1, 1.9)` yorumu gerçeğe çevrildi (lease denetimi sunucuda, 1.10a).

### Denetim 2026-10-29-11 — D13: kayıt testlerinin sahte sunucusu daemon'un long-poll'unu hata saymasın [x]
- **Neden:** GitHub Actions'taki ilk Linux kapısı kırmızı: `TestDaemonEnrollmentOnFirstBootOnly` → `enroll_test.go:43: unexpected enrollment route`. 1.9b'den beri daemon kayıttan hemen sonra `GET /v1/board/poll` gönderir. Ortak `enrollmentServer` yardımcısı POST olmayan her isteği, kartın test gövdesindeki 404 korumasına ulaşmadan `t.Error` ile düşürür. Windows'ta test poll'dan önce bittiği için görünmedi; Linux'ta görünür. Hata 1.9b kartındadır (Claude).
- **Oku:** `internal/board/enroll_test.go` (`enrollmentServer`), `internal/board/daemon_enroll_test.go` (satır 28–37, 96–103), `internal/board/transport.go` (`/v1/board/poll`, `/v1/board/events`).
- **Dosyalar (yalnız bunlar):** `internal/board/enroll_test.go`.
- **Teknik — birebir uygula:** `enrollmentServer` içinde `/healthz` dalından **sonra**, `if r.Method != "POST" || r.URL.Path != "/v1/board/enroll" {` satırından **önce** şu bloğu ekle:
  ```go
		// Adım 1.9b: after enrollment the daemon long-polls and sends events.
		// These tests cover enrollment only, so those calls get a quiet 404.
		if (r.Method == "GET" && r.URL.Path == "/v1/board/poll") || (r.Method == "POST" && r.URL.Path == "/v1/board/events") {
			http.NotFound(w, r)
			return
		}
  ```
  Başka satır değişmez; `daemon_enroll_test.go`'daki mevcut 404 korumaları kalır.
- **Yapma:** `t.Error` satırını silmek ya da gevşetmek (poll/events dışındaki beklenmeyen istekler hata olmaya devam eder); testi `t.Skip` ile atlamak; `time.Sleep` eklemek; daemon kodunu değiştirmek.
- **Kabul:** Windows'ta `go test -count=1 ./internal/board/` ve CGO'suz Linux `go vet ./...`; tam kapı `Hepsi geçti.` Push'tan sonra GitHub Actions `ci` çalışması yeşil olur. Linux kanıtı CI'dır: Günlük'e çalışma bağlantısını (`gh run list` çıktısındaki numara) yaz. CI kırmızı kalırsa kartı `[?]` yap ve log satırını öneriye koy.
- **Kanıt:** Önce `TestDaemonEnrollmentOnFirstBootOnly` 40 koşuda 4 kez kırmızı; ardından 40/40 yeşil. Windows `go test -count=1 ./internal/board/`, CGO'suz Linux `go vet ./...` ve tam kapı (`Hepsi geçti.`) başarılı; düzeltme öncesi [CI #40936707810](https://github.com/bingoweb/TahtaPilot/actions/runs/40936707810). Yeni CI sonucu push sonrası kontrol edilecek.

### Audit 2026-10-29-12 — D17: the context script finds English "Step" cards [x]
- **Why:** Cards are now written in English with headings `### Step <id> — …`. `scripts/Get-CodexContext.ps1` (used by `talvora_agent_brief`) only matches `### Adım <id> ` or `— <id>:`, so it would print no card text for 1.10a and later steps.
- **Read:** `scripts/Get-CodexContext.ps1` (line 48).
- **Files (only these):** `scripts/Get-CodexContext.ps1`.
- **Technique — apply literally:** line 48 becomes
  ```powershell
      $cardText = Get-Block $roadmap "^### (Adım $escaped |Step $escaped |.*— $escaped[: ])" '^(### |## |---)'
  ```
  Nothing else changes (section names such as `## Açık`, `## Bekleyen`, `Günlük` stay).
- **Don't:** rename ROADMAP/STATUS sections; change any other line.
- **Acceptance:** `pwsh -NoProfile -File scripts/Get-CodexContext.ps1 -Card 1.10a` prints the `### Step 1.10a — Server: …` block; `-Card D15` prints the D15 block; `-Card 1.9` still prints the Turkish `### Adım 1.9` block. Quote the three first lines of each output in the Log. Full gate `Hepsi geçti.`
- **Kanıt:** Red-before: English `-Card 1.10a` was missing. Green: `-Card 1.10a`, `-Card D15`, and legacy `-Card 1.9` all return their expected sections (first three section lines recorded in STATUS); full gate ended `Hepsi geçti.`.

### Audit 2026-10-29-12 — D14: Turkish grammar fixes in field-app strings [x]
- **Why:** The deep audit found three field-app strings with grammar errors (UI text must be correct Turkish).
- **Read:** `packages/theme/src/strings.ts` (`fieldTests`).
- **Files (only these):** `packages/theme/src/strings.ts`.
- **Technique — apply literally:** replace exactly these three values (keys unchanged):
  - `fieldTests.wrongProduct`: `'Canlı adres başka bir uygulamaya ait. TahtaPilot sunucusu geliştirici tarafından hazırlanmalı; tahtada ayar gerekmez.'`
  - `fieldTests.observe`: `'Arka planı, Cinnamon panelini, ETAP araç çubuğunu ve ekran klavyesini kontrol et.'`
  - `fieldTests.diagnosis.origin_unreachable`: `'Cloudflare’e ulaşılıyor ama sunucuya ulaşılamıyor'`
- **Don't:** change any other string, key or file.
- **Acceptance:** full gate `Hepsi geçti.`; `git diff` shows only these three lines changed.
- **Kanıt:** Red-first exact-value check failed for all three old strings; after the literal changes, all three checks passed. Source diff shows only those three values changed; full project gate ended `Hepsi geçti.`. Visual verification pending Claude.

### Audit 2026-10-29-12 — D15: boards enroll without a secret activation code [x]
- **Why:** A freshly installed board cannot enroll: the server requires `TP_ACTIVATION_CODE`, but the package must not carry a secret (releases are public, ADR 0009) and no card delivers the code. Pairing already needs physical presence at the board (QR + approval card), so a secret code adds friction without protecting a teacher. Enrollment becomes open but bounded (ADR 0011).
- **Read:** ADR 0011, `internal/server/enrollment.go`, `internal/server/enrollment_test.go`, `internal/config/config.go`, `internal/board/enroll.go` (lines 40–80), `packaging/debian/board.env.example`, `docs/SECURITY.md` §3 (enrollment paragraph).
- **Files (only these):** `internal/config/config.go`, `internal/config/config_test.go`, `internal/server/enrollment.go`, `internal/server/enrollment_test.go`, `packaging/debian/board.env.example`, `infra/vps/server.env.example`, `docs/SECURITY.md`, `docs/PROTOCOL.md` (enrollment paragraph).
- **Decisions (literal):**
  1. Server config: `EnrollmentMode string` from `TP_ENROLLMENT_MODE`, values `code` (default, current behaviour) or `open`; any other value is a config error. `MaxBoards int` from `TP_MAX_BOARDS`, default `200`, valid range 1…100000.
  2. In `open` mode the activation code in the request is **not compared** (it must still pass the existing schema: non-empty, ≤ 256 characters). A request whose public key is already enrolled behaves exactly as today. A new board is accepted only while `SELECT COUNT(*) FROM boards` < `MaxBoards`; otherwise 503 `{"error":"enrollment_full"}`. The per-IP limit (5/min) and every other check stay.
  3. In `code` mode nothing changes (empty `TP_ACTIVATION_CODE` → 503 `enrollment_disabled`).
  4. Board side: `TP_ACTIVATION_CODE` default becomes `open` (non-secret placeholder sent in `open` mode). `packaging/debian/board.env.example`: `TP_ACTIVATION_CODE=open` with the comment line `# Sunucu TP_ENROLLMENT_MODE=open iken gizli değildir (ADR 0011).` directly above it.
  5. `infra/vps/server.env.example`: add `TP_ENROLLMENT_MODE=open` and `TP_MAX_BOARDS=200` with one comment line `# ADR 0011: kayıt açık, tahta sayısı sınırlı.`
- **Don't:** remove `code` mode; log the activation code; change the request schema; raise the per-IP limit.
- **Acceptance:** `enrollment_test.go`: `TestEnrollmentOpenModeIgnoresCode`, `TestEnrollmentOpenModeCap` (cap 2 → third new board 503 `enrollment_full`, re-enrolling an existing key still 200), `TestEnrollmentCodeModeUnchanged`; `config_test.go`: `TestEnrollmentModeAndMaxBoards` (default `code`/200, invalid mode and out-of-range cap rejected). `go test -race ./internal/server/ ./internal/config/`, Linux vet, full gate. The production server switch is a User queue line (`TP_ENROLLMENT_MODE=open` in `/etc/tahtapilot/server.env`).
- **Kanıt:** Four required acceptance tests went red before implementation and green after; server/config package tests, Go `-race`, Linux `go vet ./...` and the full gate (`Hepsi geçti.`) passed. Configuration and enrollment docs updated. Real server activation is reserved for the User queue; no infrastructure changed.

### Audit 2026-10-29-12 — D16: write `boards.last_seen_at` at most every 30 s [x]
- **Why:** Every signed board request (each long-poll and each events batch) writes `last_seen_at` with `synchronous=FULL` through the single SQLite connection. During a lesson that is one disk sync per state change per board. Commercially this caps how many boards one small server carries. Presence only needs 30-second precision (1.10a: online = seen in the last 60 s).
- **Read:** `internal/server/boardauth.go` (the `UPDATE boards SET last_seen_at` line), `internal/server/boardauth_test.go`.
- **Files (only these):** `internal/server/boardauth.go`, `internal/server/boardauth_test.go`.
- **Technique — apply literally:** replace the update statement and its arguments with
  ```go
  "UPDATE boards SET last_seen_at = ? WHERE id = ? AND (last_seen_at IS NULL OR last_seen_at <= ?)", now.Unix(), board, now.Unix()-30
  ```
  Error handling stays as it is.
- **Don't:** move the write to a goroutine; cache presence in memory; change the 60 s online rule.
- **Acceptance:** `TestLastSeenThrottled` in `boardauth_test.go`: two signed requests 10 s apart (fake clock) leave `last_seen_at` at the first time; a third request 31 s after the first updates it. `go test -race ./internal/server/`, full gate.
- **Kanıt:** `TestLastSeenThrottled` failed red at 10 s before the exact SQL replacement, passed green at 0/10/31 s after; full server `-race` and complete gate (`Hepsi geçti.`) passed. Only the approved two Go files changed.

### Step 1.10a — Server: phone WebSocket, challenge, lease and routing [x]
- **Why:** The phone reaches the cloud over mobile data (D9). It proves its identity with its device key, takes the lease, writes intents into the board queue and receives the board's `ack`/`state` output (PROTOCOL §7, SECURITY §2 "Her gün").
- **Read:** `docs/PROTOCOL.md` §2, §6, §7, `docs/SECURITY.md` §2, §4, `internal/server/queue.go` (`eventSink`), `internal/server/lease.go` (1.9), `internal/server/pair.go`, `internal/server/probe.go`.
- **Files:** `go.mod`, `go.sum` (`github.com/coder/websocket v1.8.15` — allowed by §3), `internal/server/controller.go` (new), `internal/server/controller_test.go` (new), `internal/server/hub.go` (new), `internal/server/server.go`, `internal/server/server_test.go` (intentional: the 501 probe is removed, see below), `docs/PROTOCOL.md` (new §7.3; §7.2 belongs to 1.16, P-8).
- **Decisions (literal) — `GET /v1/controller/ws`, text-framed JSON, one object per frame, at most 16 KiB (`conn.SetReadLimit(16 * 1024)`):**
  1. Accept: `websocket.Accept(w, r, &websocket.AcceptOptions{})` (the library's default origin check; **no** `InsecureSkipVerify`). After accept the server sends `{"t":"challenge","nonce":"<32 random bytes base64url>","serverTime":<Unix ms>}`.
  2. Within 10 s the phone sends `{"t":"auth","devicePublicKey":"<65-byte P-256 base64url>","signature":"<64-byte r‖s base64url>"}`. Signed text: `"tahtapilot-controller-v1\n" + nonce`, ECDSA P-256 + SHA-256 (WebCrypto format r‖s, not DER). Verify with `ecdsa.Verify(pub, sha256(msg), r, s)`; the public key is validated with `ecdh.P256().NewPublicKey`, then converted to `ecdsa.PublicKey`.
  3. Device lookup: `devices` where `public_key = ? AND revoked_at IS NULL`; if several, the newest `approved_at`. None or bad signature → close code **4401** reason `"unauthorized"`. Found → `AcquireLease(board, deviceID)` → `{"t":"ready","boardName":"<boards.name>","deviceName":"<devices.name>"}`, then `{"v":1,"kind":"sync"}` into the board queue (the board sends its full state).
  4. Phone → `{"t":"intent","env":<envelope>}`: must pass `protocol.Decode` with `kind == intent`. If `type` **starts with `system.` or equals `approval.decide`** → reply `{"t":"out","env":<ack ok:false code:"forbidden">}` and do not queue it (backs the 1.9b origin rule). If the lease is no longer open → `code:"lease_invalid"`. Otherwise set `env.Lease = leaseID` and `Enqueue`; `ErrQueueFull` → `code:"shell_offline"`. For `type == "lease.end"` call `EndLease(…, "phone")` first, then still queue it. The intent id is bound to this connection for 2 min (ack routing).
  5. Phone → `{"t":"sync"}` → queue `{"v":1,"kind":"sync"}`. Phone → `{"t":"ping"}` → `Heartbeat`; if it returns `false` close with 4409 `"replaced"`, else reply `{"t":"pong"}`. Read timeout 70 s (a silent connection is closed). Unknown `t` → ignored.
  6. Board presence: while connected, check `boards.last_seen_at` every 10 s; `now − last_seen_at ≤ 60` → online. On change and right after `ready` send `{"t":"board","online":true|false}`.
  7. Routing (`hub.go` implements `eventSink`; `New` sets `events: hub`): a board `ack` goes to the connection that sent that intent; a `state` goes to the connection of the board's **open lease holder**; both as `{"t":"out","env":<envelope>}`. No connection → dropped.
  8. Takeover: when a new connection takes the lease on the same board, the old one gets `{"t":"replaced"}` and is closed with 4409. Closing a connection does **not** end the lease (the phone takes it again when it returns; the 2-minute sweep ends it).
  9. The server also serves the phone app (the `server.go` TODO): when `cfg.WebDir` is not empty, `GET /` and unknown `GET` paths serve `WebDir/index.html` (an existing file is served directly, `http.FileServer` with path cleaning), except `/v1/` and `/healthz`. An empty `WebDir` changes nothing.
- **Do (order):** tests → dependency (`go get github.com/coder/websocket@v1.8.15`, `go mod tidy`) → `hub.go` → `controller.go` → route and SPA → `server_test.go`: `TestPhaseOneEndpointsAreExplicitlyUnimplemented` is renamed **`TestControllerRequiresUpgrade`** because no endpoint returns 501 any more, and expects a plain `GET /v1/controller/ws` → 426 `{"error":"websocket upgrade required"}` (the handler writes this before `websocket.Accept` when the `Upgrade` header is not `websocket`, as in `probe.go`) → PROTOCOL §7.3 (items 1–9 of this card, written in Turkish like the rest of PROTOCOL until it is translated).
- **Example code (signature check, literal logic):**
  ```go
  sum := sha256.Sum256([]byte("tahtapilot-controller-v1\n" + nonce))
  if len(sig) != 64 { return errUnauthorized }
  r, s := new(big.Int).SetBytes(sig[:32]), new(big.Int).SetBytes(sig[32:])
  if !ecdsa.Verify(pub, sum[:], r, s) { return errUnauthorized }
  ```
- **Don't:** keep a reducer or state for the phone; queue `system.*`/`approval.decide`; reuse a nonce; `InsecureSkipVerify`; log envelope contents on the server; remove rate limits (enrollment/pairing limits stay).
- **Acceptance (`controller_test.go`, `httptest.NewServer` + `websocket.Dial`):** `TestControllerAuthAndLease` (valid signature → `ready`, open lease, `system.controller` and `sync` queued), `TestControllerRejectsBadAuth` (wrong signature, unknown device, revoked device, no auth within 10 s → 4401), `TestControllerIntentRouting` (intent queued with `lease`; the board `ack` only to the sender, `state` only to the lease holder), `TestControllerForbidsSystemIntents` (`system.controller`, `system.approval`, `approval.decide` → `forbidden`, queue empty), `TestControllerReplacedAndPing` (second device → first gets `replaced` + 4409; `ping` → `pong` and `last_heartbeat_at` advances), `TestControllerBoardOnline` (`last_seen_at` 30 s ago → `online:true`, 90 s ago → `false`), `TestSPAFallback` (temporary `WebDir`: `/` and `/e/abc` → `index.html`; `/v1/nope` → 404). `go test -race` server clean.
- **Kanıt:** Red-first module resolution, then coder/websocket v1.8.15; required controller and SPA tests green, server Go test and `-race` green, Linux `go vet ./...` green, full gate ended `Hepsi geçti.`. PROTOCOL §7.3 added; D17/D14/D15/D16 arrived while 1.10a was already in progress; visual verification pending Claude.

### Audit 2026-10-29-13 — D19: close the Dependabot alerts in development tools
- **Why:** GitHub reports 10 open alerts: `undici` 7.29.1 (high/medium, fixed in 7.30.1) and `fast-uri` 3.1.8 (medium/low, fixed in 3.1.9). Both are development-only: `undici` comes through `wrangler` → `miniflare` (`infra/edge-forwarder` devDependency), `fast-uri` through `ajv` (root devDependency for contract validation). Nothing reaches the board or the phone, but the alerts must be closed, not hidden.
- **Read:** `pnpm-workspace.yaml`, `pnpm why undici -r`, `pnpm why fast-uri -r`. pnpm 12 no longer reads the `pnpm` field of `package.json`; overrides live in `pnpm-workspace.yaml` (P-10, https://pnpm.io/settings).
- **Files (only these):** `pnpm-workspace.yaml`, `pnpm-lock.yaml` (regenerated by pnpm).
- **Technique — apply literally:** append to the end of `pnpm-workspace.yaml`
  ```yaml

  # Dependabot alerts in development tools (D19): patched versions only.
  overrides:
    "fast-uri@<3.1.9": "^3.1.9"
    "undici@<7.30.1": "^7.30.1"
  ```
  then run `pnpm install` once to update the lockfile (the only permitted non-frozen install, for this card). Claude verified this exact block with pnpm 12.10.1 in a scratch project (the lockfile gains an `overrides:` section and `fast-uri` resolves to 3.1.9).
- **Don't:** touch `package.json`; upgrade `wrangler`, `ajv` or anything else; dismiss alerts on GitHub; touch other dependencies.
- **Acceptance:** `pnpm why undici -r` shows only versions ≥ 7.30.1 and `pnpm why fast-uri -r` only ≥ 3.1.9 (quote both in the Log); `pnpm install --frozen-lockfile` clean; `node scripts/validate-contracts.mjs` passes; full gate `Hepsi geçti.` After the push, the open Dependabot alerts for these two packages close by themselves (Claude checks).

### Audit 2026-10-29-14 — D21 (critical): the stage engine drops every change to `approval` [x]
- **Why:** `diffState` (`packages/core/src/patch.ts`) only compares `TRACKED = ['/scene', '/overlays/timer', '/controller']`. `/approval` (added in 1.8a) is missing, and `SceneEngine.commit` keeps the old state when the patch is empty. Claude reproduced it: `system.approval` through `SceneEngine.handle` returns `ack ok:true`, `state:null`, and `engine.state.approval` stays `null`. On a real board the approval card would never appear and `approval.decide` would always fail with `invalid_state` — first pairing could never finish. The `incoming` field of 2.1 would be lost the same way. The 1.8a tests only called `reduce`, never the engine.
- **Read:** `packages/core/src/patch.ts`, `packages/core/src/engine.ts`, `packages/core/src/engine.test.ts`, `packages/core/src/approval.test.ts`.
- **Files (only these):** `packages/core/src/patch.ts`, `packages/core/src/engine.test.ts`.
- **Technique — apply literally:** replace the fixed `TRACKED` list with paths derived from the states themselves, so a new top-level field can never be forgotten again:
  ```ts
  // Every top-level field except `rev` is a patch unit; `overlays` is split per overlay.
  function trackedPaths(prev: BoardState, next: BoardState): string[] {
    const keys = new Set([...Object.keys(prev), ...Object.keys(next)])
    keys.delete('rev')
    const paths: string[] = []
    for (const key of [...keys].sort()) {
      if (key === 'overlays') {
        const a = (prev as Record<string, unknown>).overlays as Record<string, unknown> | undefined
        const b = (next as Record<string, unknown>).overlays as Record<string, unknown> | undefined
        for (const k of [...new Set([...Object.keys(a ?? {}), ...Object.keys(b ?? {})])].sort()) paths.push(`/overlays/${k}`)
      } else paths.push(`/${key}`)
    }
    return paths
  }
  ```
  `diffState` iterates `trackedPaths(prev, next)` instead of `TRACKED`; everything else in `diffState` and `applyPatch` stays. Remove the `TRACKED` constant and its comment.
- **Don't:** change `applyPatch`, the engine, the reducer or the protocol; emit `remove` ops (`BoardState` fields are never removed).
- **Acceptance:** `engine.test.ts`: `system.approval reaches engine state and emits a patch` (engine.handle with origin `system` → `state` not null, patch contains `/approval`, `engine.state.approval` set, ack `rev` incremented), `approval.decide clears the card through the engine` (after the previous step, origin `board` → ok, `/approval` replaced with `null`), `every top-level field change produces a patch` (for a state that differs only in `approval`, only in `controller`, only in `scene`, only in `overlays.timer` → exactly one op with that path). Full gate `Hepsi geçti.`
- **Kanıt:** Red-first all three D21 tests failed as expected; dynamic `trackedPaths` fixed the approval updates and all 9 targeted engine tests passed. Full gate ended `Hepsi geçti.`. Visual verification remains with Claude; no engine, reducer, protocol or `applyPatch` changes.

### Audit 2026-10-29-14 — D22: stale phone commands must never run later
- **Why:** When the board is off, phone intents still go into the board queue, which has no age limit. The next morning the board would run them all, e.g. an "attention" screen appears in the middle of a lesson. The phone already gave up on them (no ack after 10 s).
- **Read:** `internal/server/controller.go` (`controllerIntent`, `controllerBoardOnline`), `internal/server/poll.go` (`readQueue`), `internal/server/queue.go`, `internal/server/controller_test.go`, `internal/server/poll_test.go`.
- **Files (only these):** `internal/server/controller.go`, `internal/server/poll.go`, `internal/server/controller_test.go`, `internal/server/poll_test.go`, `docs/PROTOCOL.md` (§7.3 and the queue paragraph).
- **Decisions (literal):**
  1. `controllerIntent`: after the forbidden and lease checks, if `controllerBoardOnline` is `false` (or errors) answer `ack` with `shell_offline` and **do not** enqueue. `lease.end` is the only exception: `EndLease(…, "phone")` still runs, the envelope is still not enqueued when the board is offline.
  2. `readQueue`: also select `created_at`. An envelope whose `kind` is `intent` with a `type` not starting with `system.`, or whose `kind` is `sync`, and whose `created_at` is older than **60 s**, is skipped: it is not returned, but the response cursor still advances past it (so it is deleted on the next poll). `system.*` intents are never skipped by age.
  3. New constant in `poll.go`: `const StaleIntentAge = 60 * time.Second`.
- **Don't:** delete rows inside `readQueue`; change the queue table; drop `system.*` intents.
- **Acceptance:** `TestControllerIntentWhileBoardOffline` (last_seen 90 s ago → `shell_offline`, queue empty), `TestPollSkipsStaleControllerIntents` (fake clock: a `timer.start` queued 61 s ago is skipped and the cursor passes it; a 59 s old one is delivered; a 2 h old `system.approval` is delivered; a 61 s old `sync` is skipped). `go test -race ./internal/server/`, Linux vet, full gate.

### Audit 2026-10-29-14 — D23: a sleeping phone gets control back by itself
- **Why:** Phones throttle background tabs; with the screen off, pings stop and the 2-minute sweep ends the lease with `timeout`. If the socket survives, the next `ping` hits `Heartbeat == false` and the server closes with 4409 `replaced`, which the phone treats as "another device took over" and never reconnects: the teacher must reload the page. When the board itself ends the lease, the phone is told the same wrong thing.
- **Read:** `internal/server/controller.go` (`controllerRead` `ping`, `controllerIntent`), `internal/server/lease.go` (`AcquireLease`, `EndLease`), `internal/server/hub.go`.
- **Files (only these):** `internal/server/controller.go`, `internal/server/lease.go`, `internal/server/controller_test.go`, `docs/PROTOCOL.md` (§7.3 close codes).
- **Decisions (literal):**
  1. New helper `func (s *Server) leaseEndReason(ctx context.Context, lease string) (reason string, open bool)` — reads `ended_at`, `end_reason` of that lease.
  2. When `Heartbeat` returns `false` (ping) or the lease is no longer open (intent), decide by the reason:
     - `timeout` and **no other open lease** on the board → `AcquireLease(board, deviceID)` again; the connection keeps going with the new lease id (`c.lease` updated, `hub.attach` again); the ping is answered with `pong`, the intent is processed normally.
     - `replaced` (or `timeout` while another lease is open) → `{"t":"replaced"}` + close **4409** `"replaced"` (as today).
     - `board` → `{"t":"ended"}` + close **4410** `"ended by board"`.
     - `phone` → close 1000.
  3. `controllerConn` keeps `deviceID` for the re-acquire.
- **Don't:** extend `LeaseTimeout`; re-acquire when another device holds the lease; change `EndLease`.
- **Acceptance:** `TestControllerReacquiresAfterTimeout` (fake clock past 2 min + sweep, then `ping` → `pong`, a new open lease for the same device, `system.controller` queued), `TestControllerEndedByBoardCloses4410`, `TestControllerTimeoutButReplacedCloses4409`. `go test -race ./internal/server/`, full gate.

### Audit 2026-10-29-14 — D20: the audit script checks the new Turkish commit style
- **Why:** AGENTS.md §8 now requires Turkish commit messages in the developer's own voice. `scripts/audit.mjs` still flags every commit that is not `feat(...)`/`fix(...)` style, so every correct commit would now be reported.
- **Read:** `scripts/audit.mjs` (the `// ---- commits` block, line ~121), AGENTS.md §8.
- **Files (only these):** `scripts/audit.mjs`.
- **Technique — apply literally:** replace the `CC` constant and its `if` line with
  ```js
  const AI_WORDS = /\b(co-authored-by|generated with|claude|chatgpt|codex|talvora|openai|anthropic|yapay zek[aâ])\b/i
  const EMOJI = /\p{Extended_Pictographic}/u
  for (const c of commits) {
    if (c.s.length > 72) F('ORTA', '§8 commit biçimi', `${c.h} konu satırı 72 karakteri aşıyor`)
    if (/^[a-z]+(\([a-z-]+\))?: /.test(c.s)) F('ORTA', '§8 commit biçimi', `${c.h} İngilizce önek kullanılmış: "${c.s}"`)
    if (AI_WORDS.test(c.b) || AI_WORDS.test(c.s)) F('YÜKSEK', '§8 commit biçimi', `${c.h} mesajda araç/yapay zekâ adı geçiyor`)
    if (EMOJI.test(c.s) || EMOJI.test(c.b)) F('ORTA', '§8 commit biçimi', `${c.h} mesajda emoji var`)
  ```
  keeping the existing e-mail check inside the same loop. If the commit list does not yet read the body, extend the existing `git log` format with the body (`%b`) as field `b`, without changing the other fields. The `Card: <ID>` line is not an AI word and is never flagged.
- **Don't:** check old commits before `audit/2026-10-29-14` differently (the script already works on a range); change other checks.
- **Acceptance:** run `node scripts/audit.mjs` on a temporary range with three fixture commits made in a throwaway clone (one `feat(x): y`, one with `Co-Authored-By`, one correct Turkish) — exactly the first two are reported; quote the output in the Log. Full gate `Hepsi geçti.`

### Audit 2026-10-31-13 — D46: a board clock that is a few minutes off locks the board out and splits the timer [x]
- **Why:** Every board request is signed with the board's own clock (`reqsign.Sign(..., l.now(), ...)`) and the server accepts at most ±180 s (`reqsign.MaxSkew`). Nothing on the board ever learns the server's time. School boards often run with a drifting clock (no reachable time server behind the filtered network), so: (1) more than 180 s off → every poll, event, invite and download gets 401 forever; after three failures the endpoint selector even switches endpoints, although the endpoint is fine. (2) A board clock that lags the server is also refused after every server restart (`rememberRequest` rejects timestamps before the server's start) until the board clock passes that moment. (3) Within 180 s the board still works, but the timer splits: the stage computes `endsAt` and the countdown with the board clock, the phone counts with the server clock (`CloudLink.clockOffset`), so board and phone show different remaining times.
- **Decision (Claude):** the board corrects its clock from the server, never by changing the system clock. The server reports its time in two signed places: a `clock_skew` 401 for a request whose signature is valid but too old/new, and a `serverTime` field in the poll response when the board asks for it (`clock=1`, so boards from before this card keep decoding responses with `DisallowUnknownFields`). The board keeps an offset in memory, signs with `time.Now() + offset` and tells the stage, which uses the same offset for every scene time. The ±180 s window, the replay cache and the start threshold do not change. Deploy order: server first, then the board release (old boards ignore both additions).
- **Read:** `internal/reqsign/reqsign.go`, `internal/server/boardauth.go`, `internal/server/poll.go`, `internal/protocol/board.go`, `internal/board/transport.go`, `internal/board/ipc.go`, `internal/board/daemon.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/StageWindow.tsx`, `docs/SECURITY.md` §3, `docs/PROTOCOL.md` §8.
- **Files (only these):** `internal/reqsign/reqsign.go`, `internal/reqsign/reqsign_test.go`, `internal/server/boardauth.go`, `internal/server/poll.go`, `internal/server/clock_test.go` (new), `internal/protocol/board.go`, `internal/board/transport.go`, `internal/board/clock_test.go` (new), `internal/board/ipc.go`, `internal/board/ipc_clock_test.go` (new), `internal/board/daemon.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/sahne/src/StageWindow.tsx`.
- **Technique — apply literally:**
  1. `reqsign.Verify` checks the signature **first** and the skew second, so `ErrSkew` is returned only for a correctly signed request. Split the signature part into `func VerifySignature(pub ed25519.PublicKey, method, path, timeHeader, sigHeader string, body []byte) (unix int64, err error)`; `Verify` calls it, then applies the existing skew rule. Error values and the canonical string stay.
  2. `internal/protocol/board.go`: `PollResponse` gains `` ServerTime int64 `json:"serverTime,omitempty"` `` (Unix milliseconds) and a new type `` ClockSkew struct { Error string `json:"error"`; ServerTime int64 `json:"serverTime"` } ``.
  3. `boardauth.go`: when `reqsign.Verify` returns `ErrSkew`, answer `s.writeSigned(w, r, http.StatusUnauthorized, body)` with `body = json.Marshal(protocol.ClockSkew{Error: "clock_skew", ServerTime: s.now().UnixMilli()})`. No replay entry, no `last_seen_at` update. Every other failure keeps today's unsigned 401.
  4. `poll.go`: the query may carry `clock` at most once and only with the value `1`; any other value or a repeated key → 400 `bad_cursor` (same response as a bad cursor). With `clock=1`, set `resp.ServerTime = s.now().UnixMilli()` right before `json.Marshal(resp)` (after the hold). Without it the field stays 0 and is omitted.
  5. `transport.go` (`LongPoll`):
     - new fields (guarded by `mu`): `offset time.Duration`, `clockKnown bool`; new field `OnClock func(offset time.Duration)`.
     - `baseNow()` = the current `now()` body (`l.Now` or `time.Now`); `now()` returns `baseNow().Add(offset)` read under `mu`. Every signing path keeps using `now()` / D42's `signTime`.
     - `func (l *LongPoll) adjustClock(serverMs int64, local time.Time)`: ignore `serverMs <= 0`; `next := time.UnixMilli(serverMs).Sub(local)`; under `mu` store it; call `OnClock(next)` (outside the lock) when the clock was not known yet or `|next - previous| >= time.Second`.
     - `Receive` signs and requests `/v1/board/poll?cursor=<n>&clock=1` (signed path and target URL both). After a verified 200, if `response.ServerTime > 0`, call `adjustClock(response.ServerTime, baseNow())`.
     - `Receive` and `Send`: on HTTP 401, read at most 1024 bytes, verify the server signature exactly like a 200, decode strictly into `protocol.ClockSkew` (`DisallowUnknownFields`, one object, `Error == "clock_skew"`, `ServerTime > 0`). If all of that holds: `adjustClock(...)`, reset `failures` to 0 and return the sentinel `ErrClockAdjusted` **without** calling `l.failed` (no endpoint skip). Any other 401 keeps today's path.
  6. `ipc.go`: `IPCServer` gains `clockOffsetMs int64` and `clockKnown bool` (guarded by `mu`) and `func (s *IPCServer) SetClockOffset(ms int64)`: store it; if a shell is connected and greeted, send `Frame{T: "clock", ClockOffset: &ms}`. `Frame` gains `` ClockOffset *int64 `json:"clockOffsetMs,omitempty"` ``; `welcomeLocked` sets it when `clockKnown`.
  7. `daemon.go`: the `LongPoll` literal gets `OnClock: func(o time.Duration) { ipc.SetClockOffset(o.Milliseconds()) }`.
  8. `ipcLink.ts`: `welcome` gains `clockOffsetMs: number | null` (present → must be a safe integer, else the frame is invalid; absent → `null`). New inbound `{ t: 'clock'; offsetMs: number }` from `{"t":"clock","clockOffsetMs":<safe integer>}` with exactly those two keys.
  9. `StageWindow.tsx`: `const clockOffset = useRef(0)` and `const [offsetMs, setOffsetMs] = useState(0)`; `const boardNow = () => Date.now() + clockOffset.current`. On `welcome` with a number and on `clock`: set both. Replace **every** `Date.now()` in this file with `boardNow()` (engine `handle`/`tick`, QR request time, `manualUntil`) and call `useNow(250, offsetMs)`, so stage, QR labels and timer use one clock.
- **Don't:** set the system clock; persist the offset; widen `MaxSkew`; sign the clock-skew answer for an invalid signature; change the phone (it already uses server time); touch other signed calls (invite, decide, lease, forget, report, download) beyond using `now()`.
- **Acceptance:**
  - `reqsign_test.go`: `skewed request with a valid signature → ErrSkew`, `skewed request with a bad signature → ErrSignature`.
  - `clock_test.go` (server): a correctly signed request 300 s in the past → 401 with body `{"error":"clock_skew","serverTime":<fake now ms>}` and a valid `X-TP-Server-Sig` over `ResponseCanonical`; the same with a bad signature → 401 without that header; `clock=1` → `serverTime` equals the fake now; no `clock` → no `serverTime`; `clock=2` and `clock=1&clock=1` → 400.
  - `clock_test.go` (board): a fake signed server that answers `clock_skew` once → the next request's `X-TP-Time` is the server's second (±1) and three such answers never call `Skip`; a poll with `serverTime` sets the offset; `OnClock` fires for a 2 s change and not for a 400 ms change.
  - `ipc_clock_test.go`: `SetClockOffset` before connect → `welcome.clockOffsetMs`; after hello → a `clock` frame.
  - `ipcLink.test.ts`: `clock` frame parsed; extra key, float or string rejected; `welcome` with and without `clockOffsetMs`.
  - `go test -race ./internal/reqsign/ ./internal/server/ ./internal/board/`, Linux vet, sahne tests, full gate. Field: the field centre's existing clock check shows the real skew on Monday's board.
- **Evidence:** 2026-10-31 D46: new red/green Go and Stage tests; signed 401 and opted-in poll time, in-memory board offset and IPC/Stage clock; Go race in three packages, Linux vet, Stage tests and full gate `Hepsi geçti.` Field clock and visual verification remain [~] for real ETAP 23.

### Audit 2026-10-31-13 — D47: the "Yoklama" card never goes away on its own [x]
- **Why:** The server lets a pairing wait 5 minutes (`PairingTTL`), but nothing ever tells the board that it expired: there is no `system.approval` with `pairingId: null` anywhere, and "forget devices" rejects pending pairings only on the server. The card is drawn before every scene (`StageWindow`: `if (state.approval) return <ApprovalCard …/>`), so a phone that scans and walks away blocks the board — the lesson content, the timer, everything — until someone touches a button. It is also persisted and comes back after a reboot. A late "Onayla" then fails silently on the server (409).
- **Files (only these):** `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/qrModel.ts`, `apps/sahne/src/qrModel.test.ts`.
- **Technique — apply literally:**
  1. `qrModel.ts`: `/** Same as the server's PairingTTL: an unanswered card closes itself. */ export const APPROVAL_TIMEOUT_MS = 300_000`.
  2. `StageWindow.tsx`: one effect keyed on `state.approval?.pairingId ?? null`: when it is a string, `const id = setTimeout(() => dispatch('approval.decide', { pairingId, accept: false }), APPROVAL_TIMEOUT_MS)`; cleanup `clearTimeout(id)`. This also covers a card restored from the saved state. A card replaced by a newer pairing restarts the timer; a stale id is rejected by the reducer and sends nothing.
- **Don't:** add a new intent, frame or string; change the server.
- **Acceptance:** `qrModel.test.ts`: `approval timeout matches the server pairing lifetime` (`APPROVAL_TIMEOUT_MS === 5 * 60 * 1000`). sahne tsc + tests, full gate.
- **Evidence:** 2026-10-31 D47: red/green approval timeout test (300000 ms), Sahne 35 tests, TypeScript and full gate `Hepsi geçti.`; Claude visual and real ETAP 23 timeout validation pending [~].

### Audit 2026-10-31-13 — D48: an intent the phone reported as failed still runs later [x]
- **Why:** `CloudLink.send` rejects after 10 s ("no answer") but keeps the entry in `pending`; `resendPending` sends every entry younger than 30 s again after the next `ready`. So the teacher sees the error, taps again — and after the reconnect both copies arrive: two page turns, a second timer start, an attention screen that the teacher already gave up on.
- **Files (only these):** `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`.
- **Technique — apply literally:** in the 10 s timeout callback of `send`, after `entry.settled = true`, add `this.pending.delete(env.id)`. Nothing else changes; an intent still waiting for its first `ready` inside the 10 s is sent as today.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Bağlantı koptuğunda başarısız sayılan bir komut, bağlantı geri gelince artık kendiliğinden çalışmıyor.`
- **Acceptance:** new test `an intent rejected after 10 s is not sent again after reconnect` (fake timers: send while connecting, advance 10 s → rejected with `noAck`; then `ready` → no `intent` frame is sent). If an existing test expects that resend, change only its expectation to "not sent" and name it in the Log. kumanda tests, full gate.
- **Evidence:** 2026-11-01 D48: red/green new 10 s noAck-before-ready regression and corrected existing reconnect expectation; 14 CloudLink tests, 36 kumanda tests and full gate passed (`Hepsi geçti.`); visual check pending (Claude).

### Audit 2026-10-31-13 — D49: a failed package install leaves the board without rollback [x]
- **Why:** `checkRelease` rolls back only when the health check fails. When `apt-get install <new.deb>` itself fails (a `postinst` error, a broken dependency), the result is just `install-failed`: the package may stay half-configured, the daemon may be stopped, `FailedVersion` is not set, and the same release is tried again every round — while a later `apt-get` can refuse to run at all until `dpkg --configure -a`. An unattended board stays broken.
- **Decision (Claude):** tell a transient failure from a touched package by asking dpkg. Untouched (still `ii` at the old version) → retry next round as today. Touched → finish dpkg's interrupted work, mark the release failed and install the cached previous package.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:**
  1. `ExecRunner.Run` also allows `dpkg`, but only with exactly the two arguments `--configure`, `-a`; any other `dpkg` call returns `unsupported update command`.
  2. Move the rollback lines of the health-check branch (from `previous := …` to the `apt-get … --allow-downgrades install previous` call) into `func (u *Updater) rollback(ctx context.Context, installed string) error` and call it there; that branch behaves exactly as before.
  3. When the install call fails: `status, qerr := u.Runner.Run(ctx, "dpkg-query", "-W", "-f=${db:Status-Abbrev}|${Version}", "tahtapilot")`. If `qerr == nil && status == "ii |"+installed` → `LastResult = "install-failed"`, return the error (today's behaviour). Otherwise → `FailedVersion = m.Version`, `LastResult = "install-rollback"`, `_, cfgErr := u.Runner.Run(ctx, "dpkg", "--configure", "-a")`, `rbErr := u.rollback(ctx, installed)`, return `errors.Join(err, cfgErr, rbErr)`.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Bir güncelleme kurulamazsa tahta kendiliğinden önceki sürüme dönüyor.`
- **Acceptance:** fake-runner tests: `install failure with an untouched package retries later` (no `FailedVersion`, no `dpkg` call); `install failure with a half-installed package rolls back` (`dpkg --configure -a`, then the `--allow-downgrades` install of the cached previous package, `FailedVersion` set); `ExecRunner refuses other dpkg arguments`. `go test -race ./internal/update/`, Linux vet, full gate.
- **Evidence:** 2026-11-01 D49: untouched versus half-installed red/green fake-runner regressions and strict dpkg argument test; update Go race, Linux vet and full gate passed (`Hepsi geçti.`). Real ETAP package recovery not claimed.

### Audit 2026-11-01-01 — D70: Pardus updates in their own service, package by package (ADR 0013 amended) [x]
- **Why:** D57 runs the whole Pardus upgrade (up to 3 h) inside the oneshot `tahtapilot-update.service`. While it runs, systemd cannot start another round, so a TahtaPilot release waits up to 3 h (contradicts ADR 0012), and the webhook signal of 1.17b is lost. Worse, one long `apt-get upgrade` is not safe on school boards that are often switched off at the wall: an interrupted dpkg run in the middle of hundreds of packages can leave the system unbootable. User decision (2026-11-01, audit question): keep fully automatic, silent Pardus updates, but install them **package by package**, pause between packages as soon as a phone takes control, and never block TahtaPilot's own updates.
- **Read:** ADR 0013 (amendment of 2026-11-01), `internal/update/updater.go` (`Round`, `upgradeSystem`, `ExecRunner`, `inUse`), `cmd/tahtapilot-update/main.go`, `packaging/debian/tahtapilot-update.service`, `.timer`, `postinst`, `apps/sahne/src-tauri/tauri.conf.json` (`bundle.linux.deb.files`), `packaging/debian/smoke.sh`, `internal/board/selftest.go` (system check).
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`, `internal/update/system.go` (new), `internal/update/system_test.go` (new), `cmd/tahtapilot-update/main.go`, `packaging/debian/tahtapilot-system-update.service` (new), `packaging/debian/tahtapilot-system-update.timer` (new), `packaging/debian/postinst`, `packaging/debian/smoke.sh`, `apps/sahne/src-tauri/tauri.conf.json` (two new `files` entries only), `internal/board/selftest.go`, `internal/board/selftest_test.go`, `docs/PROTOCOL.md` (system result values).
- **Decisions (literal):**
  1. **Split:** `Round` no longer calls `upgradeSystem`. New method `func (u *Updater) SystemRound(parent context.Context) error` in `system.go` holds all system logic. `cmd/tahtapilot-update`: with the single argument `--system` it runs `SystemRound` (timeout 4 h from `context.Background()`), otherwise `Round` as today. Any other argument → exit 2.
  2. **Own state file:** system timestamps move to `/var/lib/tahtapilot-update/system-state.json` (constant `SystemStatePath`, field `SystemStatePath` on `Updater`, 0600, atomic) as `{"lastAttempt":"<RFC3339>","lastUpgrade":"<RFC3339>"}`; `State` loses `LastSystemAttempt`/`LastSystemUpgrade`, so the two services never write the same file. A missing or unreadable system state counts as empty (log once, keep going).
  3. **Preconditions** (unchanged values): skip if `inUse()`; skip if `lastUpgrade` < 24 h, or `lastAttempt` < 6 h and newer than `lastUpgrade`; set `lastAttempt`; free space of `/` < 2 GiB → status `low-disk`.
  4. **Steps:**
     1. `dpkg --configure -a`;
     2. `apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 update`;
     3. download everything first: `apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Acquire::http::Dl-Limit=2048 -y --download-only upgrade --with-new-pkgs` (an interrupted download is harmless);
     4. plan: `apt-get -s upgrade --with-new-pkgs` (simulation, no lock needed); collect, in output order, the package names of lines matching `^Inst ([a-z0-9][a-z0-9+.-]*)[ :]`; ignore everything else; a name not matching the regex aborts with `failed`;
     5. for each planned package: if `inUse()` → stop, status `paused-in-use` (do not set `lastUpgrade`; clear `lastAttempt` so the next timer run continues); otherwise `apt-get -o DPkg::Lock::Timeout=600 <aptConfOptions> -y install --only-upgrade --no-remove <name>` (from the cache downloaded in step 3); after each package `dpkg --configure -a` is **not** run (apt configures it);
     6. when the plan is done: `apt-get clean`, `lastUpgrade = now`, status `upgraded`; an empty plan is also `upgraded`.
     The first failing command stops the round with `failed` and its error. The runner allowlist gains no new command (all are `apt-get`/`dpkg`); `--download-only`, `-s`, `--only-upgrade` and `--no-remove` are fixed arguments built by the tool, the package name only comes from the validated plan.
  5. **Status file** `/var/lib/tahtapilot-update/system.json` keeps its format; `result` is one of `upgraded`, `paused-in-use`, `failed`, `low-disk`, and gains `"remaining":<int>` (packages not yet installed; 0 when upgraded).
  6. **Units:** `tahtapilot-system-update.service`: `Type=oneshot`, `User=root`, `ExecStart=/opt/tahtapilot/bin/tahtapilot-update --system`, `EnvironmentFile=/usr/lib/tahtapilot/board.env`, `EnvironmentFile=-/etc/tahtapilot/board.env`, `Nice=19`, `IOSchedulingClass=idle`, `TimeoutStartSec=4h`. `tahtapilot-system-update.timer`: `OnBootSec=15min`, `OnUnitActiveSec=1h`, `RandomizedDelaySec=10min`, `Persistent=true`, `WantedBy=timers.target`. `postinst` adds `systemctl enable --now tahtapilot-system-update.timer || true`. `tauri.conf.json` ships both files under `/lib/systemd/system/`. `smoke.sh` runs `systemd-analyze verify` on them too.
  7. **Self-test:** the `system` check passes for `upgraded` and `paused-in-use`; `detail` shows the result and `remaining`.
- **Don't:** keep any system step in `Round`; run `upgrade`/`dist-upgrade`/`full-upgrade`/`autoremove` as the install step; reboot; touch `checkRelease`; add a dependency on `unattended-upgrades`.
- **Acceptance:** `system_test.go` (fake runner): `TestSystemRoundInstallsPackageByPackage` (command order: configure, update, download-only, simulation, one install per planned package, clean), `TestSystemRoundPausesWhenInUse` (in use before the second package → `paused-in-use`, `remaining` = rest, `lastAttempt` cleared), `TestSystemRoundRejectsBadPlanName`, `TestSystemRoundLowDisk`, `TestSystemRoundSeparateState` (the app `state.json` is never written). `updater_test.go`: `TestRoundDoesNotUpgradeSystem`. `TestMainRejectsUnknownArgument` (or the closest testable seam in `main.go`). Linux vet, `go test -race ./internal/update/ ./internal/board/`, full gate. Field (User queue, Monday install): the self-test `system` check appears.
- **Evidence:** 2026-11-01 D70: red missing SystemRound/field; green package-by-package command order, pause/resume, unsafe plan rejection, low disk, independent state, cooldown and CLI argument tests; update/board Go race, Linux vet, shell syntax and full gate passed (`Hepsi geçti.`). Real ETAP 23 system service and report remain field [~].

### Audit 2026-11-01-01 — D71: a damaged update state must not stop updates for ever [x]
- **Why:** `Round` returns early when `/var/lib/tahtapilot-update/state.json` cannot be parsed (`readState` error). A file damaged by a power cut or a full disk would stop every future update of that board, silently — the one failure the update system must never have.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:** in `readState`, on a JSON parse error (not on other read errors), rename the file to `state.json.bad` (overwrite an older one), log `update state unreadable, starting fresh` once, and return an empty `State` with `nil` error. A read error other than "not exist" still returns the error.
- **Acceptance:** `TestRoundRecoversFromDamagedState` (garbage in `state.json` → the round checks the manifest and installs; `state.json.bad` exists). Full gate.
- **Evidence:** 2026-11-01 D71: red/green `TestRoundRecoversFromDamagedState` validated recovery, release installation and replacement of an older `.bad` backup; full gate with Go race, contracts, TypeScript, Vitest and Cargo ended `Hepsi geçti.`.

### Audit 2026-11-01-01 — D72: freeing spool space must not delete files a board has not fetched [x]
- **Why:** when the 1 GiB spool is full, `offer` deletes the oldest files of **any** board to make room. A file that another board has not downloaded yet (a teacher just sent it) disappears; that board's download gets 404 and the teacher's file never appears.
- **Files (only these):** `internal/server/spool.go`, `internal/server/spool_test.go`.
- **Technique — apply literally:** in `offer`, the eviction loop skips items whose `created` is less than 15 minutes ago (constant `spoolEvictMinAge = 15 * time.Minute`); if the space still does not fit, return `errSpoolFull` as today. `sweepLocked` keeps its behaviour.
- **Acceptance:** `TestSpoolOfferDoesNotEvictFreshFiles` (a fresh file of board A survives an offer from board B that would need its space → `errSpoolFull`), `TestSpoolOfferEvictsOldFiles` (a 20-minute-old file is evicted). `go test -race ./internal/server/`, full gate.
- **Evidence:** 2026-11-01 D72: red/green 10-minute protection and 20-minute eviction tests passed, existing quota test fixture adjusted to one-hour-old evictable files, server race passed. First full gate hit the known unrelated Windows board TempDir cleanup flake (see STATUS D63 finding); second full gate passed, ending `Hepsi geçti.`. `sweepLocked` unchanged.

### Audit 2026-11-01-04 — D77: the web-address field is a real field (cosmetic audit)
- **Why:** Cosmetic audit 2026-11-01 (390 px, real browser): the "Web adresi gönder" sheet shows an unstyled browser input (Arial 13.3 px, 21 px high, 170 px wide), it is not focused when the sheet opens, and the three send buttons stay above the sheet, so the screen shows six buttons at once. On iPhone a field under 16 px also zooms the whole page on focus. The teacher should see one field and one clear action.
- **Read:** `apps/kumanda/src/send/LinkSheet.tsx`, `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts` (`link`).
- **Files (only these):** `apps/kumanda/src/send/LinkSheet.tsx`, `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`, `apps/kumanda/src/send/linkSheet.test.tsx` (new).
- **Technique — apply literally:**
  1. Input attributes: `type="text" inputMode="url" autoFocus enterKeyHint="go" autoCapitalize="off" autoCorrect="off" spellCheck={false} placeholder={strings.link.placeholder}` and `className="k-field"`. New string `link.placeholder` "örnek: eba.gov.tr".
  2. Order inside the form: label text, the input, then a row `<div className="k-sheet-actions">` with the submit button `link.send` "Tahtada aç" (`tp-btn tp-press`, first, full width), then `<div className="k-sheet-actions__row">` with "Yapıştır" and "Vazgeç" (both `tp-btn tp-btn--quiet tp-press`). The confirmation step keeps its two buttons inside the same `k-sheet-actions` structure.
  3. While the sheet is open (input or confirmation step), `Send.tsx` does not render the "Dosya gönder", "Web adresi gönder" and "Fotoğraf çek" buttons; they come back when the sheet closes.
  4. No CSS in this card: Claude styles `k-field`, `k-sheet-actions` and `k-sheet-actions__row` in `[C] D82v`.
- **Don't:** change `normalizeUrl`, the confirmation flow, the paste logic or any string other than `link.placeholder`; add CSS.
- **Release note:** `Sürüm notu: Web adresi gönderirken yazma alanı hemen açılıyor ve daha kolay kullanılıyor.`
- **Acceptance:** `linkSheet.test.tsx`: `focuses the address field on open`, `hides the three send buttons while open`, `enter submits`. Phone tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.

- **Kanıt:** 2026-11-01: all 3 D77 acceptance tests and 73 phone tests passed; phone typecheck, production build and full gate passed ("Hepsi geçti."). [~] Visual check pending (Claude).

### Audit 2026-11-01-04 — D78: recent files on the Live tab and the torn-off page (cosmetic audit, user 2026-11-01)
- **Why:** The Live tab has about 300 px of empty paper between the board preview and the buttons, and the chosen file is never shown while it is sent, although the design's central idea is "a page torn out of the notebook" (DESIGN §1, §7.3). The user chose (2026-11-01): the last three files of this lesson as one-touch sheets, and the sent file shown as a sheet that tears off toward the board preview.
- **Read:** `apps/kumanda/src/App.tsx` (LiveTab), `apps/kumanda/src/send/{Send.tsx,bag.ts,bag.test.ts}`, DESIGN §7.3.
- **Files (only these):** `apps/kumanda/src/App.tsx`, `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/RecentStrip.tsx` (new), `apps/kumanda/src/send/SendingSheet.tsx` (new), `apps/kumanda/src/send/bag.ts`, `apps/kumanda/src/send/bag.test.ts`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. `bag.ts` exports `displayStem(name: string): string`: the name without its last extension (`"Hayvanlar.png"` → `"Hayvanlar"`, `"a.b.pdf"` → `"a.b"`, `"README"` unchanged, a name that would become empty stays unchanged). The Bag list and every new component show `displayStem(displayName)`; the type badge already shows the extension.
  2. **`SendingSheet.tsx`:** rendered by `Send.tsx` in the empty area above the buttons while `phase` is `preparing`, `uploading` or `waiting`, and for 900 ms after it becomes `opened`. Markup: `<div className="k-sending" data-phase={phase}>` containing `<span className="k-sending__holes" aria-hidden="true" />`, the existing type badge, `<strong className="k-sending__name">{displayStem(name)}</strong>` and `<span className="k-sending__bar" style={{ '--tp-progress': progress / 100 }} aria-hidden="true" />`. When `phase` becomes `opened` add the class `is-sent` (Claude's CSS runs the tear-off); after 900 ms the sheet unmounts. The status sentence stays where it is.
  3. **`RecentStrip.tsx`:** on the Live tab, between the preview and the controls, only when no `SendingSheet` is shown and the Bag has ≥ 1 item: heading `recent.title` "Son gönderilenler" and up to the **3 newest** Bag items as buttons `<button className="k-recent__item tp-press">` with the type badge and `displayStem(displayName)` (one line, ellipsis); `aria-label` = `recent.reopen(stem)` "{stem} dosyasını tahtada aç". A tap runs exactly the Bag "Tekrar aç" flow (`reopenFromBag`, including the `invalid_state` re-upload). The item that is open on the board right now gets `aria-current="true"` and is not clickable.
  4. Plain markup with existing classes; Claude adds the look and the tear-off in `[C] D82v`.
- **Don't:** store anything new; change the Bag limit; animate in code (no timers other than the 900 ms unmount); send names anywhere.
- **Release note:** `Sürüm notu: Gönderdiğin dosya ekranda bir defter sayfası olarak görünüyor; son üç dosyayı Canlı ekranından tek dokunuşla yeniden açabiliyorsun.`
- **Acceptance:** `bag.test.ts`: `displayStem drops only the last extension`. New `RecentStrip` test: `shows the three newest`, `reopens through the Bag flow`, `marks the open item current`. New `SendingSheet` test: `shown while sending`, `is-sent after opened then unmounts after 900 ms` (fake timers). Phone tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.

- **Kanıt:** 2026-11-01: all six D78 acceptance tests and 79 phone tests passed; phone typecheck, production build and full gate passed ("Hepsi geçti."). [~] Visual check pending (Claude).

### Audit 2026-11-01-04 — D79: Tools tab — attention switch and one timer row (cosmetic audit, user 2026-11-01)
- **Why:** The Tools tab shows a yellow "Dikkat" tile that looks switched on when it is not, and four nearly identical timer tiles ("1 dk sayaç / Tahtada geri sayım" ×4) with an orphan fifth tile. The user chose (2026-11-01): Dikkat becomes a switch whose state is visible, and the timer becomes one row of minute buttons.
- **Read:** `apps/kumanda/src/App.tsx` (`ToolsTab`, `LiveTab` timer controls, tab bar), `packages/theme/src/strings.ts` (`tools`).
- **Files (only these):** `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx` (new), `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. `ToolsTab` receives `state`. **Attention switch:** one full-width `<button role="switch" aria-checked={on} className="k-switch tp-press">` with `on = state?.scene.kind === 'attention'`: icon `dikkat`, title `tools.attention` "Dikkat", hint `on ? tools.attentionOn : tools.attentionHint` ("Tahtada “Bana bakın” yazıyor" uses the theme message: `tools.attentionOn(message)` → `` `Tahtada “${message}” yazıyor` ``), and a `<span className="k-switch__track" aria-hidden="true"><span className="k-switch__knob" /></span>`. Tap: `on` → `attention.hide`, otherwise `attention.show`. The state comes only from the next `BoardState` (no optimistic flip).
  2. **Timer row:** heading `tools.timer` "Sayaç"; one row of four buttons `className="k-minute tp-press"` with the text `tools.minutes(m)` → `` `${m} dk` `` for 1, 3, 5, 10, `aria-label` `tools.timerQuick(m)`. When a timer exists (`state.overlays.timer`), under the row one line `tools.timerRunning(clock)` "Sayaç çalışıyor · {m:ss}" (use the existing `formatClock` and `now`) plus copies of the Live tab's pause/resume, "+1 dk" and "Kapat" buttons with the same intents and `confirmed` keys (the Live tab keeps its own, unchanged).
  3. Remove the strings `tools.timerHint` usage from the Tools tab (keep the key if the Live tab uses it; otherwise delete it).
  4. **Tab bar accessibility:** the nav gets `role="tablist"`, each tab button `role="tab"`, `aria-selected`, and an accessible name equal to its visible label.
  5. Plain markup with existing classes; Claude styles `k-switch`, `k-minute` and the row in `[C] D82v`.
- **Don't:** change intents, the reducer, the timer logic or the Live tab controls; show the switch on optimistically.
- **Release note:** `Sürüm notu: Araçlar sade: Dikkat'in açık mı kapalı mı olduğu görünüyor, sayaç tek satırdan başlatılıyor.`
- **Acceptance:** `tools.test.tsx`: `switch reflects attention scene`, `switch sends show then hide`, `minute row starts 1 3 5 10`, `running timer line shows m:ss`, `tabs expose role and selection`. Phone tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.

- **Kanıt:** 2026-11-01: all five D79 acceptance tests and 84 phone tests passed; typecheck, production build and full gate passed ("Hepsi geçti."). [~] Visual check pending (Claude).

### Audit 2026-11-01-04 — D80: QR refresh shown as a shrinking line, not a countdown (cosmetic audit, user 2026-11-01)
- **Why:** The board's QR view shows "Yeni kod 0:42" in 60u digits. The teacher does not need it and the class watches the numbers. The user chose (2026-11-01): a thin blue pen line under the code that shrinks until the code refreshes.
- **Read:** `apps/sahne/src/QrCard.tsx`, `apps/sahne/src/StageWindow.tsx` (`nextRefreshLabel`), `apps/sahne/src/qrModel.ts` and its test.
- **Files (only these):** `apps/sahne/src/QrCard.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/qrModel.ts`, `apps/sahne/src/qrModel.test.ts`, `packages/theme/src/strings.ts`.
- **Decisions (literal):** replace `nextLabel: string` with `life: number` (0…1, the remaining share of the 55 s invite period; 1 right after a new invite, 0 at refresh; clamp). `qrModel.ts` exports `inviteLife(requestedAt: number, now: number): number`. In `QrCard` remove the `s-qr__next` block and render under the caption `<span className="s-qr__life" style={{ '--tp-life': life }} aria-hidden="true" />`. Delete `pairing.qrNext` and `nextRefreshLabel` if nothing else uses them. Claude styles `s-qr__life` in `[C] D82v`.
- **Don't:** change the 55 s period, the refresh logic or the manual mode.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `qrModel.test.ts`: `life is 1 at request`, `life is 0.5 halfway`, `life clamps to 0`. Stage tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.

- **Kanıt:** 2026-11-01: three life tests red then green, stage tests 46/46, Sahne typecheck, full gate "Hepsi geçti." (EXIT:0). [~] Visual check pending (Claude).

### Audit 2026-11-01-04 — D81: name suggestions on the pairing name screen (cosmetic audit, user 2026-11-01)
- **Why:** The first-pairing name screen opens with an empty field; the teacher has to think of a name. The user chose (2026-11-01): one-touch suggestions and an example in the field.
- **Read:** `apps/kumanda/src/pairing/Pairing.tsx`, `packages/theme/src/strings.ts` (`pairing`).
- **Files (only these):** `apps/kumanda/src/pairing/Pairing.tsx`, `apps/kumanda/src/pairing/pairingNames.test.tsx` (new), `packages/theme/src/strings.ts`.
- **Decisions (literal):** input gets `placeholder={strings.pairing.namePlaceholder}` "Örnek: Ayşe Öğretmen", `enterKeyHint="go"`, `autoCapitalize="words"`. Under the counter a row `<div className="k-suggest">` with two buttons `className="k-suggest__chip tp-press" type="button"`: `pairing.suggestTeacher` "Öğretmen telefonu", `pairing.suggestLesson` "Ders telefonu"; a tap sets the field to that text (the name label updates live as today) and moves focus to the "Tahtaya bağlan" button. Claude styles `k-suggest` in `[C] D82v`.
- **Don't:** submit on chip tap; change the 40-character limit or the pairing flow.
- **Release note:** `Sürüm notu: Telefonu ilk bağlarken hazır ad önerilerinden birine dokunman yetiyor.`
- **Acceptance:** `pairingNames.test.tsx`: `chip fills the name`, `chip does not submit`, `placeholder shown when empty`. Phone tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.
- **Kanıt:** The three named tests passed; phone suite 87/87, typecheck and full gate `Hepsi geçti.` passed. The prescribed strings and focus behavior were added without changing the 40-character limit or pairing flow; visual check remains pending (Claude).

### Audit 2026-11-01-04 — D82v [C]: phone looks of D77–D79 (Claude) [x]
- **Why:** D77–D79 shipped plain markup in releases 0.151–0.153, so the live phone showed browser-default buttons and fields on the Tools tab and the web-address sheet. Split at audit 2026-11-01-10: the phone looks of the shipped cards are built now; everything else moves to D82w.
- **Done (Claude, 2026-11-01):** `k-field` (56 px, 2 px ink border, radius 10, 18 px, full width) and `k-sheet-actions`; `k-sending` (white sheet with spiral holes, badge, handwritten name, blue progress bar, a sliding bar while preparing, `is-sent` → `tp-tear-off` toward the preview); `k-recent__item` (small sheets in a row at −1.5°/1.2°/−0.6°, badge + name on two lines, the open one straight with a blue ring and highlighter); `k-switch` (track 56 × 32, knob slides, on = `--tp-green`, hint highlighted); `k-minute` (four equal 64 px buttons); tab bar highlighter under the label only. Reduced motion stops every animation.
- **Evidence:** 390 and 320 px in the demo mode, no horizontal scroll; full gate `Hepsi geçti.`.

### Audit 2026-11-01-10 — D82w [C]: cosmetic audit look pass, board and pairing (Claude)
- **Why:** The rest of the cosmetic audit 2026-11-01 (look only) plus the looks of D80 and D81. Claude builds it (AGENTS.md point 8) after D80 and D81.
- **Claude's list:**
  1. **Board Yoklama:** a long phone name ("Ayşe Öğretmenin telefonu", 24 characters) is cut to "telefo…". The name wraps to two lines (`-webkit-line-clamp: 2`), 80u up to 18 characters, 64u above (class `s-approval__name--long` set in `ApprovalCard.tsx` from `[...name].length > 18`).
  2. **Board attention:** "Bana bakın" is about 8% of the height; it becomes 190u (≈ 21%), centred, with the highlighter and a thicker red underline (10u), so the back row reads it from 8 m.
  3. **Board timer digits:** Atkinson Hyperlegible **Mono** draws a slashed zero ("0" looks like "Ø" to children). **Correction (audit 2026-11-01-10):** Atkinson Hyperlegible **Next** slashes the zero too, in every stylistic set (checked in the browser), so `--tp-font` does not help. Board timer digits use `--tp-font-hand` (Playpen Sans, plain zero) 800 with `font-variant-numeric: tabular-nums`; if Playpen has no tabular figures, each digit sits in a fixed-width `1ch` cell so the time does not jitter. The colon in `--tp-ink-muted`. The phone keeps its fonts (the teacher reads it, not the class).
  4. **Board QR:** the hint wraps a single word ("tut.") to its own line → `text-wrap: balance` on `s-qr__hint`; style D80's `s-qr__life` (4u `--tp-blue` line, width = `calc(var(--tp-life) * 100%)`, `transition: width 1s linear`, rounded ends).
  5. **Board handle menu:** "Telefonları unut" sits between normal items. Move it last, separated by 16u, in the `tp-btn--danger` look; the dev-only "Geliştirme: PDF denemesi" keeps its build gate.
  6. **Phone pairing A:** the body repeats the three numbered steps → `pairing.scanHint` becomes "Tahtada beliren kodu telefonunun kamerasıyla okut."; the mini board shows a QR-like square with three finder corners instead of a chequerboard.
  7. **Phone pairing E (expired):** "süresi doldu" is said three times (red banner, body, margin note). For `gone`/`expired` the red banner is not shown; heading + body + margin note stay. Network and `rate` errors keep the banner.
  8. **Looks of D80–D81:** `s-qr__life` (item 4) and `k-suggest__chip` (`tp-chip` look, 44 px high).
- **Acceptance:** screenshots at 320/390 px (phone) and 1600 × 900, 1920 × 1080 (board), reduced motion checked; full gate `Hepsi geçti.`.

### Release 2026-11-02 — D95: the board package build keeps its downloads between releases
- **Why:** User (2026-11-02): "github da bir ton şey indirdi.. her defasında böyle mi olacak". Every product release runs `Build the single Debian package` for about 5 minutes (run 5cfda19: 12:57:20–13:02:31) because the Docker volume `tahtapilot-sahne-cache` lives on a fresh GitHub machine each time: apt packages, Go, the Rust toolchain, pnpm, the npm packages and all crates are downloaded again and Tauri is compiled from nothing. The repository is private, so these minutes count against the free monthly Actions quota (71 runs on 1–2 Nov). **Decision (user, 2026-11-02):** keep the downloads and the compile cache between releases with `actions/cache`; nothing in the product changes.
- **Read:** `.github/workflows/ci.yml` job `release` (step "Build the single Debian package" and the existing `actions/cache@v4` use in job `gate`), `packaging/debian/build.sh` lines 1–70 (`/cache` layout).
- **Files (only these):** `.github/workflows/ci.yml`.
- **Technique — apply literally:**
  1. In job `release`, directly **before** step "Build the single Debian package", add:
     ```yaml
      - name: Restore the package build cache
        if: steps.credentials.outputs.enabled == 'true'
        uses: actions/cache@v4
        with:
          path: ${{ runner.temp }}/tp-build-cache
          key: deb-build-${{ runner.os }}-${{ hashFiles('apps/sahne/src-tauri/Cargo.lock', 'pnpm-lock.yaml', 'go.sum', 'packaging/debian/build.sh') }}
          restore-keys: |
            deb-build-${{ runner.os }}-
     ```
  2. In step "Build the single Debian package": before `docker run`, add `mkdir -p "$RUNNER_TEMP/tp-build-cache"`; replace the line `-v tahtapilot-sahne-cache:/cache \` with `-v "$RUNNER_TEMP/tp-build-cache:/cache" \`; after the `docker run …` command (as the step's last line) add `sudo chown -R "$(id -u):$(id -g)" "$RUNNER_TEMP/tp-build-cache"` (the container writes as root; the cache action saves as the runner user in its post step).
  3. Nothing else changes: `build.sh` keeps its `/cache` layout and its own "already installed?" checks, which now find the restored tools.
- **Don't:** cache `dist/packages`, the signing key or anything outside `$RUNNER_TEMP/tp-build-cache`; change `build.sh`, the image, the gate job, signing or publishing; add a scheduled workflow.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`). D64: this commit makes no release.
- **Acceptance:** workflow YAML valid (the gate's workflow check); full gate `Hepsi geçti.`. Live (Claude, `[~]`): the first product release after D95 saves the cache (post step "Restore the package build cache" shows `Cache saved`); on the second one the step shows `Cache restored` and "Build the single Debian package" takes under 2.5 minutes. Claude quotes both timings in the log.
- **Kanıt:** Targeted workflow assertions were red before the change and green after; YAML validation passed; full `node scripts/check.mjs` ended `Hepsi geçti.`. Live cache save/restore and second-release timing remain `[~]` for Claude.

### Audit 2026-11-02-12 — D94: the board self-test stops reporting false failures and says why media failed
- **Why:** The first classroom board (0.172, 2 Nov) reported `failed: media, vault, stage, system` (server journal `field selftest`), although pairing and phone control worked (acks ≈ 250 ms). Traced in code: (1) **vault** — `selftest.go:182` creates `<state>/vault` with `os.MkdirAll(…, 0o755)`, but `tahtapilotd.service` runs with `UMask=0007`, so a fresh board gets `0750` and the check (`perm & 0o005`) fails; `material.go:184-189` already chmods after creating, the self-test does not. (2) **stage** — fails only because `prepared := vaultOK` (`selftest.go:229`), a follow-on of (1). (3) **system** — the self-test runs right after installation, but the first system update starts 15 min after boot (`tahtapilot-system-update.timer`), so a missing `system.json` is reported as `failed` on every new board. (4) **media** — `checkSelftestMedia` throws away GStreamer's error output, so the report only says `none`; the cause cannot be seen from home.
- **Read:** `internal/board/selftest.go` (`add`, vault, stage, system and media parts), `internal/board/selftest_test.go` (`TestSelftestSystemDetails`, `TestSelftestVaultReadability`, `TestSelftestOfficeAndMedia`), `internal/board/material.go:184-189`, `packaging/debian/tahtapilotd.service`.
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/board/selftest_linux_test.go` (new; `//go:build linux`, because `syscall.Umask` does not exist on Windows).
- **Technique — apply literally:**
  1. **Vault:** directly after `vaultOK := os.MkdirAll(r.vaultDir, 0o755) == nil` insert
     ```go
     	if vaultOK {
     		// D94: the daemon's UMask=0007 turns 0755 into 0750; the session must read the vault (same as material.go).
     		vaultOK = os.Chmod(r.vaultDir, 0o755) == nil
     	}
     ```
     Nothing else in the vault check changes (the `private` and `0o005` checks stay).
  2. **System:** keep `systemOK := false` for every present status; only the missing-file case changes: initialise `systemDetail := "no system update yet"` as today but set `systemOK := true` before the `if raw, err := os.ReadFile(systemPath); err == nil {` block, and inside that block set `systemOK = false` as its first statement. Result: missing file → `passed` with detail `no system update yet`; `upgraded`/`paused-in-use` → passed; `failed`, `low-disk` and any other result → failed, exactly as today.
  3. **Media:** `checkSelftestMedia` becomes
     ```go
     func checkSelftestMedia(ctx context.Context, file string) error {
     	runCtx, cancel := context.WithTimeout(ctx, 60*time.Second)
     	defer cancel()
     	cmd := exec.CommandContext(runCtx, "gst-launch-1.0", "-q",
     		"filesrc", "location="+file, "!", "decodebin", "!", "fakesink", "sync=false")
     	out, err := cmd.CombinedOutput()
     	if err == nil {
     		return nil
     	}
     	lines := strings.Split(strings.TrimSpace(string(out)), "\n")
     	last := strings.TrimSpace(lines[len(lines)-1])
     	if last == "" {
     		last = err.Error()
     	}
     	return fmt.Errorf("%s: %s", filepath.Base(file), last)
     }
     ```
     and in the media loop keep the first error: declare `var mediaErr error` before the loop, and in the error branch add `if mediaErr == nil { mediaErr = err }`. After `mediaDetail` is built: `if mediaErr != nil { mediaDetail = mediaErr.Error() }`. The existing 120-byte cut in `add` stays (it must not split a UTF-8 character: replace `detail = detail[:120]` with a cut at the last rune start ≤ 120, `for len(detail) > 120 { _, size := utf8.DecodeLastRuneInString(detail); detail = detail[:len(detail)-size] }`).
- **Don't:** change `tahtapilotd.service` (its `UMask` protects the state files), the check order or names, the server's report validation, the once-per-version marker, or add new checks; never log the media path beyond `filepath.Base`.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `TestSelftestSystemDetails` case `missing` now expects `"passed", "no system update yet"` (other cases unchanged); new `TestSelftestVaultChmodUnderUmask` in `selftest_linux_test.go` (set `old := syscall.Umask(0o007)` and `defer syscall.Umask(old)`, remove the vault dir, run, assert vault `passed` and the dir mode `0755`); `TestSelftestOfficeAndMedia` gains a case where the fake media func returns `errors.New("ornek.mp3: no decoder")` and the detail equals that text; new `TestSelftestDetailCutKeepsRunes` (130 × `ş` → detail is valid UTF-8 and ≤ 120 bytes). `go test -race ./internal/board/`, Linux vet, full gate `Hepsi geçti.`. After the release, Claude reads the board's next self-test through the lab (`[~] field check pending (Claude)`).
- **Kanıt:** Missing-system, decoder-error and UTF-8 tests failed before the change and passed afterward. Board race tests, Linux vet and full `node scripts/check.mjs` ended `Hepsi geçti.`. Linux-only runtime and physical ETAP 23 self-test remain `[~]` for CI/Claude.

### Audit 2026-11-02-13 — D96: the media self-test reports GStreamer's real cause, not its last line
- **Why:** D94 (Claude's literal code) keeps the **last** output line of `gst-launch-1.0 -q`. Claude ran the exact command in Debian 12 with `ornek.mp3` and a missing plug-in; the output is
  ```
  ERROR: from element /GstPipeline:pipeline0/GstDecodeBin:decodebin0: Your GStreamer installation is missing a plug-in.
  Additional debug info:
  ../gst/playback/gstdecodebin2.c(4704): gst_decode_bin_expose (): /GstPipeline:pipeline0/GstDecodeBin:decodebin0:
  no suitable plugins found:
  Missing decoder: ID3 tag (application/x-id3)

  ERROR: pipeline doesn't want to preroll.
  ```
  so the board report would say only `ornek.mp3: ERROR: pipeline doesn't want to preroll.` — the cause (`Missing decoder: …`) is lost, and the classroom board's media failure still cannot be diagnosed from home.
- **Read:** `internal/board/selftest.go` (`checkSelftestMedia`), `internal/board/selftest_test.go` (`TestSelftestOfficeAndMedia`).
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`.
- **Technique — apply literally:**
  1. Add this function directly below `checkSelftestMedia`:
     ```go
     // selftestMediaDetail picks the line that names the cause (D96); GStreamer prints it before its summary line.
     func selftestMediaDetail(file string, out []byte, runErr error) string {
     	lines := strings.Split(strings.TrimSpace(string(out)), "\n")
     	detail := ""
     	for _, line := range lines {
     		line = strings.TrimSpace(line)
     		if strings.HasPrefix(line, "Missing decoder:") || strings.HasPrefix(line, "Missing element:") {
     			detail = line
     			break
     		}
     	}
     	if detail == "" {
     		for _, line := range lines {
     			line = strings.TrimSpace(line)
     			if rest, ok := strings.CutPrefix(line, "ERROR: from element "); ok {
     				if i := strings.Index(rest, ": "); i >= 0 {
     					detail = strings.TrimSpace(rest[i+2:])
     					break
     				}
     			}
     		}
     	}
     	if detail == "" {
     		detail = strings.TrimSpace(lines[len(lines)-1])
     	}
     	if detail == "" && runErr != nil {
     		detail = runErr.Error()
     	}
     	return strings.ReplaceAll(detail, file, filepath.Base(file))
     }
     ```
  2. In `checkSelftestMedia` replace everything after `if err == nil { return nil }` with
     ```go
     	return fmt.Errorf("%s: %s", filepath.Base(file), selftestMediaDetail(file, out, err))
     ```
- **Don't:** change the gst command, its timeout, the media loop, the 120-byte cut in `add` or any other check; add a check; log the full fixture path.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** new table test `TestSelftestMediaDetail` in `selftest_test.go`, input `out` and expected result: (1) the seven-line output quoted under **Why** (file `/usr/share/tahtapilot/fixtures/ornek.mp3`) → `Missing decoder: ID3 tag (application/x-id3)`; (2) only `ERROR: from element /GstPipeline:pipeline0/GstFileSrc:filesrc0: Could not open resource for reading.` plus `ERROR: pipeline doesn't want to preroll.` → `Could not open resource for reading.`; (3) `ERROR: from element /GstPipeline:pipeline0/GstFileSrc:filesrc0: Resource not found: /usr/share/tahtapilot/fixtures/ornek.mp3` (same file) → `Resource not found: ornek.mp3`; (4) empty output with `runErr = errors.New("exit status 1")` → `exit status 1`. `go test -race ./internal/board/`, Linux vet, full gate `Hepsi geçti.`. Field: Claude reads the board's next self-test through the lab (`[~]`).
- **Kanıt:** The new four-case table test was red before the prescribed helper, then passed. Board race tests, Linux vet and the complete gate passed (`Hepsi geçti.`, `EXIT:0`); physical ETAP 23 media report remains `[~]` for Claude.

### Audit 2026-11-02-13 — D97: an updater signal burst never switches off instant updates
- **Why:** On the VPS, `tahtapilot-server-update.path` stood `failed (Result: unit-start-limit-hit)` from 31 Oct 12:53 until Claude restarted it on 2 Nov: several update signals within 10 s (GitHub sends more than one release event per release) started the oneshot service more than systemd's default 5 times per 10 s, and a path unit whose service hits the start limit stays failed for good. Updates then waited for the 2-minute timer instead of starting at once (user rule 2026-10-30: install the moment a release is published). The board's `tahtapilot-update.path` triggers `tahtapilot-update.service` the same way and can fail the same way.
- **Read:** `infra/vps/tahtapilot-server-update.service`, `packaging/debian/tahtapilot-update.service`.
- **Files (only these):** `infra/vps/tahtapilot-server-update.service`, `packaging/debian/tahtapilot-update.service`; plus a test file only if a test in the repository pins the exact content of either unit (supporting change, name it in the log).
- **Technique — apply literally:** in both files add the line `StartLimitIntervalSec=0` as the last line of the `[Unit]` section (after `Wants=network-online.target`). Nothing else changes: a oneshot service already absorbs triggers that arrive while it runs, so no other limit is needed.
- **Don't:** touch the `.path` or `.timer` units, the service type, user, environment or `ExecStart`; add `Restart=`; change the updaters.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`). The board unit ships in the package, so this commit makes a release (D64).
- **Acceptance:** `grep -c '^StartLimitIntervalSec=0$'` gives 1 for each file, in its `[Unit]` section; the Debian package build test of the gate (if run on the card's machine) and full gate `Hepsi geçti.`. Then `[~]` User queue "D97 VPS": Claude reinstalls the VPS unit with the user's go-ahead.
- **Kanıt:** Red `grep -c` returned 0 in both services; green checks returned 1 each and verified the exact `[Unit]` position. The full gate passed (`Hepsi geçti.`, `EXIT:0`). Windows host: Debian package build not run. VPS unit reinstall and physical board check remain with Claude.

### Audit 2026-11-03-14 — D98: the load test's latency limits never make CI red by chance; CI runs the race suite once
- **Why:** 1.14's latency limits are asserted inside the gate's `go test -race -count=1 ./...`, where the race detector slows everything and every package runs in parallel on a two-core shared runner. CI run 41588331271 (commit 92e47b3) failed with `healthy p95 401.14 ms` (limit 300) although all 1000 + 1000 acknowledgements arrived; the next three runs passed with the same code. A random red run blocks a release. The same job also runs the whole race suite twice (the gate, then the step "Go race tests"), which costs several minutes of the private repository's Actions minutes on every push (user rule 2026-11-02).
- **Read:** `internal/e2e/load_test.go` (end of `TestEndToEndThousandIntents`), `.github/workflows/ci.yml` (job `gate`, step "Go race tests").
- **Files (only these):** `internal/e2e/load_test.go`, `internal/e2e/race_on_test.go` (new), `internal/e2e/race_off_test.go` (new), `.github/workflows/ci.yml` (that one step only).
- **Technique — apply literally:**
  1. `internal/e2e/race_on_test.go`:
     ```go
     //go:build race

     package e2e

     // raceEnabled is true when the test binary is built with -race.
     const raceEnabled = true
     ```
  2. `internal/e2e/race_off_test.go`: the same file with `//go:build !race` and `const raceEnabled = false`.
  3. `load_test.go`: replace the block
     ```go
     	if healthy.P95Ms >= 300 || faulty.P95Ms >= 2000 || faultyMax >= 10*time.Second {
     		t.Fatalf("latency limits: healthy p95 %.2f ms, faulty p95 %.2f ms, faulty max %s", healthy.P95Ms, faulty.P95Ms, faultyMax)
     	}
     ```
     with
     ```go
     	if raceEnabled {
     		t.Logf("latency limits are checked without -race (CI step \"Load test latency\")")
     	} else if healthy.P95Ms >= 300 || faulty.P95Ms >= 2000 || faultyMax >= 10*time.Second {
     		t.Fatalf("latency limits: healthy p95 %.2f ms, faulty p95 %.2f ms, faulty max %s", healthy.P95Ms, faulty.P95Ms, faultyMax)
     	}
     ```
     Every other assertion of the test (ack counts, `assertSeen`, pending intents, unique acks, HTTPS invite) stays as it is, with and without `-race`.
  4. `ci.yml`, job `gate`: replace the step
     ```yaml
           - name: Go race tests
             run: go test -race -count=1 ./...
     ```
     with
     ```yaml
           - name: Load test latency
             run: go test -count=1 -run '^TestEndToEndThousandIntents$' ./internal/e2e/
     ```
     The gate step before it already runs `go test -race -count=1 ./...`.
- **Don't:** change the limits (300 ms, 2000 ms, 10 s), the counts, the 10 % disruption or the seeds; add `t.Skip`; touch `scripts/check.mjs` (protected, AGENTS.md §6.15) or any other CI step.
- **Release note:** none. Test and CI only, so no release (D64).
- **Acceptance:** `go test -race -count=1 ./internal/e2e/` passes and prints the new log line; `go test -count=1 -run '^TestEndToEndThousandIntents$' ./internal/e2e/` passes and enforces the limits (quote its healthy/faulty lines in the log); Linux vet; full gate `Hepsi geçti.`. CI of the pushed commit green; quote the healthy/faulty lines of its "Load test latency" step in the log.
- **Evidence:** The race e2e suite printed the non-race latency log and passed; the standalone normal load reported healthy p95=31.61 ms, faulty p95=1161.96 ms, faulty max=3.6578414s, both 1000 acks. Linux vet and full gate passed (`Hepsi geçti.`, `EXIT:0`). Pushed CI evidence remains for the next audit.

### Audit 2026-11-03-14 — D99: more than ten files start sending at once
- **Why:** 2.9 decision 1 says the limit line "En fazla 10 dosya birlikte gönderilebilir; ilk 10 dosya gönderiliyor." stays on the status line for 4 s before the batch line takes over. `chooseMany` in `Send.tsx` instead **awaits** a 4 s timer before it prepares anything, so a teacher who picks 11 photos waits 4 s with nothing happening. The status line already gives `batchLimit` priority over every other text, so the batch can run underneath it.
- **Read:** `apps/kumanda/src/send/Send.tsx` (`chooseMany`, `limitTimer`, `statusText`), `apps/kumanda/src/send/SendingSheet.test.tsx` (its hook harness and fake timers).
- **Files (only these):** `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/SendingSheet.test.tsx`.
- **Technique — apply literally:**
  1. In `chooseMany`, replace
     ```ts
           if (files.length > BATCH_MAX_FILES) {
             setBatchLimit(true)
             await new Promise<void>((resolve) => {
               limitTimer.current = setTimeout(() => {
                 limitTimer.current = null
                 resolve()
               }, 4000)
             })
             setBatchLimit(false)
           }
     ```
     with
     ```ts
           if (files.length > BATCH_MAX_FILES) {
             if (limitTimer.current !== null) clearTimeout(limitTimer.current)
             setBatchLimit(true)
             limitTimer.current = setTimeout(() => {
               limitTimer.current = null
               setBatchLimit(false)
             }, 4000)
           }
     ```
  2. In the `finally` of `chooseMany`, directly before the existing `setBatchLimit(false)`, add
     ```ts
           if (limitTimer.current !== null) {
             clearTimeout(limitTimer.current)
             limitTimer.current = null
           }
     ```
  Nothing else changes (strings, order, data question, statuses).
- **Don't:** change `batch.ts`, the strings, the 10-file limit or the status priority.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: 10'dan fazla dosya seçtiğinde gönderim beklemeden başlıyor.`
- **Acceptance:** `SendingSheet.test.tsx`, with the file's existing hook harness, fake timers and stubbed `prepareFile`/`uploadFile`: `more than ten files start preparing at once` (choose 11 files through the "Dosya gönder" input; before any timer advance the first file is being prepared and the status text is `send.batchLimit`; after `advanceTimersByTime(4000)` the status text is no longer `send.batchLimit`). Phone tests, typecheck, phone production build, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)` joins the existing 2.9 line.
- **Evidence:** The 11-file regression test was red before the fix (zero preparations before timer advance) and green after (3/3); the first file prepares immediately, and the limit message disappears after 4000 ms. Phone tests 121/121, TypeScript, production build and full gate passed (`Hepsi geçti.`, `EXIT:0`). Claude's visual check remains in the 2.9 field item.

### Field 2026-11-03 — D100: video and audio play on the board (blob URL), and the media self-test has its tool
- **Why:** The classroom board's self-tests (server `board_reports`, 0.180 and 0.190) say `media=failed [ornek-h264.mp4: exec: "gst-launch-1.0": executable file not found in $PATH]` and `stage=failed [pdf 2 pages, video failed, audio failed]` (vault and system pass since D94). Two separate causes:
  1. `gst-launch-1.0` comes from `gstreamer1.0-tools`, which the package does not depend on. The ETAP Docker image installs it by hand, so tests never saw the gap.
  2. **Video and audio never play in the shell.** WebKitGTK passes a `<video>`/`<audio>` URL to GStreamer, which has no source for the `asset:` scheme. `convertFileSrc` gives exactly such a URL. `fetch()` reads `asset:` fine, which is why the PDF part passes. Claude reproduced this in `tahtapilot/etap23:dev` (WebKitGTK 2.50.6 + `gstreamer1.0-libav`) with an `asset` URI scheme handler that answers Range requests: `asset://localhost/ornek-h264.mp4` and `…/ornek.mp3` → `MEDIA_ERR_SRC_NOT_SUPPORTED` (code 4); the same files from `file://` → `canplay`; a blob URL from `fetch(asset://…)` → `canplay` for both. Registering the scheme as secure/CORS-enabled changes nothing. So every video or audio a teacher sends today shows "açılamadı" on the board.
  **Decision (user, 2026-11-03):** the stage loads the file into memory and plays it from a blob URL; no local server.
- **Read:** `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/selfTestProbe.ts`, `apps/sahne/src/content/selfTestProbe.test.ts`, `apps/sahne/src/StageWindow.tsx` (the `selftest-stage` branch), `apps/sahne/src-tauri/tauri.conf.json` (`security.csp`, `bundle.linux.deb.depends`), `packaging/debian/smoke.sh` (the `tp_dep` loop).
- **Files (only these):** `apps/sahne/src/content/mediaUrl.ts` (new), `apps/sahne/src/content/mediaUrl.test.ts` (new), `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/selfTestProbe.ts`, `apps/sahne/src/content/selfTestProbe.test.ts`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src-tauri/tauri.conf.json`, `packaging/debian/smoke.sh`.
- **Technique — apply literally:**
  1. New file `apps/sahne/src/content/mediaUrl.ts`:
     ```ts
     // D100: WebKitGTK hands <video>/<audio> URLs straight to GStreamer, which has no source for the
     // asset: scheme (MEDIA_ERR_SRC_NOT_SUPPORTED on ETAP 23). fetch() reads asset: fine, so media
     // plays from a blob URL of the fetched file.
     export type MediaUrl = { url: string; release: () => void }

     export async function loadMediaUrl(path: string, signal?: AbortSignal): Promise<MediaUrl> {
       const response = await fetch(path, { signal })
       if (!response.ok) throw new Error('media fetch failed')
       const url = URL.createObjectURL(await response.blob())
       return { url, release: () => URL.revokeObjectURL(url) }
     }
     ```
  2. `ContentStage.tsx`:
     - Add `import { loadMediaUrl } from './mediaUrl.ts'` after the `./pdfDoc.ts` import.
     - Directly below `const path = entry ? convertFileSrc(entry.path) : null` add
       ```ts
         const [media, setMedia] = useState<{ path: string; url: string } | null>(null)
         // D100: only the blob URL of the current file reaches the media element.
         const mediaUrl = media && media.path === path ? media.url : null
       ```
     - Directly after the PDF loading effect (the one that ends with `}, [path, scene.materialId, scene.media])` and calls `backend.destroy()`), add this effect:
       ```ts
         useEffect(() => {
           if ((scene.media !== 'video' && scene.media !== 'audio') || !path || entry?.media !== scene.media) return
           const controller = new AbortController()
           let loaded: { release: () => void } | null = null
           let cancelled = false
           void (async () => {
             try {
               const source = await loadMediaUrl(path, controller.signal)
               if (cancelled) {
                 source.release()
                 return
               }
               loaded = source
               setMedia({ path, url: source.url })
             } catch {
               if (!cancelled) setError(true)
             }
           })()
           return () => {
             cancelled = true
             controller.abort()
             loaded?.release()
           }
         }, [path, scene.materialId, scene.media])
       ```
     - In the play/pause effect, change the dependency list `[scene.media, scene.playing, path, error]` to `[scene.media, scene.playing, path, mediaUrl, error]`.
     - In the JSX, the video line becomes `{scene.media === 'video' && mediaUrl && <video ref={video} src={mediaUrl} playsInline` (rest of the element unchanged). In the audio block keep `{scene.media === 'audio' && path && <div className="s-content__audio">` and the `Icon`; the `<audio …/>` element becomes `{mediaUrl && <audio ref={audio} src={mediaUrl} onEnded={() => dispatch('content.pause')} onError={() => setError(true)} />}`. Images and PDFs keep using `path`.
  3. `selfTestProbe.ts`:
     - Add `type MediaLoader = (path: string) => Promise<{ url: string; release: () => void }>` below `type PdfOpener`.
     - `runStageSelfTest` gets a fourth parameter `loadMedia: MediaLoader` (after `openPdf`).
     - In `media`, directly after `if (!entry || entry.media !== kind) return false`, add
       ```ts
           let source: { url: string; release: () => void }
           try {
             source = await loadMedia(entry.path)
           } catch {
             return false
           }
       ```
       In the existing `makeMedia` `catch`, call `source.release()` before `return false`. In `finish`, add `source.release()` directly after `element.load()`. `element.src = entry.path` becomes `element.src = source.url`.
  4. `StageWindow.tsx`: import `loadMediaUrl` from `./content/mediaUrl.ts` and pass `(path) => loadMediaUrl(path)` as the fourth argument of `runStageSelfTest`, after the PDF opener. Nothing else in the branch changes.
  5. `tauri.conf.json`: in `security.csp`, `media-src asset: http://asset.localhost` becomes `media-src asset: http://asset.localhost blob:` (without it the CSP blocks the blob URL). In `bundle.linux.deb.depends`, add `"gstreamer1.0-tools"` directly after `"gstreamer1.0-libav"`.
  6. `smoke.sh`: add `gstreamer1.0-tools` to the `tp_dep` list after `gstreamer1.0-libav`, and directly after that loop add `command -v gst-launch-1.0 >/dev/null`.
- **Don't:** add a local HTTP server or a new Tauri plugin, widen the asset scope, change the PDF or image path, change `checkSelftestMedia`, or add a loading element or string (the stage stays empty for the moment the file loads; the audio icon stays visible).
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Tahtaya gönderilen video ve ses dosyaları artık oynatılıyor.`
- **Acceptance:** `mediaUrl.test.ts` (stub `fetch`, `URL.createObjectURL`, `URL.revokeObjectURL` with `vi.stubGlobal`/`vi.spyOn`): `fetches the file and returns a blob URL` (fetch called with the path and the signal; the URL is the stub's; `release()` revokes exactly that URL once) and `rejects a failed response without creating a URL` (`ok: false` → rejects, `createObjectURL` not called). `selfTestProbe.test.ts`: every existing call passes a fake loader `async (path) => ({ url: \`blob:${path}\`, release })`; new `plays media from the loader URL and releases it` (each media element's `src` is `blob:<entry path>`, `release` called once per media) and `a failing loader fails that media without creating an element` (loader rejects → `video: false, audio: false`, the media factory is not called). Shell tests, typecheck, full gate `Hepsi geçti.`; CI's package smoke passes. `[~] Physical board pending (Claude, lab):` the classroom board's next self-test shows `media=passed` and `stage=passed [pdf 2 pages, video ok, audio ok]`, and a video sent from the phone plays.
- **Evidence:** Media URL and self-test regression tests failed before implementation, then passed (8/8); shell tests 56/56 and typecheck passed. Full gate succeeded with `Hepsi geçti.` and `EXIT:0`. CI package smoke and physical ETAP playback/self-tests remain pending for Claude.

### Audit 2026-11-03-16 — D102: remove the embedded C2PA manifests from every image asset and block new ones (ADR 0015)
- **Why:** 66 tracked image files (49 SVG, 15 PNG, 2 GIF: `packages/assets/{icons,illustrations,brand,brand/png,brand/pwa}`, `apps/kumanda/public/icons`, `docs/release-page/assets`) carry an invisible C2PA provenance manifest that names an AI tool and its vendor. The icons are inlined into the phone bundle: `apps/kumanda/dist/assets/main-*.js` is 457 KB, of which 364 KB are these manifests (gzip 50 KB → 24 KB without them), downloaded on the teacher's own mobile data. **Decision (user, 2026-11-03, "Temizle ve engelle"):** strip all of them once and add a guard so none comes back. The user explicitly allows this card to change the protected files `scripts/guards.mjs` and `packages/assets/{icons,illustrations,brand}/*` (AGENTS.md §6.15); the permission is for D102 only. Claude verified the method in a scratch clone: 66 files cleaned, a second run changes nothing, all 17 PNG/GIF files decode (both GIFs keep 30 frames), SVG paths are byte-identical apart from the removed element and attribute, the guard below is red before and green after.
- **Read:** `docs/adr/0015-varliklarda-kaynak-etiketi-yok.md`, `docs/reference/d102/strip-c2pa.mjs`, `docs/reference/d102/SHA256SUMS`, `scripts/guards.mjs` (the line `if (problems.length) {` and the D10 block above it).
- **Files (only these):** new `scripts/strip-c2pa.mjs`; `scripts/guards.mjs`; the 66 image files the script rewrites (do not list or pick them by hand: the script finds them).
- **Technique — apply literally:**
  1. Create `scripts/strip-c2pa.mjs` as a byte-for-byte copy of `docs/reference/d102/strip-c2pa.mjs` (`*** Add File` + `*** Newline: lf`, content copied exactly). Verify `Get-FileHash -Algorithm SHA256 scripts/strip-c2pa.mjs` equals the hash in `docs/reference/d102/SHA256SUMS`.
  2. Run it once as the signed-in user from the repository root: `talvora_user_run {"executable":"C:\Program Files\nodejs\node.exe","arguments":["scripts/strip-c2pa.mjs"],"workingDirectory":"C:\Users\tayla\Repos\TahtaPilot","timeoutSeconds":110}`. The last line must be `strip-c2pa: 66 dosya temizlendi`. Run it a second time: the last line must be `strip-c2pa: 0 dosya temizlendi`. These binary rewrites are the one place in this card where a script, not `talvora_apply_patch`, changes repository files; that is intended.
  3. In `scripts/guards.mjs`, insert exactly this block directly above the line `if (problems.length) {` (with one empty line after it):
     ```js
     // ADR 0015: image assets carry no embedded C2PA provenance manifest.
     for (const f of files.filter((f) => /\.(svg|png|gif)$/i.test(f))) {
       if (readFileSync(join(root, f)).toString('latin1').toLowerCase().includes('c2pa')) {
         fail('ADR 0015 varlık etiketi', `${f}: gömülü C2PA etiketi var; node scripts/strip-c2pa.mjs ${f}`)
       }
     }
     ```
  4. Stage every changed path by name: `git status --porcelain` lists them; add `scripts/strip-c2pa.mjs`, `scripts/guards.mjs`, each rewritten image, `docs/STATUS.md`, `docs/ROADMAP.md` and `.context7/verification.json`. Never `add -A`.
- **Don't:** edit any image by hand, re-export, resize, recompress or rename an image; touch `packages/assets/ASSETS.md`, `assets.test.ts`, the reference files or any other guard; add a dependency.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Telefon uygulaması ilk açılışta yaklaşık yarı yarıya daha az veri indiriyor.`
- **Acceptance:** the red proof of the guard is Claude's (scratch clone, 66 `[ADR 0015 varlık etiketi]` lines); keep the step order 1, 2, 3. After all steps: `node scripts/guards.mjs` prints `guards: … kural ihlali yok`; `git grep -c -i c2pa -- '*.svg'` prints nothing; phone production build passes and `apps/kumanda/dist/assets/main-*.js` is below 120 000 bytes (write the size in the log); phone tests, assets tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`: every icon, illustration and the app icon look unchanged on the phone at 390 px and on the release page.
- **Kanıt:** Reference SHA-256 matched; strip script changed 66 images then 0 on repeat; guard clean on 594 files and no SVG C2PA matches; phone main JS 91,438 bytes, production build passed, phone 123/123 tests, assets 65/65 tests and typecheck passed; full gate `Hepsi geçti.` (EXIT:0). [~] Visual review pending (Claude).

### 2026-11-06 — D105: audio and video show how far they have played
- **Why:** User decision 2026-11-06 ("Evet, kart yaz"), after the Kalem audit of `[C] 2.4v`: while a sound or a video plays on the board, the teacher cannot see where it is or how long is left. The board shows the elapsed and total time and a progress line; Claude styles it afterwards in `[C] 2.4w` (plain markup now, AGENTS.md point 8).
- **Read:** `apps/sahne/src/content/ContentStage.tsx` (the `<audio>` and `<video>` elements, the playing effect), `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`, `packages/scenes/src/time.ts` (`formatClock`).
- **Files (only these):** `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`, `packages/theme/src/strings.ts`.
- **Technique — apply literally:**
  1. `contentModel.ts`: add
     ```ts
     /** D105: elapsed/total for the board's progress line; null while the length is unknown. */
     export function mediaProgress(currentS: number, durationS: number): { fraction: number; text: string } | null {
       if (!Number.isFinite(durationS) || durationS <= 0) return null
       const current = Math.min(Math.max(Number.isFinite(currentS) ? currentS : 0, 0), durationS)
       return { fraction: current / durationS, text: `${formatClock(Math.floor(current) * 1000)} / ${formatClock(Math.floor(durationS) * 1000)}` }
     }
     ```
     (import `formatClock` from `@tahtapilot/scenes`).
  2. `ContentStage.tsx`: `const [progress, setProgress] = useState<{ current: number; duration: number }>({ current: 0, duration: 0 })`. On both the `<audio>` and the `<video>` element add `onTimeUpdate`, `onLoadedMetadata` and `onDurationChange`, each `(event) => setProgress({ current: event.currentTarget.currentTime, duration: event.currentTarget.duration })`. Compute `const shown = mediaProgress(progress.current, progress.duration)`.
  3. Render, only when `(scene.media === 'audio' || scene.media === 'video') && shown && !error`, directly after the `.s-content__enter` block:
     ```tsx
     <div className="s-content__progress" role="progressbar" aria-label={strings.content.progressLabel}
       aria-valuemin={0} aria-valuemax={Math.floor(progress.duration)} aria-valuenow={Math.floor(progress.current)}>
       <span className="s-content__progress-line"><span className="s-content__progress-fill" style={{ width: `${shown.fraction * 100}%` }} /></span>
       <span className="s-content__progress-time">{shown.text}</span>
     </div>
     ```
  4. `strings.ts` → `content`: add `progressLabel: 'Oynatma süresi',` (copy exactly).
- **Don't:** add seeking, dragging or any touch on the line; send the time to the phone or the server; add an interval timer (the media events are enough); add CSS beyond what already exists (Claude styles `.s-content__progress*` in 2.4w); change the play/pause logic.
- **Release note:** `Sürüm notu: Ses ve video oynarken tahtada ne kadarının geçtiği ve toplam süresi görünüyor.`
- **Acceptance:** `contentModel.test.ts` gains `media progress`: `mediaProgress(0, 0)` → `null`; `mediaProgress(5, NaN)` → `null`; `mediaProgress(65.4, 200)` → `{ fraction: 0.327, text: '1:05 / 3:20' }`; `mediaProgress(250, 200)` → fraction 1, text `'3:20 / 3:20'`; `mediaProgress(-3, 60)` → fraction 0, `'0:00 / 1:00'`. Stage tests, typecheck, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)` (looks come in `[C] 2.4w`).
- **Kanıt:** 2026-11-06: new media progress test failed first; content model 7/7 and stage 57/57 passed, typecheck passed, full gate `Hepsi geçti.` (`EXIT:0`). `[~]` Visual review pending (Claude, 2.4w); no physical board checked.

### Audit 2026-12-06-01 — D106: the board shell passes Linux Clippy again, and `cookie` moves to 0.18.3
- **Why:** CI has been red since run 45460591980 (M2, 2026-11-24): the ubuntu `gate` job's `cargo clippy (apps/sahne)` stops on 26 pedantic findings in the `cfg(unix)` half of the shell, which Windows never compiles (P-38; M2 decision 3 left them to this card). Every later push failed on the same 26, so no release has shipped since and CONTINUE PROTOCOL step 3 blocks the queue. Dependabot alert #14 (GHSA-8wcq-xq25-7fhm, medium: private cookie nonces can repeat in processes that fork; fixed in `cookie` 0.18.3) names `apps/sahne/src-tauri/Cargo.lock`, which locks `cookie` 0.18.2 through `tauri` 2.12.4, `tauri-runtime` 2.12.2 and `wry` 0.57.0; the shell does not fork with private cookies, but the patched release costs one lock line, and this card ships the crate anyway.
- **Take it now:** this card is the repair of the red baseline (P-38): take it even though the start-of-message CI is `EXIT:1`; no `B<n>` card and no proposal for that failure.
- **Read:** `apps/sahne/src-tauri/src/fullscreen.rs` (lines 41–130), `apps/sahne/src-tauri/src/ipc.rs` (whole file), `apps/sahne/src-tauri/src/link.rs` line 7 (the existing `#[expect]` for Tauri commands), AGENTS.md rows "Long commands" and "GitHub CI of a push".
- **Files (only these):** `apps/sahne/src-tauri/src/fullscreen.rs`, `apps/sahne/src-tauri/src/ipc.rs`, `apps/sahne/src-tauri/Cargo.lock` (decision 5 only), `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **The 26 findings (run 45460591980; line numbers match HEAD a149816):** `fullscreen.rs` 71:13 `collapsible_if`; 126:16 `map_unwrap_or` and 126:36 `redundant_closure_for_method_calls`. `ipc.rs`: `redundant_closure_for_method_calls` at 45, 65, 86, 89, 120, 199, 202, 207, 210, 225, 246 (all `.unwrap_or_else(|e| e.into_inner())` on a `lock()`); `collapsible_if` at 50, 77, 121, 122; `needless_pass_by_value` at 114 (`LabState::send`, `value`), 130 (`LabState::result`, `data`), 222 (`lab_result`: `app`, `id`, `error`) and 239 (`lab_console`: `app`, `level`, `msg`).
- **Decisions (method; exact where it is the decision):**
  1. **Poisoned locks:** every `.unwrap_or_else(|e| e.into_inner())` in `ipc.rs` becomes `.unwrap_or_else(PoisonError::into_inner)`, with one new line `#[cfg(unix)] use std::sync::PoisonError;` at file level, directly after the blank line that follows the inner attribute on line 5 and before the doc comment of `EVT_IPC_IN` (the file has no file-level `use` yet; an inner attribute must stay first; the `cfg` keeps Windows free of an `unused_imports` warning; the module-level `expect(dead_code)` at line 5 does not cover imports). Grep the file afterwards: no `|e| e.into_inner()` remains.
  2. **Nested `if`:** merge each flagged pair into one `if` with a let chain (`if let Some(x) = a && cond {`; edition 2024, stable since Rust 1.88, the crate is on 1.100): `fullscreen.rs:71` with its inner `if`, `ipc.rs:50`, `ipc.rs:77`, and `ipc.rs:121`–`122` with everything nested inside them into one condition. Clippy flags only an inner `if` that is the outer block's sole statement and has no `else`, so the body moves unchanged; keep the conditions in their current order (the left one is evaluated first, as today).
  3. **`fullscreen.rs:126`:** `Ok(reply.value32().map(|v| v.collect()).unwrap_or_default())` becomes `Ok(reply.value32().map_or_default(Iterator::collect))`, the form Clippy 1.100 itself suggests in the log (Clippy suggests it only when the crate's `rust-version` has it; an absent value still gives an empty `Vec`). If the Windows build answers `E0658` (unstable library feature) for it, write `Ok(reply.value32().into_iter().flatten().collect())` instead, which trips none of the four lints.
  4. **By-value parameters:** `LabState::send` takes `value: &serde_json::Value` and `LabState::result` takes `data: &serde_json::Value`. Inside them, drop the `&` where the body borrowed the parameter (`&value` → `value`), and `result` hands `send` a reference to the value it builds (`self.send(&json!({…}))`). Every caller passes a reference: `send` at `ipc.rs` lines 131, 176 and 256; `result` at lines 162, 173, 181, 187, 203, 211, 214 and 228 (a `json!(…)` argument becomes `&json!(…)`, a `Value::Null` becomes `&serde_json::Value::Null`, a variable `v` becomes `&v`). No test calls either function. The Tauri commands `lab_result` (line 222) and `lab_console` (line 239) keep their signatures (Tauri extracts command arguments by value) and get exactly the attribute used at `link.rs:7`, placed as there, above `#[tauri::command]`: the order is `#[cfg(unix)]`, then `#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]`, then `#[tauri::command]`. Both functions are `cfg(unix)`, so Windows never sees an unfulfilled expectation.
  5. **`cookie`:** `cargo update -p cookie --precise 0.18.3 --manifest-path apps/sahne/src-tauri/Cargo.toml` (needs the network; 0.18.3 is inside the `0.18` requirement of all three parents). `Cargo.lock`'s diff is exactly three lines (P-39, measured by Claude on 2026-12-14 at HEAD a3b14f7): the `cookie` entry's `version` `"0.18.2"` → `"0.18.3"` and its `checksum` `1a373e36…` → `d55f2d6c30eeec7d5c6f98bd4395d4abb1895629eab97ee6522d340623615f8a`, and in `cssparser-macros` 0.7.1's `dependencies` `"syn 3.0.9",` → `"syn 2.0.119",` (its requirement is `syn >=2,<4`; both versions stay in the lock for other crates, no crate is added or removed). Any other changed line means the command was wrong: revert `Cargo.lock` with the "Revert partial work" row and write a proposal.
  6. **Self-review before the commit, because Windows does not compile this code:** read your diff of the `cfg(unix)` items once more for exactly the four lint shapes above plus `needless_borrow` (a `&` added in front of something that is already a reference) and an unused `PoisonError` import.
- **Don't:** use `#[allow]`, a crate-level or module-level `expect`/`allow`, or a `clippy.toml`; change the Clippy command, the lint table in `Cargo.toml` or CI; change any behaviour, message text, lock order or the Windows stubs; run `cargo update` without `-p cookie --precise 0.18.3`.
- **Release note:** none (no visible change; `apps/sahne/src-tauri` ships in the board package, so CI releases it under D64).
- **Context7:** gerekmiyor (verified by Claude: the 26 diagnostics and lint names from run 45460591980's log; let chains stable in Rust 1.88 for edition 2024, https://blog.rust-lang.org/2025/06/26/Rust-1.88.0/; `std::sync::PoisonError::into_inner` is the repository's existing recovery, only written as a path; `Option::map_or_default` is the help line of the 126:16 finding; GHSA-8wcq-xq25-7fhm fixed in 0.18.3, the three parents' `cookie = "0.18"` requirement read in the local cargo registry).
- **Acceptance:** Windows `cargo clippy --all-targets --all-features --manifest-path apps/sahne/src-tauri/Cargo.toml -- -D warnings` exits 0 (log, row "Long commands"); full gate `node scripts/check.mjs` → `Hepsi geçti.` (row "Long commands"); push made to both remotes; then the CI of this push (row "GitHub CI of a push", `--require-step "Full gate (scripts/check.mjs)"`) ends `EXIT:0`; this is the card's real Linux check. If that CI still fails on Clippy findings in `fullscreen.rs` or `ipc.rs`, the card is still `[x]`; the next message's `B<n>` repair fixes them by decisions 1–4 (that is allowed by this card); any other failure is a proposal.
- **Kanıt:** 2026-12-14 — P-39-approved three-line lockfile diff, Windows Clippy EXIT:0, modern-tara zero findings, full gate `Hepsi geçti.` (EXIT:0). Ubuntu CI verifies the Unix-only code after push.

### Audit 2026-12-06-01 — D107: `ws` 8.23.1 through the newest wrangler
- **Why:** Dependabot alert #15 (GHSA-37g9-w4hg-h9qr, high: a peer that floods Ping frames while the receiver has stopped reading makes the automatic Pong replies grow until memory runs out; fixed in `ws` 8.23.0) names `pnpm-lock.yaml`, which locks `ws` 8.21.0 only through `infra/edge-forwarder` → `wrangler` 4.151.1 → `miniflare` 5.20261012.1-beta, which pins `"ws": "8.21.0"` exactly. Development tooling only, not in the phone app or the board. The newest `wrangler`, 4.171.0, depends on `miniflare` 5.20261201.0-beta, which pins `ws` 8.23.1, so moving the parent fixes it without an override (D19's overrides are for packages whose parent has no fixed release).
- **Read:** `infra/edge-forwarder/package.json`, `pnpm-workspace.yaml` (`allowBuilds`, `overrides`), AGENTS.md row "Long commands".
- **Files (only these):** `infra/edge-forwarder/package.json`, `pnpm-lock.yaml`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. `infra/edge-forwarder/package.json`: `"wrangler": "^4.171.0"`.
  2. `pnpm install` at the repository root (it rewrites `pnpm-lock.yaml`; row "Long commands" when it runs longer than 110 s).
  3. Check the lock with `talvora_search_text` for `ws@8.` in `pnpm-lock.yaml`: every hit is 8.23.0 or newer and none is 8.21.0. `wrangler` 4.171.0 still lists `esbuild` and `workerd` as its build-script packages, which `allowBuilds` already names; `sharp` 0.35.5 is already in the lock today. If `pnpm install` asks to approve another build script, or refuses a version for its age (`wrangler` 4.171.0 was published 2026-12-03), stop with a proposal quoting it.
- **Don't:** add a `ws` override; change `pnpm-workspace.yaml`; run `wrangler deploy` or any command that reaches Cloudflare; update other packages (`pnpm update` without a filter).
- **Release note:** none (`infra/edge-forwarder` is tooling; no product path, no release, D64).
- **Context7:** gerekmiyor (verified by Claude in the npm registry on 2026-12-06: `wrangler` 4.171.0 depends on `miniflare` 5.20261201.0-beta, engines `node >=22.12.0`; that `miniflare` depends on `ws` 8.23.1; advisory GHSA-37g9-w4hg-h9qr, first patched 8.23.0).
- **Acceptance:** decision 3's search; `pnpm --filter @tahtapilot/edge-forwarder typecheck` green; full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0` (row "GitHub CI of a push"). Claude, next audit: Dependabot alerts #14 and #15 show as fixed.
- **Kanıt:** 2026-12-14 — pnpm install EXIT:0; Wrangler range resolves to 4.173.1, Miniflare 5.20261208.1, ws 8.23.1. No 8.21.0 remains. Edge-forwarder typecheck EXIT:0, modern-tara zero findings, full gate `Hepsi geçti.` (EXIT:0); pushed CI verifies delivery.

### Audit 2026-12-06-02 — D108: CI scans with modern-tara 0.8.0
- **Done by Claude (2026-12-09):** shipped as a Claude item at v0.9.1 instead (`uses: bingoweb/modern-tara@e61d11184f2fa0f916b7f56e1d8f087cad6a1f16 # v0.9.1`, the commit of tag v0.9.1; only five modern-tara releases stay published, so v0.7.0 would disappear with the next one). M4's measurements were rechecked with 0.9.1: still one `high` `||` finding (`send/Send.tsx:82`) and the vendor prefix `low`. The agent does not take this card.
- **Why:** modern-tara 0.7.1 (released 2026-12-06) rates `@typescript-eslint/prefer-nullish-coalescing` `high` only where `??` keeps the behaviour (P-36); M4–M6 now rely on that instead of waivers. 0.8.0 (released the same day, after this card was written) keeps that and the `scan` behaviour unchanged and only adds the `hook` command; it is the binary installed on this PC now. CI's changed-line step must run the same release as the local binary those cards scan with.
- **Read:** `.github/workflows/ci.yml`, step "Modern constructs on changed lines"; AGENTS.md rows "Long commands" and "GitHub CI of a push".
- **Files (only these):** `.github/workflows/ci.yml`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. That step's `uses:` line becomes exactly `        uses: bingoweb/modern-tara@45514408d5e37dfd3d4b45d726852fee2b983cc6 # v0.8.0` (eight spaces, as today; the commit of tag v0.8.0). No `with:` block and no `version:` input: a `version:` input switches off the action's check that the release was built from this commit.
- **Don't:** change any other step, any other action pin or the step's name.
- **Release note:** none (CI only).
- **Context7:** gerekmiyor (verified by Claude on 2026-12-06: GitHub release v0.8.0 of `bingoweb/modern-tara` holds `modern-tara-x86_64-pc-windows-msvc.zip`, `modern-tara-x86_64-unknown-linux-gnu.zip` and `SHA256SUMS`, built by its release workflow (run 47685824115, success) from tag commit `45514408d5e37dfd3d4b45d726852fee2b983cc6`).
- **Acceptance:** full gate `node scripts/check.mjs` → `Hepsi geçti.` (row "Long commands"); push to both remotes; the CI of this push (row "GitHub CI of a push", with `--require-step "Modern constructs on changed lines"` added next to the row's own `--require-step`) ends `EXIT:0`.

### Audit 2026-12-14-01 — D109: field failures say why, the lab reads the board's journal, and the server counts a board's open polls
- **Why (field run, Claude, 2026-12-14, classroom board 063a03a2 on 0.221):** from 11:03 to 11:17 and again from 11:19 to 11:24 (TRT) the board kept polling (`lastSeenAt` advanced, the server marked every lab command `delivered`, three of them three times until `expired`), yet it answered no lab command, applied no intent and sent no self-test report; at 11:17:02 the daemon started again (`uptimeS` 78 at 11:18:20; the unit has `Restart=on-failure`, so the previous process ended with a failure), and from then on the same commands worked. Nothing can say why: the lab `logs` ring is in memory and starts empty with each process, the board's warnings are bare (`{"msg":"long-poll failed"}` at 11:27:00, 11:27:59, 11:29:32, 11:30:45, `shell output send failed` at 11:29:32, with no cause), a failed result or shot upload logs nothing, and the server cannot show whether a second process polled with the same identity. `tp-lab` printed `lab request failed` for a command the board never answered, which reads like a broken server. This card gives the next field run the evidence; it changes no behaviour.
- **Read:** `internal/board/link.go` (`receive`, `send`), `internal/board/transport.go` (`Receive`, `Send`, `failed`, the `ErrPollStatus` uses), `internal/board/lab.go` (`execute`, `sendResult`, `executeShell`), `internal/board/report.go`, `internal/board/daemon.go` lines 160–200 and 270–285, `internal/server/poll.go` (`handlePoll`), `internal/server/lab_api.go` (`validLabArgs`, `handleLabBoards`), `cmd/tp-lab/main.go` (`request`, `awaitCommand`, the `boards` and `logs` verbs), `tools/lab/README.md`, `packaging/debian/tahtapilotd.service`, `packaging/debian/smoke.sh` lines 55–110, ADR 0014.
- **Files (only these):** `internal/board/failure.go` (new), `internal/board/failure_test.go` (new), `internal/board/link.go`, `internal/board/transport.go`, `internal/board/report.go`, `internal/board/lab.go`, `internal/board/lab_linux.go`, `internal/board/lab_other.go`, `internal/board/lab_test.go`, `internal/board/daemon.go`, `internal/server/server.go`, `internal/server/poll.go`, `internal/server/lab_api.go`, `internal/server/lab_api_test.go`, `cmd/tp-lab/main.go`, `cmd/tp-lab/main_test.go`, `tools/lab/README.md`, `packaging/debian/tahtapilotd.service`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only). ADR 0014 already allows the fixed `journal` kind (Claude, this audit).
- **Decisions (method; exact where it is the decision):**
  1. **One reason vocabulary.** New `failureReason(err error) string` in `failure.go` returns exactly one of `timeout`, `canceled`, `signature`, `clock`, `dns`, `network`, `http_<code>` (for example `http_503`), `body`, `other`, checked in this order: `context.DeadlineExceeded` or a `net.Error` whose `Timeout()` is true → `timeout`; `context.Canceled` → `canceled`; `ErrServerSignature` → `signature`; `ErrClockAdjusted` → `clock`; `*net.DNSError` → `dns`; a `*statusError` (decision 2, `errors.As`) → `http_<code>`; any other `*net.OpError` or `*url.Error` → `network`; `errors.Is(err, ErrPollStatus)` or `errors.Is(err, errResponseBody)` → `body` (after the `statusError` check, every remaining `ErrPollStatus` of `Receive` and `Send` is a body or invalid-response failure: `transport.go` lines 285, 296, 314 and 409 today); everything else `other`. It never returns text from the error itself (no URL, nonce, host or body ever reaches a log). It is called only from the warnings of decision 3.
  2. **HTTP status as a type.** New `type statusError struct{ what error; code int; text string }`: `Error()` returns `text`, `Unwrap()` returns `what` (nil when there is none). The call site builds `text` so every message stays byte for byte: `Receive` (`transport.go:281`) and `Send` (`transport.go:405`) become `&statusError{what: ErrPollStatus, code: res.StatusCode, text: fmt.Sprintf("%v (HTTP %d)", ErrPollStatus, res.StatusCode)}`; `postLab` (`lab.go:548`) becomes `&statusError{code: res.StatusCode, text: fmt.Sprintf("lab post HTTP %d", res.StatusCode)}`; `Report` (`report.go:51`) likewise with `"selftest report HTTP %d"`. No other `HTTP %d` site changes (enroll, forget, invite, lease, pairing, material stay as they are). `errors.Is(err, ErrPollStatus)` stays true for `Receive` and `Send` (the existing tests pin it). New sentinel in `failure.go`: `var errResponseBody = errors.New("invalid response body")`; `postLab`'s `fmt.Errorf("lab post invalid response body")` (`lab.go:551`) becomes `fmt.Errorf("lab post %w", errResponseBody)` and `Report`'s `fmt.Errorf("selftest report invalid response")` (`report.go:55`) becomes `fmt.Errorf("selftest report %w", errResponseBody)` (the only two texts that change, by one word for `Report`; no test pins them, check with grep). The `ErrPollStatus` body failures of `Receive` and `Send` stay unchanged.
  3. **Log the reason.** `link.go`: `l.log.Warn("long-poll failed", "reason", failureReason(err))` and `l.log.Warn("shell output send failed", "reason", failureReason(err))` (`link.go:281` and `:312`). `lab.go`: `labService` gets a `log *slog.Logger` field, set in `daemon.go` next to `ring` (`daemon.go:166`); `labHandled` gets a `kind string` field set in `submit` from `cmd.Kind` when the task is created, and `sendHandled` calls `s.sendResult(task.answer, task.kind)`; when `sendResult` gives up after its last attempt it logs `Warn("lab result post failed", "kind", kind, "reason", failureReason(err))` once, and `executeShell` logs `Warn("lab shot upload failed", "part", part, "reason", …)` before returning `upload_failed`. A nil logger logs nothing (tests build `labService` without one).
  4. **`journal` lab kind (Linux only).** Board `execute` gains `case "journal"`: args `{"lines": n}`, 1 ≤ n ≤ 500 (server-checked as `logs`); the command is exactly `journalctl --unit=tahtapilotd.service --unit=tahtapilot-update.service --unit=tahtapilot-system-update.service --boot --no-pager --output=short-iso --lines=<n>`, no shell. `lab_linux.go` defines `func runJournal(ctx context.Context, lines int) ([]byte, error)`: it makes its own `context.WithTimeout(ctx, 10*time.Second)`, runs the command with `exec.CommandContext` and `Output()`, and when that timeout fired (`errors.Is(tctx.Err(), context.DeadlineExceeded)`) returns `context.DeadlineExceeded` instead of the `signal: killed` error. `lab_other.go` defines `var runJournal func(context.Context, int) ([]byte, error)` (nil). `labService` gets `journal func(context.Context, int) ([]byte, error)`, set as `journal: runJournal` in `daemon.go`. `execute` answers `labFail(id, "unsupported")` when `s.journal` is nil, `labFail(id, "journal_timeout")` when `errors.Is(err, context.DeadlineExceeded)`, `labFail(id, "journal_failed")` for any other error, else `labOK(id, {"lines": [...]})` with the output split on `\n`, empty last line dropped; if the JSON answer would exceed 48 KiB, drop lines from the start until it fits and add `"truncated": true`. Server `validLabArgs`: `case "logs", "journal": return intArg("lines", 1, 500)`. `tahtapilotd.service` gets one line `SupplementaryGroups=systemd-journal` directly after `Group=tahtapilot`, so the daemon user may read the system journal (the unit's other hardening stays; `ProtectSystem=strict` keeps `/var/log/journal` readable). `tp-lab`: verb `journal --lines N` (default 200), wired like `logs`; in `printCommand` (`main.go:462`) the `journal` kind decodes `lines` as `[]string` and prints each element without quotes (one line per entry); README gains it under "Komutlar" (`go run ./cmd/tp-lab --board 12345678 journal --lines 200`) with one Turkish sentence: "`journal`, tahta servisinin ve güncelleyicilerin bu açılıştaki sistem günlüğünü getirir; servis yeniden başlasa da önceki çalışmanın satırları buradadır."
  5. **Open polls on the server.** `Server` gets `polls map[string]int` guarded by the existing `fieldMu`, created in `New` next to `boardSeen` (`server.go:92`). In `handlePoll`, immediately after `board := authenticatedBoard(r)` (`poll.go:22`), increment the board's count and `defer` the decrement (delete the key at zero); when the count after the increment is above 1, `s.log.Warn("field board parallel polls", "board", board[:8], "n", n)`. `handleLabBoards` adds `"polls": <current count>` (an integer, 0 when absent) to each item. `tp-lab boards` prints it as ` polls=<n>` after `version=…`.
  6. **`tp-lab` names a board that does not answer.** In `awaitCommand`, when its context has expired (`errors.Is(ctx.Err(), context.DeadlineExceeded)` after a failed request; a Ctrl-C cancel keeps today's error), return `errors.New("board did not answer within 90 s")` instead of the request error; `request` keeps `lab request failed` for every other transport error.
- **Don't:** log an error's own text, a URL, a header or a body; change any retry count, delay, timeout or endpoint switching; add any other lab kind, journal unit or `journalctl` option; let `journal` take any argument but `lines`; change the poll protocol, its responses or the lab page.
- **Release note:** none (diagnostics only, nothing a teacher sees).
- **Context7:** gerekmiyor (Go standard library `errors.As`/`errors.Is`, `net.Error`, `*net.DNSError`, `exec.CommandContext` and `log/slog`, all already used in this repository; `journalctl` options as in `journalctl(1)` of systemd 252, the ETAP 23 version: `--unit`, `--boot`, `--no-pager`, `--output=short-iso`, `--lines`; `SupplementaryGroups=` in `systemd.exec(5)`).
- **Acceptance (red first for each):** `failure_test.go`: one table test with one row per code of decision 1 (wrapped and unwrapped where both occur) and a row proving that an error whose text contains `https://` and `?n=` still yields only the code. `lab_test.go`: a `labService` with a nil `journal` answers `unsupported`; a fake `journal` returning `context.DeadlineExceeded` answers `journal_timeout`; a fake returning 2000 long lines proves truncation sets `truncated` and keeps the last lines; a failed result post logs one `lab result post failed` with the command's `kind`. `lab_api_test.go`: a 501-line `journal` request is refused; two concurrent held polls for one board (set `PollHold` to 500 ms for this test, and give the two signed poll URIs different extra query parameters so the replay check does not reject the second) make `/v1/lab/boards` show `"polls":2` while both are held and `"polls":0` after both return. `main_test.go`: `awaitCommand` called with a parent context whose deadline is 50 ms, against a server that never answers, returns `board did not answer within 90 s`. Existing transport tests that check `ErrPollStatus` and the exact messages stay green unchanged. Board and server Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: `tp-lab journal` and the `reason`/`polls` fields on the classroom board.
- **Kanıt:** 2026-12-14 — Targeted red-to-green tests in board, server and tp-lab; 48 KiB journal cap and newest lines verified, two held polls counted then cleared, deadline message verified. Linux vet, modern-tara zero findings and full gate `Hepsi geçti.` (EXIT:0). [~] Physical board verification by Claude.

### Audit 2026-12-14-01 — D110: lab presses reach only the window that owns the target, and the content scenario waits for the video
- **Why (field run, Claude, 2026-12-14):** `tp-lab press handle.open` and `press handle.close` answered `not_found` within 3 s every time while the handle was on screen, so the ready `handle.json` scenario can never pass and no handle, QR, forget or confirmation check can run from home. Both webviews call `installLabBindings()` (`main.tsx`, after `createRoot`) and listen to `lab-press` with the global `listen`, so both receive the event the shell sends to `handle`; the stage has no handle element and answers `not_found` first, and `lab_result` keeps only the first answer (`ipc.rs`, `pending.remove`). `lab-reload` likewise reloads both webviews though the shell addresses the stage. Separately, `content.json` waits for `scene.kind == "content"` after sending the video, which is already true from the Word page, so its "video" shot showed page 2 of the Word file under "Dosya geliyor…" and never proved the video.
- **Read:** `apps/sahne/src/lab.ts`, `apps/sahne/src/lab.test.ts`, `apps/sahne/src/main.tsx` (last line), `apps/sahne/src/bridge.ts` (`windowRole`, `WindowLabel`), `apps/sahne/src-tauri/src/ipc.rs` lines 192–215 (destinations), `tools/lab/scenarios/content.json`, `cmd/tp-lab/run.go` (`until`, `deepAt`).
- **Files (only these):** `apps/sahne/src/lab.ts`, `apps/sahne/src/lab.test.ts`, `apps/sahne/src/main.tsx`, `tools/lab/scenarios/content.json`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (method; exact where it is the decision):**
  1. New exported `labTargetOwner(target: string): WindowLabel` in `lab.ts`: `'handle'` when the target starts with `handle.` or `confirm.` (the same rule as `ipc.rs` line 194), otherwise `'stage'`.
  2. `installLabBindings(role: WindowLabel)`: the `lab-press` listener returns at once, without `invoke`, when `labTargetOwner(target) !== role`; the `lab-reload` listener returns at once unless `role === 'stage'`. Console forwarding stays in both windows. `main.tsx`: `void installLabBindings(role)` (the `role` constant already there).
  3. `content.json`: the `until` step after the video `send` becomes `{"do": "until", "path": "scene.media", "equals": "video", "timeoutMs": 60000}`; after its `wait` (2000 ms) add `{"do": "intent", "type": "content.play", "args": {}}` and `{"do": "wait", "ms": 1500}` before the `shot` named `video`, so the shot shows the playing video with its progress line. Nothing else in the file changes.
- **Don't:** change `pressLabTarget`, the target list, `ipc.rs`, the event names or the Rust side; add a window-scoped listener API instead of the role check (one rule for both events, testable without Tauri).
- **Release note:** none (lab only).
- **Context7:** gerekmiyor (no new API; the fix is a role check around the existing listeners).
- **Acceptance (red first):** `lab.test.ts`: `labTargetOwner` for `handle.open`, `confirm.yes` → `handle`; `qr.close`, `content.close`, `approval.accept` → `stage`; and, with `listen` and `invoke` mocked through `vi.mock('@tauri-apps/api/event')` and `vi.mock('@tauri-apps/api/core')` (the `listen` mock returns `Promise.resolve(() => {})`; the test reads the `lab-press` and `lab-reload` callbacks from `listen`'s `mock.calls`; sahne tests run under Node, so call `vi.stubGlobal('window', { addEventListener: vi.fn(), removeEventListener: vi.fn() })` before `installLabBindings` and `vi.unstubAllGlobals()` after), a stage-role binding ignores a `handle.open` press (no `invoke`) and a handle-role binding ignores `lab-reload`. Sahne tests, TypeScript, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: `handle.json` and the corrected `content.json` on the classroom board after the release.
- **Kanıt:** 2026-12-14 — Seven new tests red then green; all 11 lab tests and sahne TypeScript passed. Modern-tara zero findings; full gate `Hepsi geçti.` (EXIT:0). [~] Physical classroom scenarios pending Claude.

### Audit 2026-12-14-01 — D111: the daemon status file retries a failed write at once
- **Why (finding 2026-11-24, read by Claude):** `TestStatusWritesImmediatelyOnUseChange` (`internal/board/status_test.go`) failed once on this Windows PC with `status did not change to inUse=true`. Cause, read from the code: the test polls the file with `os.ReadFile` every 5 ms; on Windows `os.Rename` inside `identity.WriteFileAtomic` fails while another handle has the target open, `runStatus` logs the failure and writes again only on the next 30-second tick or use change, and the test waits 2 s. On the Linux board the rename never fails this way, but a failed write must not leave the status stale for 30 s either (the updater reads `inUse` from it to pause system updates during phone control).
- **Read:** `internal/board/status.go` (`runStatus`, `WriteStatus`, `useTracker`), `internal/board/status_test.go`, `internal/identity/identity.go` (`WriteFileAtomic`).
- **Files (only these):** `internal/board/status.go`, `internal/board/status_test.go`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:** in `runStatus`, a failed `write()` arms one retry timer of `statusRetryDelay = 100 * time.Millisecond` (new unexported constant); the select gains that timer's channel, which calls `write()` again and re-arms on failure; any successful write stops a pending retry. Use one `*time.Timer` created stopped, `Reset` on failure, `Stop` on success. Log the failure only when the previous write succeeded, counting the state before the first write as succeeded (one warning per failure run, not every 100 ms). `WriteFileAtomic` and every other caller stay unchanged.
- **Don't:** change `WriteFileAtomic`, the 30-second interval, the file format or the test's 2-second deadline; add a Windows-only branch.
- **Release note:** none.
- **Context7:** gerekmiyor (`time.Timer` `Reset`/`Stop` as already used in this repository).
- **Acceptance (red first):** new test: `runStatus` calls the package variable `writeStatusFile = WriteStatus` (the only seam; the test swaps it and restores it with `t.Cleanup`), which fails the first two calls after a `Set(true)` and then succeeds: the file shows `inUse=true` within 1 s, and exactly one warning is logged (a `slog` handler writing into a buffer guarded by a `sync.Mutex`, since `runStatus` logs from its own goroutine). `go test -race -count=20 -run TestStatus ./internal/board` passes on this PC. Board Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`.
- **Kanıt:** 2026-12-14 — Retry test red then green; 20 Windows race repetitions passed, Linux vet and modern-tara zero findings, full gate `Hepsi geçti.` (EXIT:0).

### Audit 2026-12-14-01 — D112: the lab reads the field measurements, no SSH needed
- **Why (user, 2026-12-14: the classroom board stays on all the time):** Kapı 1 items 1, 2 and 5 need numbers from the classroom (breaks, ack p95, phone to control). The server already measures them (D52) but only writes them to its journal (`field ack` in `hub.go`, `field board gap` in `boardauth.go`, `field phone ready` / `field phone gap` in `controller.go`, `field selftest` in `report.go`); reading the journal needs SSH and a fresh permission each time, and on 2026-12-14 one permitted read covered only 8 minutes. The server keeps these events for 7 days and the lab serves a summary.
- **Read:** the five log sites above, `internal/server/store/` (`store.go`, `migrate.go`, `migrations/0004_lab.sql`), `internal/server/lab_api.go` (`handleLabBoards`, `labRoute` use in `server.go:131–137`), `cmd/tp-lab/main.go` (verbs, `printCommand`, `--json`), `tools/lab/README.md`.
- **Files (only these):** `internal/server/store/migrations/0005_field.sql` (new), `internal/server/field.go` (new), `internal/server/field_test.go` (new), `internal/server/hub.go`, `internal/server/boardauth.go`, `internal/server/controller.go`, `internal/server/report.go`, `internal/server/server.go`, `cmd/tp-lab/main.go`, `cmd/tp-lab/main_test.go`, `tools/lab/README.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Table.** `0005_field.sql`: `CREATE TABLE field_events (board_id TEXT NOT NULL, at INTEGER NOT NULL, kind TEXT NOT NULL, value INTEGER NOT NULL, detail TEXT NOT NULL DEFAULT '')` and `CREATE INDEX field_events_board_at ON field_events (board_id, at)`. `at` is Unix milliseconds; `kind` is one of `ack` (value ms, detail = intent type), `board_gap` (value seconds), `phone_ready` (value ms), `phone_gap` (value ms), `selftest` (value 1 passed / 0 failed, detail = the failed names joined by `,`).
  2. **Recording.** `field.go` has `func (s *Server) recordField(board, kind string, value int64, detail string)`; each of the five log sites calls it right after its existing log line, with the full board id (the log keeps `board[:8]`). A failed insert logs `Warn("field record failed")` once per minute at most and never fails the request. Rows older than 7 days are deleted at most once an hour, inside `recordField`.
  3. **Endpoint.** `GET /v1/lab/boards/{board}/field?hours=N` (N integer 1–168, default 24, anything else `400 {"error":"bad_hours"}`), registered in `server.go` with `s.labRoute("field", s.handleLabField)`. Body: `{"board","from","to","acks":{"count","p50","p95","max","byType":{"<type>":{"count","p95"}}},"boardGaps":{"count","longestS","last":[{"at","s"}]},"phoneReady":{"count","p50","p95","max"},"phoneGaps":{"count","p95","max"},"selftests":[{"at","ok","failed"}]}`; percentiles are nearest-rank over the window, 0 when there is no event; `boardGaps.last` holds the newest 50, `selftests` the newest 20; times are Unix ms.
  4. **`tp-lab field [--hours N]`.** Prints one Turkish block: `Onay: n adet, p50 x ms, p95 y ms, en çok z ms`, `Kopma: n kez, en uzun s sn`, `Telefon hazır: p95 y ms`, `Öz sınama: n kez, son: geçti|kaldı (<adlar>)`, then the last ten board gaps as `YYYY-MM-DD HH:MM TRT  s sn`; `--json` prints the raw body. README gains the command under "Komutlar" with one sentence: "`field`, sunucunun son saatlerde ölçtüğü onay sürelerini, kopmaları ve öz sınamaları özetler; Kapı 1 ölçümleri buradan okunur."
- **Don't:** remove or change any existing log line; store anything else (no intent args, no device names, no IPs); add the endpoint outside the lab token.
- **Release note:** none (server and lab only).
- **Context7:** gerekmiyor (SQLite through the repository's existing store; no new dependency).
- **Acceptance (red first):** `field_test.go` uses `labFixture` and `labCall` from `lab_api_test.go` (same package) and calls `recordField` on the returned `*Server` directly: recorded events come back in the endpoint with the right counts and nearest-rank p50/p95 (a table of 20 known values); `hours` 0, 169 and `x` give `bad_hours`; an event 8 days old is pruned; the endpoint needs the lab token. `main_test.go`: `field` prints the block above for a fake server answer. Existing migration tests stay green. Server Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: `tp-lab field` against the classroom board after the server update.
- **Kanıt:** 2026-12-14 — Field and CLI red-to-green tests, nearest-rank statistics, retention, token and migration checks passed. Linux vet and modern-tara zero findings; full gate `Hepsi geçti.` (EXIT:0). [~] Classroom field summary pending Claude.

### Audit 2026-12-14-01 — D113: lab scenarios repeat, time and judge, so Kapı 2 is measured from home
- **Why:** Kapı 2 item 1 asks for "a 5 MB PDF, a Word file, a PowerPoint file, a photo and a 20 MB MP4 … each opens on the board (PDF/image ≤ 10 s, Office ≤ 30 s, in at least 9 of 10 attempts)". The lab can send a file and wait for a state, but it cannot repeat, time or judge a step, the server and the board's vault would answer a repeated file from their caches, and there is no PDF or photo fixture (`tools/etap-spike/fixtures/content/` holds only docx, pptx, mp4, webm and mp3). The lab upload runs the phone's server-to-board path (`handleLabMaterial`), so this measures the school-network part; the phone's mobile-data leg stays a field observation.
- **Read:** `cmd/tp-lab/run.go` (steps, `until`, `deepAt`, report writing), `cmd/tp-lab/run_test.go`, `cmd/tp-lab/main.go` (`upload`), `internal/server/lab_api.go` `handleLabMaterial` (answers `{"materialId"}`), `tools/lab/scenarios/content.json`, `tools/lab/README.md`.
- **Files (only these):** `cmd/tp-lab/run.go`, `cmd/tp-lab/run_test.go`, `cmd/tp-lab/unique.go` (new), `cmd/tp-lab/unique_test.go` (new), `cmd/tp-lab/main.go`, `tools/lab/scenarios/kapi2.json` (new), `tools/lab/README.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **`repeat` step:** `{"do":"repeat","name":"<text>","times":N,"minPass":M,"steps":[…]}` with 1 ≤ M ≤ N ≤ 50; inner steps may not contain `repeat`. Each attempt runs the inner steps until one fails; an attempt passes when all inner steps pass. The block passes when at least M attempts pass; a failed block fails the scenario but later blocks still run (unlike plain steps, which stop the run).
  2. **`maxMs` on `until`:** optional; the step still waits up to `timeoutMs`, but passes only when it finished within `maxMs`.
  3. **`$sent`:** the run loop keeps a `runState { sent string }` and passes a pointer to `scenarioStep` (new parameter); `send` stores the `materialId` that `c.upload` returns; an `until` whose `equals` is the string `"$sent"` compares against it.
  4. **Unique and sized files (`unique.go`):** `send` gains optional `"unique": true` and `"padToBytes": N` (N ≤ 94371840, the server's `spoolFileMaxBytes`). With either, tp-lab writes a temporary copy (deleted after the send) whose bytes differ on every attempt (16 random bytes) and, with `padToBytes`, whose size is at least N, filled with random bytes so transport cannot compress it: `.mp4` → append one top-level `free` box; `.jpg` → insert `COM` segments (each ≤ 65 533 payload bytes) right after `SOI`; `.docx`/`.pptx` → rewrite the zip with every entry unchanged plus one stored entry `tp-unique.bin`; `.pdf` → insert comment lines (`%` + up to 1000 random hex characters + `\n`) immediately before the last `startxref` keyword, which moves no object or xref offset. Any other extension with these options is a scenario error.
  5. **Generated fixtures:** `send` accepts `"generate":"pdf"` or `"generate":"jpg"` instead of `file`. `pdf`: a one-page A4 PDF written by tp-lab (one page, Helvetica, the text `TahtaPilot Kapi 2 olcumu`, a correct xref table). `jpg`: a 1600 × 1200 JPEG (quality 85) of a colour gradient, encoded with `image/jpeg`. Both then go through decision 4.
  6. **Report:** each `repeat` block adds one row to a summary table at the top of `report.md`: name, passed/attempts, minPass, p50 and p95 of the timed `until` step's duration, result `geçti`/`kaldı`.
  7. **`kapi2.json`:** five blocks, `times` 10, `minPass` 9, each attempt = `send` (with `unique` and the size below) → `until` `scene.materialId` equals `"$sent"` → `intent content.close` → `wait` 2000. PDF: `generate pdf`, `padToBytes` 5242880, `until` `timeoutMs` 60000 `maxMs` 10000. Photo: `generate jpg`, `unique`, `maxMs` 10000. Word: `tools/etap-spike/fixtures/content/ornek.docx` (scenario `file` paths are relative to the repository root, as in `content.json`), `unique`, `timeoutMs` 90000 `maxMs` 30000. PowerPoint: `tools/etap-spike/fixtures/content/ornek.pptx`, same as Word. Video: `tools/etap-spike/fixtures/content/ornek-h264.mp4`, `padToBytes` 20971520, `timeoutMs` 180000, no `maxMs` (Kapı 2 sets no time for video).
- **Don't:** change how plain (non-repeat) steps behave; keep generated or padded files anywhere but the OS temp folder; commit large fixtures.
- **Release note:** none (lab tool only).
- **Context7:** gerekmiyor (Go standard library `archive/zip`, `image/jpeg`, `crypto/rand`; the MP4 `free` box and JPEG `COM` segment layouts are ISO/IEC 14496-12 §8.1.2 and ITU T.81 B.2.4.5).
- **Acceptance (red first):** `unique_test.go`: two unique copies of each type differ and still parse (`archive/zip` opens the docx copy and finds `word/document.xml`; `image/jpeg.Decode` reads the jpg copy; the mp4 copy ends with a valid `free` box and starts with the original bytes; the pdf copy still ends with `%%EOF` and its `startxref` value equals the original's); `padToBytes` reaches at least N; the generated PDF starts with `%PDF-` and has one `/Type /Page`. `run_test.go`: a `repeat` with 3 attempts and `minPass` 2 passes with one failing attempt and fails with two; `maxMs` fails a slow `until`; `$sent` matches; the summary row is written. tp-lab tests, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: `kapi2.json` on the classroom board, result into Kapı 2 item 1.

### Audit 2026-12-14-01 — D114: the always-on board reports its own health
- **Why:** the board now runs for days without a restart. Memory growth in the shell's WebKit processes, a filling vault or a leaking daemon would show only as a failure. The lab `info` answer reports the daemon's `uptimeS` and `diskFreeMB` but nothing about memory, the shell or the vault, so the morning check cannot see a slow trend.
- **Read:** `internal/board/lab.go` (`info` answer, around `diskFreeMB` at line 504), `internal/board/lab_linux.go`, `internal/board/lab_other.go`, `internal/board/material.go` (`vaultMaxBytes`, `sweepVault`), `cmd/tp-lab/main.go` (`info` printing).
- **Files (only these):** `internal/board/lab.go`, `internal/board/lab_linux.go`, `internal/board/lab_other.go`, `internal/board/health_linux_test.go` (new), `internal/board/lab_test.go`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:** the `info` answer gains `"health"`, filled only on Linux (on other systems the key is absent): `daemonRssMB` (own `/proc/self/status` `VmRSS`), `shellRssMB` (sum of `VmRSS` of every process of the same user whose `/proc/<pid>/comm` is `tahtapilot-sahn`, `WebKitWebProces` or `WebKitNetworkP` — `comm` is cut at 15 characters), `shellUptimeS` (age of the oldest `tahtapilot-sahn` process, from `/proc/<pid>/stat` field 22 and `/proc/uptime`), `vaultMB` and `vaultFiles` (regular files directly in the vault, `.part` excluded), `openFds` (entries in `/proc/self/fd`). All integers; a value that cannot be read is left out, never an error. The `/proc` readers take the `/proc` root as a parameter so tests use a fake tree.
- **Don't:** read anything outside `/proc` and the vault; add a dependency; change the other `info` fields.
- **Release note:** none.
- **Context7:** gerekmiyor (`/proc/[pid]/status`, `stat`, `comm` and `/proc/uptime` as in proc(5)).
- **Acceptance (red first):** `health_linux_test.go` builds a fake `/proc` tree (two `tahtapilot-sahn` processes, one `WebKitWebProces`, one other user's process) and checks every field; a missing `VmRSS` leaves only that field out. `lab_test.go`: on Windows `info` has no `health`. Board Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: `tp-lab info` on the classroom board; the morning check starts recording `health`.

### Audit 2026-12-14-01 — D115: the teacher can blank or freeze the board from the phone
- **Why (user, 2026-12-14, Faz 3 reopened):** to gather the class's attention or to prepare the next material privately, the teacher blanks the board or freezes the current picture while working on the phone. Plain markup now; Claude styles it in `[C] F3v`.
- **Read:** `docs/CONVENTIONS.md` "Sözleşme değişikliği sırası", `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/`, `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts` (`initialState`, `apply`, `lease.end`), `packages/core/src/engine.ts` (`restore`), `packages/core/src/restore.test.ts`, `packages/scenes/src/ScenePresenter.tsx`, `apps/kumanda/src/App.tsx` (`ToolsTab`, live tab), `apps/sahne/src/HandleWindow.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go` (`labIntentTypes`), `docs/PROTOCOL.md`.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-screen-blank.json` (new), `contracts/fixtures/valid/state-screen-freeze-snapshot.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/engine.ts`, `packages/core/src/screen.test.ts` (new), `packages/core/src/restore.test.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`, `apps/sahne/src/BoardOverlays.tsx` (new), `apps/sahne/src/BoardOverlays.test.tsx` (new), `apps/sahne/src/handleMenu.ts` (new), `apps/sahne/src/handleMenu.test.ts` (new), `apps/sahne/src/HandleWindow.tsx`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `apps/kumanda/src/lab/LabApp.tsx`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Intents** `screen.blank`, `screen.freeze`, `screen.show`, each with empty args, allowed from `controller` and `board` (not in `SYSTEM_ONLY` or `BOARD_ONLY`).
  2. **State:** `overlays.screen: { mode: 'blank' } | { mode: 'freeze'; scene: Scene } | null`, `null` in `initialState()`. `screen.blank` sets `{mode:'blank'}`; `screen.freeze` sets `{mode:'freeze', scene: <copy of state.scene, with playing false when it is content>}` (freezing while frozen keeps the first picture); `screen.show` sets `null`. Other intents leave `overlays.screen` unchanged, except `lease.end` and `system.controller` with `name: null` (the two ways the phone's control ends), which also set it `null`, so the board is never left dark without a phone.
  3. **Restore fills new overlays:** `SceneEngine.restore` sets `overlays` to `{ ...initialState().overlays, ...saved.overlays }`, so a snapshot persisted before this card restores with `screen: null`.
  4. **Board drawing:** while `blank`, `BoardOverlays` draws one full-screen `<div class="s-screen-blank" data-screen="blank">`, black, no text. While `freeze`, the board shows `overlays.screen.scene` instead of `state.scene` (see rule E); for a frozen content scene `ContentStage` gets a no-op `dispatch`, so its own page and play buttons do nothing until the screen is shown again; the corner timer note stays live.
  5. **Handle menu:** the item `strings.screen.show` (`data-lab="handle.screen-show"`) appears as the first menu item while `overlays.screen` is not null and sends `screen.show` (rule I).
  6. **Phone:** `ToolsTab` gets two buttons, `strings.screen.blank` and `strings.screen.freeze`; while a mode is on, its button becomes `strings.screen.show`. The live tab shows one line above the preview while the mode is on: `strings.screen.blankOn` or `strings.screen.freezeOn`. The phone preview keeps showing the live scene (rule E).
  7. **Strings (exact):** `screen: { blank: 'Karart', freeze: 'Dondur', show: 'Ekranı aç', blankOn: 'Tahta karartıldı.', freezeOn: 'Tahtadaki görüntü donduruldu. Hazırladıklarınız öğrencilere görünmüyor.' }`.
  8. Lab: add the three intents to `labIntentTypes`.
  9. **Shared rules A–J.** This card sets the rules below; D116–D122 follow them and only extend the lists they name.
     - **A. Type.** In `packages/protocol/src/state.ts` every new overlay is an optional key (`screen?: ScreenOverlay | null`), so the existing `overlays: { timer: null }` literals in tests still compile; `initialState()` sets each to `null`; readers use `state.overlays.screen ?? null`.
     - **B. Schema.** Each new overlay is an optional property of `overlays` in `state.schema.json`; `overlays.required` stays `["timer"]`, so older snapshots stay valid.
     - **C. Parsers.** Both `parseBoardState` copies (`apps/sahne/src/ipcLink.ts` and `apps/kumanda/src/link/CloudLink.ts`; today both call `onlyKeys(overlays, ['timer'])` and accept only the idle, attention and content scenes with a fixed key list) accept `timer` plus every overlay key shipped so far, each absent, `null` or exactly its shape; unknown keys stay rejected. Each later card that adds an overlay key, a scene kind or a scene field extends both copies and adds a case to `ipcLink.test.ts` and `cloudLink.test.ts`; without this the phone drops every snapshot and the board's `engine.restore` never sees the field.
     - **D. Window visibility.** `contentModel.ts` gets `hasBoardOverlay(state)`: true when any key of `state.overlays` other than `timer` and `ink` is non-null. `isVisible` (`StageWindow.tsx`) and `needsInput` (`contentModel.ts`) also return true when it is, so an overlay shows on an idle board. Being generic, later cards need not touch it.
     - **E. What the board shows.** `contentModel.ts` gets `displayedScene(state)`: `overlays.screen.scene` while frozen, else `state.scene`. `StageWindow` renders `displayedScene` (content through `ContentStage`, others through `ScenePresenter` as today) and its vault lookup effect follows `displayedScene`'s `materialId`, not the live one. The phone preview (`ScenePresenter mode="preview"`) always shows the live `state.scene` and never draws a board overlay; the phone shows its own status lines instead.
     - **F. Overlay layers.** `apps/sahne/src/BoardOverlays.tsx` (`BoardOverlays({ state, theme, now, dispatch })`) is rendered by `StageWindow` as the last child of `.s-stage` for every scene kind; every board overlay layer of D115–D120 lives there, never in `ScenePresenter`. Its tests render it with `renderToStaticMarkup`, like `ScenePresenter.test.tsx`.
     - **G. Fixtures.** The Go and TS fixture tests (`internal/protocol/fixtures_test.go`, `packages/protocol/src/fixtures.test.ts`) check only the envelope shape, not `args`, so new cards add only **valid** fixtures; argument rejections are tested in the reducer tests.
     - **H. Phone tools.** `ToolsTab` stays a hook-free function of its props (`tools.test.tsx` calls it as a function); any new local state (a choice list, a drawing pad, the camera view) lives in `App` and reaches `ToolsTab` as new props that `tools.test.tsx` passes. The first `send` argument of each new button is the intent type with `.` replaced by `-` (e.g. `send('screen-blank', 'screen.blank')`).
     - **I. Handle menu.** `apps/sahne/src/handleMenu.ts` exports the pure `extraHandleItems(state): { lab: string; label: string; type: IntentType; args: Record<string, unknown> }[]`; `HandleWindow` renders these items before its existing ones, with the same `h-item tp-arc-item` class and `nextStyle()`, and sends `type`/`args` on click. `handleMenu.test.ts` tests the list; later cards add their items there.
     - **J. Lab targets.** Every new `data-lab` target is added to `labTargets` in `internal/server/lab_api.go`, to the `targets` list in `apps/kumanda/src/lab/LabApp.tsx` **and to `LAB_TARGETS` in `apps/sahne/src/lab.ts`** (the shell answers `bad_target` for any target missing there; `labTargetOwner` presses `handle.`/`confirm.` targets in the handle window and all others in the stage), with a case in `apps/sahne/src/lab.test.ts` (here: `handle.screen-show`; amended by audit 2026-12-14-02, which found `handle.screen-show` missing from `LAB_TARGETS` on the classroom board and added it in `[C] D136`).
- **Don't:** style beyond plain markup (no colours but black, no animation); clear the overlay on content intents; let other `system.*` intents change it; draw a board overlay in the phone preview.
- **Release note:** `Telefondan tahtayı karartabilir ya da görüntüyü dondurabilirsiniz.`
- **Context7:** gerekmiyor (no new library).
- **Acceptance (red first):** `screen.test.ts`: success and rejection for each intent (args with a key → `bad_args`), freeze copies the scene with `playing:false`, a second freeze keeps the first picture, content intents under freeze change `scene` but not the frozen copy, `lease.end` and `system.controller {name:null}` clear it. `restore.test.ts`: a snapshot without `screen` restores with `screen: null`. `ipcLink.test.ts` and `cloudLink.test.ts`: a snapshot with each `screen` shape parses, an unknown overlay key is still rejected. `contentModel.test.ts`: `hasBoardOverlay`, `needsInput` with a blank screen on idle, `displayedScene` under freeze. `BoardOverlays.test.tsx`: blank element present only while blank. `handleMenu.test.ts`: the show item only while the overlay is on. `tools.test.tsx`: buttons send the intents and flip to "Ekranı aç". The new fixtures pass `pnpm check` (ajv) and the Go and TS fixture tests. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: blank, freeze and show on the classroom board through the lab.

### Audit 2026-12-14-01 — D116: recently sent files survive a page reload on the phone
- **Why (user, 2026-12-14, "Son gönderilenler"):** the phone's bag (`App.tsx` `useState<BagItem[]>`) lives only in memory: after the tab reloads or the phone locks for long, the list is gone, although the board keeps sent files for 7 days (`vaultRetention`) and `content.open` reopens them without an upload (`reopenFromBag`). The list is kept on the phone.
- **Read:** `apps/kumanda/src/send/bag.ts`, `apps/kumanda/src/send/RecentStrip.tsx`, `apps/kumanda/src/send/RecentStrip.test.tsx`, `apps/kumanda/src/send/upload.ts` (`UploadError` codes), `apps/kumanda/src/App.tsx` (bag state, `onReopen`), `apps/kumanda/src/link/BoardLink.ts` (`boardName`), `packages/theme/src/strings.ts` (`send`).
- **Files (only these):** `apps/kumanda/src/send/recentStore.ts` (new), `apps/kumanda/src/send/recentStore.test.ts` (new), `apps/kumanda/src/send/bag.ts`, `apps/kumanda/src/send/bag.test.ts`, `apps/kumanda/src/send/RecentStrip.tsx`, `apps/kumanda/src/send/RecentStrip.test.tsx`, `apps/kumanda/src/send/upload.ts`, `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/SendingSheet.tsx`, `apps/kumanda/src/App.tsx`, `packages/theme/src/strings.ts`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. `BagItem` becomes `Omit<PreparedFile, 'blob'> & { blob: Blob | null; materialId; displayName; sentAt }` (`null` = restored from storage); `Send.tsx` and `SendingSheet.tsx`, which also use `BagItem`, never read `blob` of a bag item without checking it. `reopenFromBag`: `content.open` first (unchanged); on `invalid_state` with a blob, upload again (unchanged); with `blob === null`, throw `new UploadError('expired')`. `uploadFile` still takes a `PreparedFile` and is only called with a non-null blob.
  2. `recentStore.ts`: `localStorage` key `tp.recent.v1`, a JSON array of at most 10 `{ materialId, displayName, media, ext, size, sha256, sentAt, boardName }` (no blob; 10 = the bag's own cap in `addBatchToBag`), newest first, entries older than 7 days dropped on every read and write; unreadable JSON counts as empty. `loadRecent(boardName: string, now: number): BagItem[]` returns the entries of that board name with `blob: null`; `saveRecent(items: readonly BagItem[], boardName: string, now: number)` merges by `materialId`.
  3. `App.tsx` loads the list once the link reports a board name and saves after every bag change; an item that answered `expired` is removed from the bag and from storage.
  4. `upload.ts`: `'expired'` joins the `UploadFailure` union; string `send.expired: 'Bu dosya tahtada artık yok. Telefondan yeniden seçip gönderin.'`.
- **Don't:** store file contents; key by anything that identifies the teacher; change the upload path.
- **Release note:** `Son gönderdiğiniz dosyalar sayfayı yenileseniz de listede kalır ve tek dokunuşla yeniden açılır.`
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `recentStore.test.ts`: round trip, 11th item drops the oldest, 8-day-old entry dropped, other board's entries hidden, broken JSON → empty. `bag.test.ts`: `blob: null` + `invalid_state` → `expired`. `RecentStrip.test.tsx`: restored item reopens through `content.open`; expired shows the string and the item disappears. Kumanda tests, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: in the phone demo at 320/390 px, reload and reopen.

### Audit 2026-12-14-01 — D117: a class list on the board and a fair picker
- **Why (user, 2026-12-14):** the teacher picks a student fairly from the phone; nobody is picked twice until everyone had a turn. Student names are personal data: they are typed on the board, stored only on the board and never leave it (no state, no daemon, no server, no phone). Plain markup now; look in `[C] F3v`.
- **Read:** the D115 read list, plus `apps/sahne/src/StageWindow.tsx` (engine, state rendering), `apps/sahne/src/main.tsx`, `packages/scenes/src/index.ts`.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-picker-pick.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/picker.test.ts` (new), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/classList.ts` (new), `apps/sahne/src/classList.test.ts` (new), `apps/sahne/src/ClassListEditor.tsx` (new), `apps/sahne/src/PickerOverlay.tsx` (new), `apps/sahne/src/PickerOverlay.test.tsx` (new), `apps/sahne/src/BoardOverlays.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/handleMenu.ts`, `apps/sahne/src/handleMenu.test.ts`, `apps/sahne/src-tauri/capabilities/default.json`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `apps/kumanda/src/lab/LabApp.tsx`, `apps/sahne/src/lab.ts`, `apps/sahne/src/lab.test.ts`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Intents:** `picker.open {}`, `picker.pick { seed: integer 0–4294967295 }`, `picker.undo {}`, `picker.close {}`, `classlist.edit {}` — all from `controller` and `board`. The phone draws the seed with `crypto.getRandomValues`; the reducer stays pure.
  2. **State:** `overlays.picker: { draws: number; seed: number; undos: number } | null` (optional in the schema, `null` initially). `picker.open` → `{draws:0, seed:0, undos:0}` if null; `picker.pick` → `draws+1`, `seed` from args (opens it if null); `picker.undo` → `undos+1`, rejected with `invalid_state` when the overlay is null or `draws <= undos` (nothing left to take back); `picker.close` → `null`. `classlist.edit` changes nothing in state (ack only) and is how the phone asks the board to open the editor.
  3. **Class list (`classList.ts`, stage only):** `localStorage` key `tp.classList.v1` = `{ names: string[], absentDay: 'YYYY-MM-DD', absent: number[], bag: number[], picked: number[], handledDraw: number, handledUndo: number }`. Names: trimmed, 1–40 characters, at most 60, duplicates allowed. `absent` resets when `absentDay` is not today (board local date). The bag holds the indices not yet picked among present students; when it is empty it refills with all present indices.
  4. **Picking (stage):** when `overlays.picker.draws` exceeds `handledDraw`, the stage removes `bag[seed % bag.length]` from the bag, pushes it to `picked`, stores `handledDraw = draws` and shows that name; when `undos` exceeds `handledUndo`, the last `picked` index goes back into the bag. Because handled counters are stored, a reload never picks again. With no present names, the overlay shows `strings.picker.empty` and a button to the editor.
  5. **Where it runs:** `classList.ts` holds the pure `applyPicker(list, picker) → { list, shown: string | null, remaining: number }` (decision 4) plus `loadClassList()`/`saveClassList()`. `StageWindow` calls `applyPicker` in an effect whenever `overlays.picker` changes, saves the returned list, and passes `{ shown, remaining, empty }` to `BoardOverlays`, which renders `PickerOverlay` (rule F) while `overlays.picker` is not null. `PickerOverlay` takes those values as props and reads no storage.
  6. **Overlay (`PickerOverlay.tsx`):** above the current scene, the picked name (or `strings.picker.ready` before the first pick), `strings.picker.remaining(n)`, and on the board itself two buttons `strings.picker.again` (sends `picker.pick` with a seed from `crypto.getRandomValues`, origin board) and `strings.picker.close`.
  7. **Editor (`ClassListEditor.tsx`):** a full-screen stage view opened when `StageWindow` accepts a `classlist.edit` intent (it watches the `engine.handle` result, ok and type) or by the handle item `strings.classList.open` (`data-lab="handle.classlist"`, always present, added to `extraHandleItems` per rule I, which sends `classlist.edit` with origin board): one name per line in a `<textarea>` (pasting many lines works), a list with a "Bugün yok" toggle per name, and `strings.classList.save` / `strings.classList.cancel`. The stage window has `"focus": false` in `tauri.conf.json`, so the editor calls `getCurrentWindow().setFocus()` when it opens (Pardus' on-screen keyboard appears for a focused text field); add `"core:window:allow-set-focus"` to `apps/sahne/src-tauri/capabilities/default.json` (the field-test capability already uses it).
  8. **Phone:** `ToolsTab` button `strings.picker.pick` sends `picker.pick` with a fresh seed; while the overlay is on, `strings.picker.close` and `strings.picker.undo`; one more button `strings.classList.edit` sends `classlist.edit`. The phone never shows a name: after a pick it shows `strings.picker.pickedOnBoard`.
  9. **Strings (exact):** `picker: { pick: 'Öğrenci seç', again: 'Bir daha', undo: 'Geri al', close: 'Kapat', ready: 'Kim seçilecek?', remaining: (n) => \`Sırası gelmeyen: ${n}\`, empty: 'Önce sınıf listesini girin.', pickedOnBoard: 'Seçilen öğrenci tahtada.' }`, `classList: { open: 'Sınıf listesi', edit: 'Sınıf listesini tahtada aç', save: 'Kaydet', cancel: 'Vazgeç', absent: 'Bugün yok', hint: 'Her satıra bir ad yazın. Adlar yalnız bu tahtada kalır.' }`.
  10. Lab: add `picker.open`, `picker.pick`, `picker.undo`, `picker.close`, `classlist.edit` to `labIntentTypes`; `handle.classlist` into the three lab target lists of rule J (`lab_api.go`, `LabApp.tsx`, `apps/sahne/src/lab.ts`); both state parsers accept `picker` (rule C).
- **Don't:** put a name, an index or the list size into `BoardState`, an IPC frame, a log line or a lab answer; send names to the daemon; add a file picker or USB import.
- **Release note:** `Sınıf listenizi tahtaya bir kez yazın; telefondan adil seçim yapın, kimse sırası gelmeden ikinci kez seçilmez.`
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `picker.test.ts`: every intent's success and rejection, undo limit, seed range. `classList.test.ts`: fair bag (60 picks over 20 present names hit each exactly 3 times), absent names never picked and reset next day, refill, reload does not repick (handled counters), undo returns the name. `PickerOverlay.test.tsx`: empty list text, remaining count. `handleMenu.test.ts` and `tools.test.tsx` for the new buttons; `ipcLink.test.ts`/`cloudLink.test.ts` accept a `picker` snapshot; a test asserts the serialized `BoardState` after picks contains none of the test names. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the classroom board through the lab with a test list, then the list is cleared.

### Audit 2026-12-14-01 — D118: teams and scores
- **Why (user, 2026-12-14):** the teacher splits the class into teams on the board and keeps score from the phone. Team names are colours from a fixed list, not student data, so they may live in state; the member lists use the D117 class list and stay on the board.
- **Read:** D117 (after it is done), `apps/sahne/src/classList.ts`, `apps/sahne/src/PickerOverlay.tsx`.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-teams-start.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/teams.test.ts` (new), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/classList.ts`, `apps/sahne/src/classList.test.ts`, `apps/sahne/src/TeamsOverlay.tsx` (new), `apps/sahne/src/TeamsOverlay.test.tsx` (new), `apps/sahne/src/BoardOverlays.tsx`, `apps/sahne/src/BoardOverlays.test.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Intents:** `teams.start { count: 2–6, seed: 0–4294967295 }`, `teams.score { team: 0–5, delta: -1 | 1 }`, `teams.show {}`, `teams.hide {}`, `teams.end {}` — from `controller` and `board`.
  2. **State:** `overlays.teams: { count: number; seed: number; scores: number[]; showMembers: boolean } | null` (optional in schema). `teams.start` replaces any running game with zero scores and `showMembers: true`; `teams.score` clamps the score to 0–999 and rejects a team ≥ count; `teams.show`/`hide` flip `showMembers`; `teams.end` → `null`.
  3. **Members (stage):** `classList.ts` gains `splitTeams(presentIndices, count, seed)`: a seeded Fisher–Yates shuffle (mulberry32 from the seed) dealt round-robin, so the same seed always gives the same teams after a reload. `StageWindow` computes the member names from `loadClassList()` and `splitTeams` whenever `overlays.teams` changes (absent names left out) and passes them to `BoardOverlays` as a prop; nothing else reads them.
  4. **Board:** while `showMembers`, `TeamsOverlay` shows the teams with their members full-screen; otherwise a score strip along the bottom edge of every scene with each team's colour name and score. Both are layers of `BoardOverlays` (rule F); the phone preview shows neither, the phone has its score rows.
  5. **Names (exact, in order):** `['Kırmızı', 'Mavi', 'Yeşil', 'Sarı', 'Mor', 'Turuncu']`, in `strings.teams.names`.
  6. **Phone:** `ToolsTab` `strings.teams.start` opens a choice of 2–6 (its open state is an `App` prop, rule H) and sends `teams.start` with a fresh seed; while running, one row per team with `−` and `+`, then `strings.teams.show`/`strings.teams.hide` and `strings.teams.end`.
  7. **Strings (exact):** `teams: { start: 'Takım kur', count: 'Kaç takım?', show: 'Takımları göster', hide: 'Takımları gizle', end: 'Oyunu bitir', names: ['Kırmızı', 'Mavi', 'Yeşil', 'Sarı', 'Mor', 'Turuncu'] }`.
  8. Lab: the five intents into `labIntentTypes`; both state parsers accept `teams` (rule C).
- **Don't:** put member names or counts per team into state; change D117's picking.
- **Release note:** `Sınıfı takımlara ayırıp puanları telefondan tutabilirsiniz.`
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `teams.test.ts` for every intent (success, rejection, clamp, team out of range). `classList.test.ts`: `splitTeams` is deterministic, sizes differ by at most one, absent names excluded. `TeamsOverlay.test.tsx` and `BoardOverlays.test.tsx`: members view and strip. `ipcLink.test.ts`/`cloudLink.test.ts`: a `teams` snapshot parses. `tools.test.tsx`: score buttons. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the classroom board through the lab.

### Audit 2026-12-14-01 — D119: the break bell covers the board with a break screen
- **Why (user, 2026-12-14, "Teneffüs ekranı örtsün"):** at the break bell the board shows a break screen over whatever is open, a playing video pauses, the screen counts down to the next lesson and lifts at the lesson bell; the content is still there. The school's bell times come later from the user; Claude writes them into the theme, and with no times the feature is off.
- **Read:** `packages/theme/src/theme.ts` (`ThemePack`, `parseTheme`, the `TODO(faz-3): bellSchedule`), `packages/theme/src/theme.test.ts`, `packages/theme/themes/sahin-sevin.json`, `packages/core/src/engine.ts` (`tick`, options), `packages/core/src/reduce.ts` (`settleTimer`), `apps/sahne/src/StageWindow.tsx` (engine construction line 49, tick), the D115 read list.
- **Files (only these):** `packages/theme/src/theme.ts`, `packages/theme/src/theme.test.ts`, `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-recess-dismiss.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/bells.ts` (new), `packages/core/src/bells.test.ts` (new), `packages/core/src/engine.ts`, `packages/core/src/engine.test.ts`, `packages/core/src/index.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/BoardOverlays.tsx`, `apps/sahne/src/BoardOverlays.test.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Theme:** `ThemePack.bellSchedule?: { start: string; end: string }[]` replaces the TODO; `parseTheme` accepts 0–12 lessons, `HH:MM` 00:00–23:59, each `start < end`, each lesson starting at or after the previous one's end; anything else is a theme error. The themes in `packages/theme/themes/` stay without the key (Claude adds the times as data).
  2. **Pure schedule (`bells.ts`):** `recessAt(now: number, schedule): { endsAt: number } | null` — `now` read as Turkey time (fixed UTC+03:00, no daylight saving), Monday–Friday only; a recess is any time from lesson *i*'s `end` up to lesson *i+1*'s `start`; `endsAt` is that start as epoch ms. Before the first lesson, after the last, on Saturday and Sunday: `null`.
  3. **State:** `overlays.recess: { endsAt: number; dismissed: boolean } | null` (optional in schema). `SceneEngine` options gain `bells?: { start: string; end: string }[]`; `tick(now)` applies `settleTimer` first, then `settleRecess(state, now, bells)` on its result, and commits once, so both changes leave as one patch: entering a recess (or a new one) sets `{endsAt, dismissed:false}` and sets `scene.playing` to `false` if the scene is playing content; leaving it sets `null`; no schedule → always `null`. Intent `recess.dismiss {}` (controller, board) sets `dismissed: true` (rejected `invalid_state` when there is no recess).
  4. **Board:** while a recess is not dismissed, `BoardOverlays` (rule F) draws a full-screen `<section class="s-recess" data-recess>` with `strings.recess.title` and `strings.recess.until(minutes)` (minutes rounded up from `endsAt - now`), above the scene and below nothing else; the content underneath stays mounted.
  5. **Phone:** while a recess is on, the live tab shows `strings.recess.phone(minutes)` and a button `strings.recess.dismiss`.
  6. **Strings (exact):** `recess: { title: 'Teneffüs', until: (m) => \`Derse ${m} dakika\`, phone: (m) => \`Teneffüs ekranı açık. Derse ${m} dakika.\`, dismiss: 'Teneffüs ekranını kaldır' }`.
  7. `StageWindow` passes `theme.bellSchedule` to the engine. Lab: `recess.dismiss` into `labIntentTypes`; both state parsers accept `recess` (rule C); `index.ts` re-exports `bells.ts`.
- **Don't:** ring a sound (the school has its own bell); close the content; use the board's time zone setting.
- **Release note:** none until the bell times are in (the feature is off); Claude writes it with the times.
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `bells.test.ts`: a fixed schedule against epochs for Monday 08:59/09:10/09:19 TRT, Saturday, before the first and after the last lesson. `engine.test.ts`: tick enters a recess and pauses a playing video, leaves it, dismiss keeps it hidden until the next recess, no schedule never sets it. `theme.test.ts`: invalid schedules rejected. `BoardOverlays.test.tsx`: recess section and countdown; `ipcLink.test.ts`/`cloudLink.test.ts`: a `recess` snapshot parses. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: with the school's times in the theme, the classroom board at a real break.

### Audit 2026-12-14-01 — D120: classroom sounds from the phone
- **Why (user, 2026-12-14, "Sınıf sesleri"):** a primary-school teacher rewards or calms the class with a short sound and animation on the board. This card carries the logic and a plain placeholder (the name shown for 2.5 s, no sound); Claude writes the sounds and animations in `[C] F3v` (Kalem).
- **Read:** the D115 read list.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-fx-play.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/fx.test.ts` (new), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/FxLayer.tsx` (new), `apps/sahne/src/FxLayer.test.tsx` (new), `apps/sahne/src/BoardOverlays.tsx`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Intent** `fx.play { name: 'alkis' | 'aferin' | 'sessiz' | 'tebrik' }` from `controller` and `board`.
  2. **State:** `overlays.fx: { name; n: number; at: number } | null` (optional in schema): each `fx.play` sets the name, `n + 1` and `at = ctx.now`.
  3. **Board (`apps/sahne/src/FxLayer.tsx`, a layer of `BoardOverlays`, rule F):** exports the pure `shouldPlayFx(prevN: number | null, n: number, at: number, now: number): boolean` — true when `n !== prevN` and `now - at < 5000` (a restore never replays an old sound); the component keeps `prevN` in a ref; the placeholder shows `strings.fx.names[name]` centred for 2500 ms. The component exposes one function per name (`playFx(name)`) that `[C] F3v` fills with sound and motion.
  4. **Phone:** a row of four buttons in `ToolsTab` with `strings.fx.names`.
  5. **Strings (exact):** `fx: { names: { alkis: 'Alkış', aferin: 'Aferin', sessiz: 'Sessiz olalım', tebrik: 'Tebrikler' } }`.
  6. Lab: `fx.play` into `labIntentTypes`; both state parsers accept `fx` (rule C).
- **Don't:** add audio files or a sound library; play anything in the phone preview.
- **Release note:** none (Claude's `[C] F3v` writes it with the sounds).
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `fx.test.ts` (success, unknown name rejected, counter), `FxLayer.test.tsx` (`shouldPlayFx`: plays on a new `n`, not on an old `at`, not twice for the same `n`), `ipcLink.test.ts`/`cloudLink.test.ts` (an `fx` snapshot parses), `tools.test.tsx`. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`.

### Audit 2026-12-14-01 — D121: document camera, live from the phone to the board (ADR 0017)
- **Why (user, 2026-12-14, "Belge kamerası"):** the teacher shows a notebook, a book or an experiment live on the board with the phone's camera. ADR 0017 fixes the path: a ticket from the phone's WebSocket, frames by `PUT`, the server keeps only the latest frame in memory, the board fetches it with a signed long-poll, writes it into the vault and the stage shows it like an image. Plain markup now; look in `[C] D121v`.
- **Read:** `docs/adr/0017-belge-kamerasi.md`, `internal/server/controller.go` (WebSocket messages `upload` → `upload-ticket`, lines 200–265, lease checks), `internal/server/spool.go` (tickets), `internal/server/server.go` (`handleUploadPut`, routes), `internal/server/poll.go` and `boardauth.go` (signed board requests), `internal/board/transport.go` (`Receive`, signing, `verifySignature`), `internal/board/material.go` (vault path), `internal/board/daemon.go`, `internal/board/ipc.go` (frames; `ipc.rs` forwards every daemon line to the stage, so no Rust change is needed), `apps/sahne/src/StageWindow.tsx` (IPC in/out, `sendToDaemon`), `apps/sahne/src/content/ContentStage.tsx` and `mediaUrl.ts` (image from `vault_lookup`), `apps/kumanda/src/link/BoardLink.ts`, `CloudLink.ts`, `DemoLink.ts`, `apps/kumanda/src/App.tsx`, the D115 read list.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-camera-start.json` (new), `contracts/fixtures/valid/state-camera-snapshot.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/camera.test.ts` (new), `packages/core/src/engine.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `internal/server/camera.go` (new), `internal/server/camera_test.go` (new), `internal/server/controller.go`, `internal/server/server.go`, `internal/board/camera.go` (new), `internal/board/camera_test.go` (new), `internal/board/daemon.go`, `internal/board/ipc.go`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/content/CameraStage.tsx` (new), `apps/sahne/src/content/CameraStage.test.tsx` (new), `packages/scenes/src/ScenePresenter.tsx`, `apps/kumanda/src/link/BoardLink.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/DemoLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/kumanda/src/camera/CameraView.tsx` (new), `apps/kumanda/src/camera/frames.ts` (new), `apps/kumanda/src/camera/frames.test.ts` (new), `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Protocol:** scene `{ kind: 'camera' }`; intents `camera.start {}` (scene → camera; from controller) and `camera.stop {}` (scene → idle when the scene is camera, else `invalid_state`; from controller and board). `content.open` and `scene.idle` replace the camera scene as any scene. `lease.end` and `system.controller {name:null}` turn a camera scene into idle (no phone, no frames), and `SceneEngine.restore` restores a saved camera scene as idle. Only `ctx.origin === 'controller'` may send `camera.start` (else `forbidden`); lab intents arrive as controller intents.
  2. **Server (`camera.go`):** WebSocket message `{"t":"camera"}` from the connection that holds the board's lease → `{"t":"camera-ticket","url":"/v1/camera/<token>"}` (token 32 random bytes, base64url); without the lease → `{"t":"camera-error","code":"no_lease"}`. `PUT /v1/camera/{token}`: `Content-Type: image/jpeg`, body ≤ 524288 bytes and starting with `FF D8`, else `415`/`413`; unknown or expired token `410`; ok → the board's latest frame and `seq + 1`, `204`. The WebSocket case sits in the `controllerRead` switch next to `upload` (`controllerUpload` is the pattern). A token expires when its device no longer holds the lease or after 60 s without a frame. Latest frames live in a `map[board]frame` under a mutex, nowhere else; a board's entry is dropped 60 s after its last frame.
  3. **Board fetch:** `GET /v1/board/camera?after=<seq>`, signed and verified exactly like the poll (`boardauth.go` middleware, the response signature over the body); the server holds it up to 25 s and answers `200` with the JPEG and header `X-TP-Camera-Seq`, or `204` when nothing newer came. `X-TP-Camera-Seq` is outside the response signature; the daemon uses it only to order frames and as the next `after`, and ignores a frame whose seq is not larger than the last one.
  4. **Daemon (`internal/board/camera.go`):** the fetch is a method `(l *LongPoll) FetchCamera(ctx context.Context, after int64) (jpeg []byte, seq int64, err error)` in `camera.go` (same package), built from `LongPoll`'s unexported endpoint, client, `ServerKey` and `Identity` with the same signing and `verifySignature` as the poll; its failures never touch the poll's failure count or endpoint fallback. `ipc.go` `Frame` gains the field `On *bool` with JSON tag `on,omitempty`. The loop runs only while the stage has said `{"t":"camera","on":true}` over IPC and stops on `{"t":"camera","on":false}` or IPC loss. Each frame → vault file `camera%016d.jpg` (the seq, 22-character id), atomically; then delete every other `camera*.jpg` but the previous one; then IPC `{"t":"camera-frame","seq":n}` to the stage. On stop, delete all `camera*.jpg`. Failures back off 1 s, 2 s, 4 s (max 4 s) and log `Warn("camera fetch failed", "reason", failureReason(err))` (D109) at most once a minute.
  5. **Stage:** `ipcLink.ts` `Inbound` gains `{ t: 'camera-frame'; seq: number }`, parsed by `parseInbound`; the outbound `{"t":"camera","on":…}` is built with `JSON.stringify` like `selftest-stage-result`. Both state parsers accept the `camera` scene kind (rule C). When `scene.kind` becomes `camera` send `{"t":"camera","on":true}`, when it leaves send `on:false`. `CameraStage.tsx` shows the newest frame full-screen with `object-fit: contain` (lookup `camera%016d` via `vault_lookup`, load through `loadMediaUrl`, release the previous blob URL after the new image has loaded); before the first frame `strings.camera.waiting`.
  6. **Phone (`CameraView.tsx`, `frames.ts`):** `ToolsTab` button `strings.camera.start` sends `camera.start`, asks the WebSocket for a ticket (`BoardLink.requestCamera(): Promise<{ url: string }>`; `DemoLink` returns a URL that accepts and drops), keeps the open camera view as `App` state passed to `ToolsTab` and `CameraView` (rule H), opens the rear camera with `getUserMedia({ video: { facingMode: 'environment' } })` and shows it full-screen with `strings.camera.stop`. `frames.ts` draws the video into a canvas with the long side at most 1280 px, `toBlob('image/jpeg', 0.7)`, and sends the next frame only after the previous `PUT` finished and at least 200 ms after the previous start; it accepts only ticket URLs matching `^/v1/camera/[A-Za-z0-9_-]{43}— D121: document camera, live from the phone to the board (ADR 0017)
- **Why (user, 2026-12-14, "Belge kamerası"):** the teacher shows a notebook, a book or an experiment live on the board with the phone's camera. ADR 0017 fixes the path: a ticket from the phone's WebSocket, frames by `PUT`, the server keeps only the latest frame in memory, the board fetches it with a signed long-poll, writes it into the vault and the stage shows it like an image. Plain markup now; look in `[C] D121v`.
- **Read:** `docs/adr/0017-belge-kamerasi.md`, `internal/server/controller.go` (WebSocket messages `upload` → `upload-ticket`, lines 200–265, lease checks), `internal/server/spool.go` (tickets), `internal/server/server.go` (`handleUploadPut`, routes), `internal/server/poll.go` and `boardauth.go` (signed board requests), `internal/board/transport.go` (`Receive`, signing, `verifySignature`), `internal/board/material.go` (vault path), `internal/board/daemon.go`, `internal/board/ipc.go` (frames; `ipc.rs` forwards every daemon line to the stage, so no Rust change is needed), `apps/sahne/src/StageWindow.tsx` (IPC in/out, `sendToDaemon`), `apps/sahne/src/content/ContentStage.tsx` and `mediaUrl.ts` (image from `vault_lookup`), `apps/kumanda/src/link/BoardLink.ts`, `CloudLink.ts`, `DemoLink.ts`, `apps/kumanda/src/App.tsx`, the D115 read list.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-camera-start.json` (new), `contracts/fixtures/valid/state-camera-snapshot.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/camera.test.ts` (new), `packages/core/src/engine.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `internal/server/camera.go` (new), `internal/server/camera_test.go` (new), `internal/server/controller.go`, `internal/server/server.go`, `internal/board/camera.go` (new), `internal/board/camera_test.go` (new), `internal/board/daemon.go`, `internal/board/ipc.go`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/content/CameraStage.tsx` (new), `apps/sahne/src/content/CameraStage.test.tsx` (new), `packages/scenes/src/ScenePresenter.tsx`, `apps/kumanda/src/link/BoardLink.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/DemoLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/kumanda/src/camera/CameraView.tsx` (new), `apps/kumanda/src/camera/frames.ts` (new), `apps/kumanda/src/camera/frames.test.ts` (new), `apps/kumanda/src/App.tsx`, `apps/kumanda/src/tools.test.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Protocol:** scene `{ kind: 'camera' }`; intents `camera.start {}` (scene → camera; from controller) and `camera.stop {}` (scene → idle when the scene is camera, else `invalid_state`; from controller and board). `content.open` and `scene.idle` replace the camera scene as any scene. `lease.end` and `system.controller {name:null}` turn a camera scene into idle (no phone, no frames), and `SceneEngine.restore` restores a saved camera scene as idle. Only `ctx.origin === 'controller'` may send `camera.start` (else `forbidden`); lab intents arrive as controller intents.
  2. **Server (`camera.go`):** WebSocket message `{"t":"camera"}` from the connection that holds the board's lease → `{"t":"camera-ticket","url":"/v1/camera/<token>"}` (token 32 random bytes, base64url); without the lease → `{"t":"camera-error","code":"no_lease"}`. `PUT /v1/camera/{token}`: `Content-Type: image/jpeg`, body ≤ 524288 bytes and starting with `FF D8`, else `415`/`413`; unknown or expired token `410`; ok → the board's latest frame and `seq + 1`, `204`. The WebSocket case sits in the `controllerRead` switch next to `upload` (`controllerUpload` is the pattern). A token expires when its device no longer holds the lease or after 60 s without a frame. Latest frames live in a `map[board]frame` under a mutex, nowhere else; a board's entry is dropped 60 s after its last frame.
  3. **Board fetch:** `GET /v1/board/camera?after=<seq>`, signed and verified exactly like the poll (`boardauth.go` middleware, the response signature over the body); the server holds it up to 25 s and answers `200` with the JPEG and header `X-TP-Camera-Seq`, or `204` when nothing newer came. `X-TP-Camera-Seq` is outside the response signature; the daemon uses it only to order frames and as the next `after`, and ignores a frame whose seq is not larger than the last one.
  4. **Daemon (`internal/board/camera.go`):** the fetch is a method `(l *LongPoll) FetchCamera(ctx context.Context, after int64) (jpeg []byte, seq int64, err error)` in `camera.go` (same package), built from `LongPoll`'s unexported endpoint, client, `ServerKey` and `Identity` with the same signing and `verifySignature` as the poll; its failures never touch the poll's failure count or endpoint fallback. `ipc.go` `Frame` gains the field `On *bool` with JSON tag `on,omitempty`. The loop runs only while the stage has said `{"t":"camera","on":true}` over IPC and stops on `{"t":"camera","on":false}` or IPC loss. Each frame → vault file `camera%016d.jpg` (the seq, 22-character id), atomically; then delete every other `camera*.jpg` but the previous one; then IPC `{"t":"camera-frame","seq":n}` to the stage. On stop, delete all `camera*.jpg`. Failures back off 1 s, 2 s, 4 s (max 4 s) and log `Warn("camera fetch failed", "reason", failureReason(err))` (D109) at most once a minute.
  5. **Stage:** `ipcLink.ts` `Inbound` gains `{ t: 'camera-frame'; seq: number }`, parsed by `parseInbound`; the outbound `{"t":"camera","on":…}` is built with `JSON.stringify` like `selftest-stage-result`. Both state parsers accept the `camera` scene kind (rule C). When `scene.kind` becomes `camera` send `{"t":"camera","on":true}`, when it leaves send `on:false`. `CameraStage.tsx` shows the newest frame full-screen with `object-fit: contain` (lookup `camera%016d` via `vault_lookup`, load through `loadMediaUrl`, release the previous blob URL after the new image has loaded); before the first frame `strings.camera.waiting`.
  6. **Phone (`CameraView.tsx`, `frames.ts`):** `ToolsTab` button `strings.camera.start` sends `camera.start`, asks the WebSocket for a ticket (`BoardLink.requestCamera(): Promise<{ url: string }>`; `DemoLink` returns a URL that accepts and drops), keeps the open camera view as `App` state passed to `ToolsTab` and `CameraView` (rule H), opens the rear camera with `getUserMedia({ video: { facingMode: 'environment' } })` and shows it full-screen with `strings.camera.stop`. `frames.ts` draws the video into a canvas with the long side at most 1280 px, `toBlob('image/jpeg', 0.7)`, and sends the next frame only after the previous `PUT` finished and at least 200 ms after the previous start;  (the same check `CloudLink` already does for `/v1/transfer/` tickets); `410` → ask a new ticket once, then stop with `strings.camera.lost`. Stop → `camera.stop`, release the camera tracks. Camera permission denied → `strings.camera.denied`.
  7. **Strings (exact):** `camera: { start: 'Belge kamerası', stop: 'Kamerayı kapat', waiting: 'Kamera görüntüsü bekleniyor…', denied: 'Kameraya izin verilmedi. Tarayıcı izin sorduğunda "İzin ver" deyin.', lost: 'Kamera bağlantısı koptu.' }`.
  8. Lab: `camera.start`, `camera.stop` into `labIntentTypes`.
- **Don't:** store a frame on disk on the server, log one, or put one into the database; send frames over the WebSocket or in an envelope; keep frames on the board after the camera stops; add a dependency.
- **Release note:** `Telefonun kamerasıyla defterinizi ya da kitabınızı tahtada canlı gösterebilirsiniz.`
- **Context7:** gerekmiyor for Go and the protocol; MDN for `getUserMedia` `facingMode` and `HTMLCanvasElement.toBlob` (record the two URLs in the log).
- **Acceptance (red first):** `camera.test.ts` (scene changes, rejections, `lease.end` and restore turn the camera scene idle); `ipcLink.test.ts` (`camera-frame`, camera scene snapshot); `cloudLink.test.ts` (ticket and camera scene); `camera_test.go` server (ticket only with the lease, 413/415/410, a held board GET returns the frame with its seq, 204 on timeout, expiry after 60 s with a fake clock, a frame never reaches the disk: the test runs with a read-only temp dir as working directory); `camera_test.go` board (writes the file, keeps two, deletes on stop, sends the IPC frame; fake server); `frames.test.ts` (size cap, pacing, 410 handling with fakes); `CameraStage.test.tsx` (waiting text, newest frame). Server and board Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: frame delay on the classroom board; `[~]` user: one try with a real phone.

### Audit 2026-12-14-01 — D122: drawing over the open page from the phone (ADR 0018)
- **Why (user, 2026-12-14, "İçerik üzerine çizim"):** the teacher marks the open PDF page or picture from the phone. ADR 0018: strokes travel as `ink.stroke` intents, state keeps only a count, the stage keeps the strokes in a layer, the phone's pad has the page's aspect ratio. Plain markup now; look in `[C] D121v`.
- **Read:** `docs/adr/0018-icerik-uzerine-cizim.md`, `packages/core/src/reduce.ts` (`content.pages`, `content.page`, `content.open`, `content.close`, `scene.idle`), `apps/sahne/src/content/ContentStage.tsx` (page box, `content.pages` sending), `apps/sahne/src/StageWindow.tsx` (`engine.handle` results), the D115 read list.
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-ink-stroke.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/ink.test.ts` (new), `packages/core/src/content.test.ts`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/InkLayer.tsx` (new), `apps/sahne/src/content/InkLayer.test.tsx` (new), `apps/sahne/src/StageWindow.tsx`, `apps/kumanda/src/ink/InkPad.tsx` (new), `apps/kumanda/src/ink/stroke.ts` (new), `apps/kumanda/src/ink/stroke.test.ts` (new), `apps/kumanda/src/App.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Intents:** `ink.stroke { points: number[]; color: 'red' | 'blue' | 'green' | 'black'; width: 1 | 2 | 3 }` — `points` a flat list `x0,y0,x1,y1,…`, 4–512 numbers, each an integer 0–1000 — and `ink.clear {}`; only `ctx.origin === 'controller'` (else `forbidden`). Allowed only when the scene is content with media `pdf` or `image`, else `invalid_state`.
  2. **State:** `overlays.ink: { strokes: number } | null` (optional in schema). `ink.stroke` → `strokes + 1`; `ink.clear` → `null`; `content.page` (a real page change), `content.open`, `content.close` and `scene.idle` also set it `null`.
  3. **Aspect:** `content.pages` gains optional `aspect` (page width / height × 1000, integer 100–10000), stored as `scene.aspect` on content scenes (optional in the schema and in `state.ts`; the `content.pages` case's `onlyKeys` gains `aspect`; both state parsers accept it, rule C); `ContentStage` sends it with the page count and again when the page's size changes.
  4. **Stage:** `StageWindow` keeps the strokes in a `useState` list: after `engine.handle` returns `ok` for an `ink.stroke`, in both its `dispatch` and `deliver` paths, it appends the intent's args; it empties the list when `overlays.ink` becomes `null`; `ContentStage` renders `InkLayer` with that list as a prop, an SVG absolutely positioned over the page box (viewBox `0 0 1000 1000`, `preserveAspectRatio="none"`), one polyline per stroke (stroke widths 4/8/14 in viewBox units, round caps and joins); the layer empties when `overlays.ink` becomes `null`.
  5. **Phone (`InkPad.tsx`, `stroke.ts`):** in the live tab, while a pdf/image content is open, a button `strings.ink.open` opens a full-screen pad with the page's aspect (`scene.aspect`, 1414 for A4 portrait when missing), colour and width choices, `strings.ink.clear` and `strings.ink.close`. Pointer events are collected; a stroke is sent when the finger lifts and, for a long stroke, every 500 ms as a separate stroke that starts where the last one ended; points are thinned so consecutive points are at least 4 units apart and a stroke never exceeds 256 points. The pad draws the phone's own strokes; it does not show the page.
  6. **Strings (exact):** `ink: { open: 'Sayfaya çiz', clear: 'Hepsini sil', close: 'Bitti', red: 'Kırmızı', blue: 'Mavi', green: 'Yeşil', black: 'Siyah' }`.
  7. Lab: `ink.stroke`, `ink.clear` into `labIntentTypes`.
- **Don't:** keep strokes in state, the daemon or the server; draw on video, audio or camera; save drawings.
- **Release note:** `Tahtada açık sayfanın üzerine telefondan çizip işaretleyebilirsiniz.`
- **Context7:** gerekmiyor (Pointer Events and SVG already used in the repository).
- **Acceptance (red first):** `ink.test.ts` (args limits, media rule, counter, the four clearing intents), `content.test.ts` (`aspect` accepted and range-checked), `InkLayer.test.tsx` (polyline per stroke, empty list draws nothing), `ipcLink.test.ts`/`cloudLink.test.ts` (`ink` overlay and `aspect` parse), `stroke.test.ts` (thinning, 256-point split, 500 ms chunking with a fake clock). Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: strokes on the classroom board through the lab.

### Audit 2026-12-14-01 — D123: the lab page manages each board's phones (Faz 4.3)
- **Why (Faz 4 started, user 2026-12-14):** before more teachers join, the developer must see which phones are paired to each board and remove a single lost or old phone without the board's "forget all phones". The lab page (token-protected) is the management screen; no student data is involved.
- **Read:** `internal/server/forget.go` (`handleForgetDevices`: revoke, lease end, closing sockets), `internal/server/lease.go` (`EndLease`, `enqueueController`), `internal/server/hub.go` (`forget`, `gone`), `internal/server/store/migrations/0001_init.sql` (`devices`), `internal/server/lab_api.go` (`handleLabBoards`), `apps/kumanda/src/lab/LabApp.tsx`, `apps/kumanda/src/lab/labApi.ts`, `apps/kumanda/src/lab/labApi.test.ts`.
- **Files (only these):** `internal/server/lab_devices.go` (new), `internal/server/lab_devices_test.go` (new), `internal/server/forget.go`, `internal/server/hub.go`, `internal/server/server.go`, `apps/kumanda/src/lab/labApi.ts`, `apps/kumanda/src/lab/labApi.test.ts`, `apps/kumanda/src/lab/LabApp.tsx`, `apps/kumanda/src/lab/DevicesPanel.tsx` (new), `apps/kumanda/src/lab/DevicesPanel.test.tsx` (new), `packages/theme/src/strings.ts`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. `GET /v1/lab/boards/{board}/devices` (`labRoute("devices", …)`): `{"devices":[{"id","name","approvedAt","revokedAt","holdsLease","lastSeenAt"}]}`, newest first, revoked ones included; `lastSeenAt` is the server's time now when the device holds the board's active controller socket (`controllerHub.active[board]`), else `controllerHub.gone[deviceID]` when present, else omitted.
  2. `DELETE /v1/lab/boards/{board}/devices/{device}` (`labRoute("revoke", …)`): sets `revoked_at` for that one device, ends its lease if it holds one and closes its open sockets — the same steps `handleForgetDevices` takes for all devices, moved into one shared function in `forget.go`, `revokeDevices(ctx, board, device string) (int64, error)` (`device == ""` = all; the pairings and invites cleanup stays only in the all-devices call; the transaction shape of today's forget stays). The lease ends with reason `'board'` as forget does today, then `enqueueController(ctx, board, map[string]any{"name": nil})` clears the board's badge. `hub.go` gains `forgetDevice(board, device string)`, which closes the board's active socket only when its `deviceID` matches. Unknown or already revoked → `404 {"error":"not_found"}`; ok → `204`.
  3. **Lab page:** under the selected board, `DevicesPanel` lists the phones (name, paired date, "bağlı" when it holds the lease, revoked ones greyed) with `strings.lab.revoke` on each active one and a confirm step (which device awaits confirmation is a prop from `LabApp`, so `DevicesPanel` renders purely) `strings.lab.revokeConfirm(name)` / `strings.lab.revokeYes` / `strings.lab.revokeNo`.
  4. **Strings (exact):** `lab.devices: 'Eşleşen telefonlar'`, `lab.revoke: 'Kaldır'`, `lab.revokeConfirm: (n) => \`${n} bu tahtadan kaldırılsın mı? Telefon yeniden eşleşmek için QR okutmalı.\``, `lab.revokeYes: 'Evet, kaldır'`, `lab.revokeNo: 'Vazgeç'`, `lab.connected: 'bağlı'`.
- **Don't:** change the board's own "forget all phones" behaviour or its texts; show public keys; allow anything without the lab token.
- **Release note:** none (developer page).
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `lab_devices_test.go`: list contents and order, revoke ends the lease and closes the socket (the existing forget tests' helpers), a revoked device can no longer open the WebSocket, 404s, token required; the existing forget tests stay green. `labApi.test.ts`, `DevicesPanel.test.tsx` (confirm step). Server Go race, Linux vet, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: lab page in the browser against the live server.

### Audit 2026-12-14-02 — D124: security releases of Go, Node, pnpm and Rust
- **Why (deep audit, user chose "Kuyruğun başına", 2026-12-14):** Go 1.27.5 (2026-12-08) fixes security issues in `encoding/json`, `mime`, `mime/multipart` and `net/http`; the server is internet-facing through the tunnel and uses `net/http` and `encoding/json` on every request. Node 26.15.0 (2026-12-07) is a security release. pnpm 12.29.0 (2026-12-10) and Rust 1.100.1 (2026-11-25, point release) are the newest stable. Facts measured by Claude on this machine: `node --version` v26.15.0, `rustc --version` 1.100.1, `pnpm --version` 12.21.0, `go version` go1.27.4 with `go env GOTOOLCHAIN` = `auto` (once `go.mod` says 1.27.5, `go` downloads and runs 1.27.5 by itself); Docker Hub has `node:26.15.0-bookworm-slim`; `actions/go-versions` lists 1.27.5.
- **Read:** `go.mod`, `package.json`, `.github/workflows/ci.yml` (lines 23 and 282), `packaging/debian/build.sh` (lines 2, 32, 60–62), `packaging/debian/README.md` (line 7), AGENTS.md row `Package manager`.
- **Files (only these):** `go.mod`, `package.json`, `.github/workflows/ci.yml`, `packaging/debian/build.sh`, `packaging/debian/README.md`, `AGENTS.md` (only the `Package manager` row of the CONTINUE PROTOCOL "Repository facts" table: Claude's decision, the one exception to EXECUTION MANDATE rule 11 and §6.15 for this card, as in M1), `pnpm-lock.yaml` (only as decision 6 allows), `docs/CONTEXT7.md` (only the Go standard library row's `go 1.27.4` → `go 1.27.5`), `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. `go.mod`: `go 1.27.5` (no `toolchain` line).
  2. `package.json`: `"engines": { "node": ">=26.15.0" }`, `"packageManager": "pnpm@12.29.0"`.
  3. `ci.yml`: `RUST_TOOLCHAIN: 1.100.1`; the release image `node:26.15.0-bookworm-slim@sha256:4a5807762790d6e489c993634938788d597859e636be4c5219f4f3690119ba2f` (tag plus the multi-arch index digest Claude read from Docker Hub on 2026-12-14; the actions are already SHA-pinned). Nothing else in the file changes (the Cargo cache key follows `RUST_TOOLCHAIN` by itself, so the first run after this push compiles cold).
  4. `build.sh`: the comment on line 2 names `node:26.15.0-bookworm-slim`; `export RUSTUP_TOOLCHAIN=1.100.1`; the pnpm check and install use `12.29.0`. The Go download (lines 47–51) is verified before `tar`: a variable `tp_go_sha256=174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91` (go.dev/dl's published SHA-256 of `go1.27.5.linux-amd64.tar.gz`, read by Claude 2026-12-14) next to the version, and `echo "$tp_go_sha256  /tmp/tahtapilot-go.tar.gz" | sha256sum -c -` (exit on mismatch through `set -e`); the variable sits on the line after `tp_go_version` with the comment `# SHA-256 of the go.dev/dl linux-amd64 archive; update together with go.mod`. The pnpm and rustup installers stay as they are (a later card). `packaging/debian/README.md` line 7 names the new image.
  5. AGENTS.md row: `Go 1.27.5 (\`go.mod\`), Rust 1.100.1, Node 26.15.0+, pnpm 12.29.0.`
  6. Locally: `pnpm self-update 12.29.0`, then `pnpm install` (not `--frozen-lockfile`: since M1 the lock records the package manager itself, `packageManagerDependencies` at `pnpm-lock.yaml:8-11` and the `@pnpm/exe.*` entries, so moving `packageManager` rewrites exactly that). The only allowed lock change is that block and those `@pnpm/exe.*` entries moving 12.21.0 → 12.29.0; any other lock diff → stop with a proposal quoting `git diff --stat pnpm-lock.yaml`. Then `pnpm install --frozen-lockfile` must pass. `go mod tidy` must change nothing; if it edits `go.mod` or `go.sum`, stop with a proposal quoting the diff.
- **Don't:** update Go modules, npm packages or crates (D128, D129, D131 do that); change `Cargo.toml`'s `rust-version`; touch other CI steps, actions or cache keys.
- **Release note:** `Sunucu ve tahta yazılımı güvenlik güncellemelerini aldı.` (`go.mod` is a product path, D64.)
- **Context7:** gerekmiyor (version pins only; the release facts above were measured by Claude).
- **Acceptance:** in the repository `go version` prints `go1.27.5`, `pnpm --version` `12.29.0`; `talvora_search_text` for `1.27.4`, `1.100.0`, `26.13.1` and `12.21.0` outside `docs/`, `var/` and `pnpm-lock.yaml` finds nothing; full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`, the signed release job included (the first Cargo build is cold; if the run is still going after 30 minutes, the usual `[~] CI pending` rule applies).

### Audit 2026-12-14-02 — D126: a blanked board opens with one tap, and a frozen board has no dead buttons
- **Why (field run through the lab, Claude, 2026-12-14, board 063a03a2 on 0.230; user chose "Ekrana dokununca açılsın"):** (1) while `screen.blank` is on, the stage window is only maximized, so the Pardus taskbar stays bright under the black layer, and the handle window disappears behind it: a teacher at the board has no way back without the phone (`press handle.open` answered `ok` but nothing showed). (2) While frozen, the board still draws its own controls: the attention scene's "Derse dön" button and `ContentStage`'s close, page and play buttons are visible but do nothing (`dispatch` is a no-op), and nothing offers "Ekranı aç". (3) `press handle.screen-show` answered `bad_target`: the shell's own list `LAB_TARGETS` (`apps/sahne/src/lab.ts`) never got the target; Claude fixes that in `[C] D136` before this card (rule J now names that list too).
- **Needs:** `[C] D136` ticked; otherwise mark `[?] D126 bekleniyor (D136)` and stop.
- **Read:** `apps/sahne/src/BoardOverlays.tsx`, `apps/sahne/src/StageWindow.tsx` (`isVisible`, the `applyStageWindow` call near line 341, `.s-stage__controls`), `apps/sahne/src/windowBehavior.ts`, `apps/sahne/src/HandleWindow.tsx` (`handleVisible` use), `apps/sahne/src/content/ContentStage.tsx` (`button`, `onPointerDown`), `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/lab.ts` (`LAB_TARGETS`, `labTargetOwner`), `apps/sahne/src-tauri/capabilities/default.json`, `apps/sahne/src-tauri/tauri.conf.json` (stage window: `maximized`, `alwaysOnTop`), `internal/server/lab_api.go` (`labTargets`), `apps/kumanda/src/lab/LabApp.tsx` (`targets`), the shared overlay rules A–J (heading `D115` in this file).
- **Files (only these):** `apps/sahne/src/BoardOverlays.tsx`, `apps/sahne/src/BoardOverlays.test.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/windowBehavior.ts`, `apps/sahne/src/windowBehavior.test.ts`, `apps/sahne/src/HandleWindow.tsx`, `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`, `apps/sahne/src/lab.ts`, `apps/sahne/src/lab.test.ts`, `apps/sahne/src-tauri/capabilities/default.json`, `internal/server/lab_api.go`, `internal/server/lab_api_test.go`, `apps/kumanda/src/lab/LabApp.tsx`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Tap to show.** `BoardOverlays` gets a `dispatch` prop (today it takes only `state`; `StageWindow` passes its `dispatch`). The blank layer keeps `class="s-screen-blank" data-screen="blank"` and adds `data-lab="stage.blank"` after `data-screen` (the existing test pins the first two). A pure `export function createShowOnce(dispatch: (type: 'screen.show') => void): () => void` in `BoardOverlays.tsx` returns a function that calls `dispatch('screen.show')` on its first call only; the component keeps one in a `useRef`, made new when the mode leaves `blank`, and calls it from both `onPointerDown` and `onClick` (the lab's `press` fires `element.click()`, `lab.ts:27`). No other gesture, no confirmation, no text on the layer.
  2. **Whole screen.** `windowBehavior.ts` gets `export async function applyStageFullscreen(win: { setFullscreen(on: boolean): Promise<void> }, on: boolean)`; `StageWindow` calls it inside the existing window effect (`StageWindow.tsx` around line 337–342) by chaining on the `applyStageWindow` promise: `void applyStageWindow(...).then(() => applyStageFullscreen(win, blank))` with `blank = state.overlays.screen?.mode === 'blank'` (true while blank, false when it ends). Add `"core:window:allow-set-fullscreen"` to `capabilities/default.json`. A failure of `setFullscreen` is caught and ignored (the black layer still covers the work area).
  3. **Handle away while blank.** `handleVisible` gets an optional `blank?: boolean` option (the four existing calls in `windowBehavior.test.ts` stay valid): `blank` true → `false` even when the menu is open. `HandleWindow` passes `state?.overlays.screen?.mode === 'blank'` and gets a new effect on that value that closes the menu when it turns true.
  4. **Frozen board controls.** `contentModel.ts` gets `isFrozen(state): boolean`. The inline controls block of `StageWindow` (`{needsInput(state) && (<div className="s-stage__controls">…` around line 391) moves unchanged into `export function StageControls({ state, dispatch })` in `BoardOverlays.tsx`, which `StageWindow` renders in its place. While frozen, `StageControls` renders only one button, `strings.screen.show`, `className="s-btn s-btn--primary"`, `data-lab="stage.screen-show"`, sending `screen.show` (the attention scene's "Derse dön" and every other control are not rendered). `contentButtons(media, playing)` in `contentModel.ts` gets a third parameter `frozen: boolean` and returns `[]` when it is true; `ContentStage` gets a `frozen: boolean` prop, passes it to `contentButtons` and ignores `onPointerDown` while frozen (no pan). The `dispatch={frozen ? () => {} : dispatch}` no-op stays as a second guard.
  5. **Lab targets (rule J):** `stage.blank` and `stage.screen-show` into `labTargets` (`lab_api.go`), `targets` (`LabApp.tsx`) and `LAB_TARGETS` (`lab.ts`); `labTargetOwner` sends both to the stage (default branch, no change needed; a test pins it).
- **Don't:** style anything (plain markup, `[C] F3v` styles it); change the reducer, the phone, the schemas or what `screen.show` does; add a timeout that lifts the blank by itself.
- **Release note:** `Karartılmış tahta, ekrana bir kez dokununca yeniden açılır; dondurulmuş görüntüde işlemeyen düğmeler gösterilmez.`
- **Context7:** `/websites/v2_tauri_app` (query: "Window setFullscreen JavaScript API and the core:window:allow-set-fullscreen permission") — first use of `setFullscreen` in this repository.
- **Acceptance (red first):** `BoardOverlays.test.tsx` (`renderToStaticMarkup`, as today): the blank layer carries `data-lab="stage.blank"`; `createShowOnce` called twice calls `dispatch('screen.show')` exactly once; `StageControls` under freeze renders only `stage.screen-show`, and without freeze renders today's buttons. `windowBehavior.test.ts`: `handleVisible({ blank: true, open: true, … })` is false; `applyStageFullscreen` passes `on` through and swallows a rejected promise. `contentModel.test.ts`: `isFrozen`; `contentButtons(…, true)` is `[]`. `lab.test.ts`: both targets owned by `stage` (D136's test keeps the three lists equal). `lab_api_test.go`: add `{"kind":"press","args":{"target":"stage.blank"}}` to the accepted list at line 117. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the classroom board through the lab, blank covers the taskbar, `press stage.blank` brings the screen back, freeze shows only "Ekranı aç".

### Audit 2026-12-14-02 — D125: field measurements never touch the database under a lock [x]
- **Why (deep audit):** D112's `recordField` (`internal/server/field.go`) runs a synchronous SQLite `INSERT` (the store uses `synchronous(FULL)` and `SetMaxOpenConns(1)`, so every insert waits for an fsync and for any other open query) and, once an hour, a `DELETE`. It is called while holding locks every board and phone shares: inside `controllerHub.Publish` under `h.mu` (`hub.go:141`, the ack path of every intent of every board), inside `withBoardAuthLimit` under `s.fieldMu` (`boardauth.go:88`, every signed board request) and in `handleControllerWS` under `s.controllers.mu` (`controller.go:352`). One slow disk write therefore delays every phone's acknowledgements on every board. A measurement must never slow down what it measures.
- **Read:** `internal/server/field.go`, `internal/server/field_test.go`, `internal/server/hub.go` (`Publish`), `internal/server/boardauth.go` lines 80–95, `internal/server/controller.go` lines 340–356, `internal/server/report.go` line 93, `internal/server/server.go` (`Server` fields, `New`), `cmd/tahtapilot-server/main.go` (the `Run…` goroutines), `internal/server/store/store.go` (pragmas).
- **Files (only these):** `internal/server/field.go`, `internal/server/field_test.go`, `internal/server/server.go`, `cmd/tahtapilot-server/main.go`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **`recordField` does no I/O.** It appends `fieldEvent{board, at (UnixMilli), kind, value, detail}` to `s.fieldBuf` under a new `fieldBufMu sync.Mutex` that guards nothing else. At 4096 buffered events the oldest is dropped and `s.fieldDropped` (`int`, guarded by `fieldBufMu`) is incremented. Its signature and all five call sites stay as they are.
  2. **`flushField(ctx context.Context)`** first takes a new `fieldFlushMu` (only one flush at a time, held for the whole flush), then takes the buffer and the dropped count under `fieldBufMu` (swap with an empty slice) — in that order, so a lab flush never finds an empty buffer while another flush still holds newer events — and, outside `fieldBufMu`, inserts all events in one transaction with one prepared statement, then runs the hourly prune exactly as today, and keeps today's rate-limited `Warn("field record failed")` for a failed transaction or prune (`fieldPrunedAt` and `fieldWarnedAt` are touched only here). When the dropped count is above zero it logs `Warn("field events dropped", "n", n)`. Events of a failed transaction are not retried.
  3. **`RunFieldWriter(ctx)`**: a 1 s ticker calls `flushField` with a 5 s timeout context; on `ctx.Done()` it flushes once more with a fresh 5 s context and returns. `main.go` starts it next to `RunLabRetention` (`main.go:47`) with a `sync.WaitGroup` (`wg.Go(func() { s.RunFieldWriter(ctx) })`) and calls `wg.Wait()` after the context is cancelled and before the deferred `app.Close()` runs, so the last flush is never lost to a closed database.
  4. `handleLabField` calls `s.flushField(r.Context())` before `fieldSummary`, so the lab always sees the latest events.
  5. `fieldRecordMu` is removed.
- **Don't:** change the table, the summary, the kinds or the call sites; record anything new; use a channel that can block the caller.
- **Release note:** none (server only, nothing a teacher sees).
- **Context7:** gerekmiyor (standard library `database/sql` transactions and prepared statements already used in this package).
- **Acceptance (red first):** existing field tests call `s.flushField(ctx)` after recording and stay green otherwise: `TestFieldWriteFailuresAreRateLimited` (`field_test.go:115`) becomes record → flush → advance the fake clock → record → flush, expecting 1 then 2 warnings as today; `TestFieldPrunesOldEvents` (`field_test.go:103`) flushes once after both records; `TestFieldSummary` flushes before asking; new: `recordField` after `s.db.Close()` returns without error or panic and a later `flushField` only warns; 4100 records keep the newest 4096 and one flush logs `field events dropped` with `n` 4; a test holds the store's only connection (`conn, _ := s.db.Conn(ctx)`, `SetMaxOpenConns(1)`) while a goroutine started with `wg.Go` (as in `lab_api_test.go:144`) calls `recordField` 1000 times and finishes within 100 ms, then releases the connection (proves recording never waits for the database); `RunFieldWriter` is tested inside `testing/synctest` (`synctest.Test`): after 1 s of fake time the buffered events are in the table, and after cancelling the context the last events are flushed before it returns; `go test -race ./internal/server/...`. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`.

### Audit 2026-12-14-02 — D127: security headers on every page and answer
- **Why (deep audit, measured `curl -I https://tahtapilot.taylansoylu.tech/`):** the server sends no `Content-Security-Policy`, `X-Content-Type-Options`, `Referrer-Policy` or `Permissions-Policy`. The phone page handles the teacher's files and the pairing key; a strict policy makes any injected script inert. The built phone page has no inline script (`apps/kumanda/dist/index.html`) and the bundles use no `eval` or `new Function`, so a strict policy fits. D121's document camera needs `camera=(self)`.
- **Read:** `internal/server/server.go` (`Handler`, `withRecover`, `writeJSON`, the static and `/lab` branches), `apps/kumanda/index.html`, `apps/kumanda/lab.html`, `apps/kumanda/src/link/CloudLink.ts` (WebSocket URL), `apps/kumanda/src/lab/LabApp.tsx` (`URL.createObjectURL` for shots).
- **Files (only these):** `internal/server/headers.go` (new), `internal/server/headers_test.go` (new), `internal/server/server.go`, `docs/SECURITY.md` (one new subsection), `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. `withSecurityHeaders(next http.Handler) http.Handler` in `headers.go`; `Handler()` returns `s.withRecover(withSecurityHeaders(mux))`. On every response: `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cross-Origin-Opener-Policy: same-origin`, `Permissions-Policy: camera=(self), microphone=(), geolocation=(), payment=(), usb=()`.
  2. On HTML answers only (the `/lab` handler, a served file ending in `.html`, and the `index.html` fallback): `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'` — a fixed string (CSP Level 3: `'self'` covers same-origin `wss:`; the ADR 0006 workers.dev fallback rewrites `Host` to the tunnel's name, so a host-derived source would be wrong there). Set it in a small helper the three HTML branches call before writing, not in the middleware (the middleware cannot know the type before the handler runs).
  3. `docs/SECURITY.md` gets a new last section `## 12. HTTP güvenlik başlıkları (D127)`, appended after `## 11. Uzaktan laboratuvar`, with the two lists above, one Turkish sentence each.
  4. The CSP and the Permissions-Policy are package-level constants in `headers.go`; nothing depends on the request.
- **Don't:** add `Strict-Transport-Security` (Cloudflare's edge decides HTTPS; infrastructure is the user's); add a nonce or hash (no inline script exists); change `Cache-Control`; add headers to the board's signed answers beyond decision 1.
- **Release note:** none (the server ships; nothing a teacher sees).
- **Context7:** gerekmiyor (standard `net/http` headers; values from the CSP Level 3 and Permissions Policy specifications, fixed above).
- **Acceptance (red first):** `headers_test.go`: `/`, `/lab` and an unknown SPA path carry the exact CSP; `/assets/a.js`, `/healthz` and a JSON error carry the four common headers and no CSP; a panic answer still carries them (test `s.withRecover(withSecurityHeaders(panicking))` directly, a handler that panics; `Handler()` has no panicking route). Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the live phone page and the lab page, no CSP violation in the console during pairing, sending, the live preview and a lab shot.

### Audit 2026-12-14-02 — D128: the newest web libraries (without pdf.js)
- **Why (deep audit, registry versions measured by Claude 2026-12-14):** `vite` 8.3.4 → 8.4.3, `vitest` 5.0.5 → 5.1.2, `@vitejs/plugin-react` 6.1.2 → 6.3.1, `@types/node` 26.6.5 → 26.6.12, `@types/react` 19.3.0 → 19.3.3, the three `@fontsource-variable/*` 5.3.0 → 5.3.1, `uqr` 0.1.2 → 0.1.3. `react`, `react-dom`, `typescript` 7.0.2, `ajv` 8.20.0 and `@types/react-dom` 19.3.0 are already newest. `pdfjs-dist` is D131 and `@tauri-apps/*` is D129, because each needs its own check.
- **Read:** `package.json`, `apps/kumanda/package.json`, `apps/sahne/package.json`, `packages/assets/package.json`, `packages/scenes/package.json`, `pnpm-workspace.yaml`, AGENTS.md row "Long commands".
- **Files (only these):** the five `package.json` files above, `pnpm-lock.yaml`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):** caret ranges where the file uses carets today: `"vite": "^8.4.3"`, `"vitest": "^5.1.2"`, `"@vitejs/plugin-react": "^6.3.1"`, `"@types/node": "^26.6.12"`, `"@types/react": "^19.3.3"`; exact pins stay exact: `"@fontsource-variable/atkinson-hyperlegible-mono": "5.3.1"`, `"@fontsource-variable/atkinson-hyperlegible-next": "5.3.1"`, `"@fontsource-variable/playpen-sans": "5.3.1"` (both apps), `"uqr": "0.1.3"`. Then `pnpm install` once at the root.
- **Don't:** `pnpm update` without names; touch `pdfjs-dist`, `@tauri-apps/*`, `react`, `typescript` or `infra/edge-forwarder`; add overrides.
- **Release note:** `Küçük düzeltmeler ve iyileştirmeler.` (the phone bundle and the board shell are rebuilt.)
- **Context7:** gerekmiyor (patch and minor releases of libraries the repository already uses; no API change is needed).
- **Acceptance:** `pnpm install --frozen-lockfile` passes after the change; `talvora_search_text` in `pnpm-lock.yaml` finds `vite@8.4.3` and `vitest@5.1.2` and no `vite@8.3.4`; full gate `node scripts/check.mjs` → `Hepsi geçti.`; `pnpm --filter @tahtapilot/kumanda build` succeeds; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: the phone demo at 320/390 px and a lab shot of the board after the release.

### Audit 2026-12-14-02 — D129: newest Go modules and the Tauri 2.13 line
- **Why (deep audit, `go list -m -u all` and crates.io measured by Claude 2026-12-14):** `github.com/coder/websocket` 1.8.15 → 1.8.16, `modernc.org/sqlite` 1.60.1 → 1.64.0 (it brings its matching `modernc.org/libc`), `golang.org/x/sys` 0.48.0 → 0.51.0; the shell's `tauri` crate resolves to 2.12.4 in `Cargo.lock` (newest 2.13.1, `tauri-build` 2.8.1) and `@tauri-apps/api` 2.12.4 / `@tauri-apps/cli` 2.12.3 (newest 2.13.0 / 2.13.1). Crate and JS packages of Tauri move together.
- **Read:** `go.mod`, `apps/sahne/src-tauri/Cargo.toml`, `apps/sahne/src-tauri/Cargo.lock` (`tauri`, `tauri-build`, `wry`, `glib`), `apps/sahne/package.json`, the P-9 note in `docs/PROPOSALS.md` (glib), AGENTS.md row "Long commands".
- **Files (only these):** `go.mod`, `go.sum`, `apps/sahne/src-tauri/Cargo.lock`, `apps/sahne/package.json`, `pnpm-lock.yaml`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. `go get github.com/coder/websocket@v1.8.16 modernc.org/sqlite@v1.64.0 golang.org/x/sys@v0.51.0`, then `go mod tidy`.
  2. `cargo update -p tauri -p tauri-build --manifest-path apps/sahne/src-tauri/Cargo.toml` (`Cargo.toml` keeps `"2"`); `apps/sahne/package.json`: `"@tauri-apps/api": "^2.13.0"`, `"@tauri-apps/cli": "^2.13.1"`; `pnpm install`.
  3. P-9 check: record in the Log the `glib` version in `Cargo.lock` before and after, and the result of `talvora_search_text` for `VariantStrIter` in `apps/sahne/src-tauri/src` (expected: no caller). If `glib` changed major or a caller exists, stop with a proposal.
- **Don't:** run `go get -u ./...` or `cargo update` without `-p`; change `x11rb` or `jpeg-encoder` (exact pins, current); touch other npm packages.
- **Release note:** `Küçük düzeltmeler ve iyileştirmeler.`
- **Context7:** gerekmiyor (patch and minor releases; no API change; if the Tauri build reports a changed API, stop with a proposal quoting the error).
- **Acceptance:** `go list -m github.com/coder/websocket modernc.org/sqlite` prints the new versions; `cargo tree -i tauri --manifest-path apps/sahne/src-tauri/Cargo.toml` shows 2.13.x; Go race tests including `internal/server/store` migrations, cargo clippy (full gate), full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: lab `info`, `shot` and the content scenario on the classroom board after the release.

### Audit 2026-12-14-02 — D130: known vulnerabilities in reachable Go code stop the gate
- **Why (deep audit):** nothing in the gate or CI checks Go code against the Go vulnerability database; Dependabot alerts on modules but not on the standard library of the Go version in use, which is how Go 1.27.5's `net/http` fixes reached us only through this audit. `govulncheck` reports only vulnerabilities whose code is actually called.
- **Read:** `scripts/check.mjs` (steps list), `.github/workflows/ci.yml` (`gate` job, the `Full gate` step), AGENTS.md row "Long commands".
- **Files (only these):** `go.mod`, `go.sum`, `scripts/check.mjs`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions (literal):**
  1. Pin the tool in the module with Go's `tool` directive: `go get -tool golang.org/x/vuln/cmd/govulncheck@v1.11.0` (v1.11.0 is the newest release, measured on the Go module proxy 2026-12-14; go.sum then holds its checksums and Dependabot can update it). `scripts/check.mjs`: a step `{ name: 'govulncheck', cmd: 'go', args: ['tool', 'govulncheck', './...'], skip: fast }` directly after `go vet`. `go mod tidy` afterwards must leave only the `tool` line and its requirements as the diff.
  2. CI needs no new step (the gate runs it); the Go module cache already covers the tool's download.
- **Don't:** add `-show`, `-format json`, `-test` or any exclusion; mark a finding as accepted; touch other steps.
- **Release note:** none (tooling).
- **Context7:** gerekmiyor (`govulncheck` command line as in its README: `govulncheck ./...` exits non-zero on a reachable vulnerability).
- **Acceptance:** `node scripts/check.mjs` shows `✓ govulncheck`; if it finds a reachable vulnerability on the D124 toolchain, stop with a proposal quoting its report (do not fix inside this card); push to both remotes; the CI of this push ends `EXIT:0`.

### Audit 2026-12-14-02 — D131: pdf.js 6.5 on the board
- **Why (deep audit):** `pdfjs-dist` is pinned at 6.4.299; 6.5.438 (2026-11-01) is the newest. 6.5 moves canvas drawing into a renderer worker (`pdf.renderer.mjs`, PR 21860 and follow-ups); the board's WebKitGTK 2.50 must still render every page, so the upgrade gets its own card and a board check.
- **Read:** `apps/sahne/package.json`, `apps/sahne/vite.config.ts` (the copied `pdfjs-dist` resources), `apps/sahne/src/content/pdfDoc.ts`, `apps/sahne/src/dev/pdfBackend.ts`, `apps/sahne/src/dev/pdfjs.d.ts`, `node_modules/pdfjs-dist/legacy/build/` after the install (file list), the 6.5.438 release notes (`https://github.com/mozilla/pdf.js/releases/tag/v6.5.438`).
- **Files (only these):** `apps/sahne/package.json`, `pnpm-lock.yaml`, `apps/sahne/vite.config.ts` (only if the legacy build needs a new file copied), `apps/sahne/src/content/pdfDoc.ts`, `apps/sahne/src/dev/pdfBackend.ts`, `apps/sahne/src/dev/pdfjs.d.ts`, `apps/sahne/src/dev/bundle.test.ts` (only if a worker file name changes), `docs/CONTEXT7.md` (only the pdf.js row's version), `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:** `"pdfjs-dist": "6.5.438"` (exact). Keep the legacy build and the explicit `PDFWorker` with the bundled worker URL. `pdfDoc.ts` has no test file of its own; the tests that pin pdf.js are `apps/sahne/src/dev/bundle.test.ts` (hashes the bundled `legacy/build/pdf.worker.min.mjs`) and `apps/sahne/src/dev/fieldModel.test.ts`. Keep today's `getDocument` and `render` options; change one only if 6.5 rejects it, and then make the identical change in `pdfDoc.ts` and its copy `dev/pdfBackend.ts`. If 6.5's legacy build needs an extra file served beside the worker (for example `pdf.renderer.mjs`), copy it in `vite.config.ts` the way the worker is copied. If one of the folders `vite.config.ts` copies today (`cmaps`, `standard_fonts`, `wasm`, `iccs`) is missing or renamed in 6.5.438, stop with a proposal listing `node_modules/pdfjs-dist/legacy/build/` and the package root.
- **Don't:** switch to the modern (non-legacy) build; change zoom, page or fit logic.
- **Release note:** `PDF sayfaları güncel PDF motoruyla gösterilir.`
- **Context7:** `/mozilla/pdf.js` (query: "pdfjs-dist 6.5 legacy build renderer worker getDocument PDFWorker options") — a version move.
- **Acceptance:** sahne tests, typecheck and `pnpm --filter @tahtapilot/sahne build`; full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: the content scenario (Word → PDF, page turns, zoom) on the classroom board through the lab.

### Audit 2026-12-14-02 — D132: the phone page loads less over mobile data
- **Why (deep audit, measured `apps/kumanda/dist/assets`):** a teacher opens the phone page on mobile data. Playpen Sans alone ships 265 KB (`latin-ext`) + 196 KB (`latin`) of WOFF2 for the display font, both needed for Turkish letters through `unicode-range`; the school logo is a 183 KB PNG. A subset that holds exactly the characters Turkish product text uses is a fraction of that.
- **Read:** `apps/kumanda/src/main.tsx` and `apps/sahne/src/main.tsx` (the `@fontsource-variable/*` imports), `packages/theme/src/tokens.css` (font families), `packages/theme/src/theme.ts` (`parseTheme` logo rule), `packages/theme/src/theme.test.ts`, `packages/theme/themes/sahin-sevin.json`, `packages/theme/themes/sahin-sevin-logo.png`, `packaging/debian/smoke.sh` line 123, `apps/kumanda/package.json`.
- **Files (only these):** `packages/assets/fonts/playpen-sans-tr.woff2` (new), `packages/assets/fonts/README.md` (new: source, licence OFL 1.1, the exact subset command), `packages/theme/src/fonts.css` (new), `apps/kumanda/src/main.tsx`, `apps/kumanda/package.json`, `pnpm-lock.yaml`, `packages/theme/src/theme.ts`, `packages/theme/src/theme.test.ts`, `packages/theme/src/index.ts`, `packages/theme/package.json`, `packages/assets/ASSETS.md` (only the logo path line), `packages/theme/themes/sahin-sevin-logo.webp` (new), `packages/theme/themes/sahin-sevin-logo.png` (deleted), `packages/theme/themes/sahin-sevin.json`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Subset (phone only; the board keeps the full packages, it loads from disk):** download the upstream variable font once with `talvora_http_download` from `https://raw.githubusercontent.com/google/fonts/ebbb3280531811fef797aa5faea6cbf811d1f7a4/ofl/playpensans/PlaypenSans%5Bwght%5D.ttf` into a temporary folder outside the repository (Google Fonts' own repository at a pinned commit; OFL 1.1), then make one variable WOFF2 with `uvx --from "fonttools[woff]==4.69.1" pyftsubset "<downloaded file>" --unicodes="U+0020-007E,U+00A0-00FF,U+011E-011F,U+0130-0131,U+015E-015F,U+2013-2014,U+2018-201F,U+2026,U+20BA,U+2190-2193,U+2212" --flavor=woff2 --layout-features="*" --output-file=packages/assets/fonts/playpen-sans-tr.woff2` (the `wght` axis stays), and delete the downloaded TTF. `fonts/README.md` records the URL, the commit, the licence and this exact command.
  2. `fonts.css`: one `@font-face { font-family: 'Playpen Sans Variable'; font-style: normal; font-display: swap; font-weight: 200 800; src: url(../../assets/fonts/playpen-sans-tr.woff2) format('woff2'); }` (the family name the tokens already use); `packages/theme/package.json` `exports` gains `"./fonts.css": "./src/fonts.css"` (beside `./tokens.css`); `apps/kumanda/src/main.tsx` imports `@tahtapilot/theme/fonts.css` instead of `@fontsource-variable/playpen-sans`, which leaves `apps/kumanda/package.json`; then `pnpm install --lockfile-only` updates `pnpm-lock.yaml` (only the removed package may change there). Atkinson Hyperlegible stays as it is.
  3. **Logo:** a WebP of the PNG at the same pixel size, quality 90, made once with `pnpm dlx sharp-cli@5 -i <png> -o <webp> --format webp --quality 90`; `parseTheme` accepts `.webp` beside `.png` (same name rules); the theme JSON points to the WebP (`sahin-sevin-logo.webp`) and the PNG is deleted. `packages/theme/src/index.ts` line 15 globs `'../themes/*.{png,webp}'` so `logoUrl` resolves. `packaging/debian/smoke.sh` line 123 greps only the name `sahin-sevin-logo`, so it keeps passing; `theme.test.ts:46` expects `'sahin-sevin-logo.webp'`, its other `.png` cases stay (they test the rule, not the file).
- **Don't:** change any font family, weight, size or the board's fonts; subset Atkinson; add a font loader.
- **Release note:** `Telefon sayfası mobil veride daha hızlı açılır.`
- **Context7:** gerekmiyor (fontTools `pyftsubset` and `sharp-cli` options above are fixed by Claude; `font-display` and `format('woff2')` are already used in the built CSS).
- **Acceptance:** `pnpm --filter @tahtapilot/kumanda build`; the built `dist/assets` holds no fontsource file (`playpen-sans-latin-*` or `playpen-sans-latin-ext-*`) and one `playpen-sans-tr-*.woff2` under 90 KB; the logo asset is under 40 KB; `theme.test.ts` covers `.webp`; full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: phone demo at 320/390 px, every Turkish letter (ç ğ ı İ ö ş ü, ₺) drawn in Playpen Sans.

### Audit 2026-12-14-02 — D133: jump to any page of a PDF from the phone
- **Why (user chose "Sayfa atlama", 2026-12-14):** on a 40-page PDF the phone offers only the previous and next page. The reducer already accepts `content.page { to: n }` (`reduce.ts` line 101); only the phone lacks a way to send it.
- **Read:** `apps/kumanda/src/send/Send.tsx` lines 370–425 (content controls, `send`), `apps/kumanda/src/send/LinkSheet.tsx` (the sheet pattern), `packages/core/src/reduce.ts` (`content.page`), `packages/theme/src/strings.ts` (`content`), `apps/kumanda/src/send/linkSheet.test.tsx` (the test harness to reuse).
- **Files (only these):** `apps/kumanda/src/send/PageSheet.tsx` (new), `apps/kumanda/src/send/PageSheet.test.tsx` (new), `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. The `Sayfa n / m` label becomes a button (same text) when `pageCount > 1`; it sets a new `pageOpen` state in `SendPanel`, and `PageSheet` renders where `LinkSheet` renders (`Send.tsx` around lines 520–535); unlike `LinkSheet`, the content controls stay visible under it. `PageSheet` exports `export function pageLabelIsButton(pageCount: number): boolean` used for that choice.
  2. `PageSheet`: a number field (`inputMode="numeric"`, `pattern="[0-9]*"`, label `strings.content.pageJumpField`, prefilled with the current page; `autoFocus` and `onFocus={(e) => e.currentTarget.select()}`), the sheet's `aria-label` is `strings.content.pageJump`, two quick buttons `strings.content.pageFirst` and `strings.content.pageLast`, and one primary button `strings.content.pageJumpGo`. A value outside 1…pageCount shows `strings.content.pageJumpRange(pageCount)` under the field and sends nothing. Going sends `send('page-to', 'content.page', { to })` and closes the sheet; the current page sends nothing and closes.
  3. **Strings (exact):** `pageJump: 'Sayfaya git'`, `pageJumpField: 'Sayfa numarası'`, `pageJumpGo: 'Git'`, `pageFirst: 'İlk sayfa'`, `pageLast: 'Son sayfa'`, `pageJumpRange: (n) => \`1 ile ${n} arasında bir sayı yazın.\`` in `strings.content`.
- **Don't:** style beyond the sheet pattern's existing classes (`[C] N1v` styles it); change the reducer or the board.
- **Release note:** `Uzun PDF'lerde telefondan istediğiniz sayfaya tek hamlede gidebilirsiniz.`
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `PageSheet.test.tsx` (reuse the `useState` mock harness of `linkSheet.test.tsx`; there is no `Send.test.tsx`): 0, pageCount+1 and empty show the range text and send nothing; first/last/typed values send `{ to }`; the current page sends nothing; `pageLabelIsButton(1)` is false and `pageLabelIsButton(2)` true. Kumanda tests, full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`.

### Audit 2026-12-14-02 — D134: move a zoomed page from the phone
- **Why (user chose "Telefondan kaydırma", 2026-12-14):** the phone zooms the board's page (`content.zoom`), but the zoomed page can be moved only by dragging on the board (`ContentStage` keeps `pan` as local pixels). A teacher at the back of the room cannot show the lower half of a zoomed page.
- **Read:** the shared overlay rules A–J (heading `D115`; rule C applies to a new scene field), `packages/protocol/src/state.ts` (`Scene`), `packages/protocol/src/intents.ts`, `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `packages/core/src/reduce.ts` (`content.open`, `content.page`, `content.zoom`), `apps/sahne/src/content/ContentStage.tsx` (`pan`, `clampPan` use, `onPointerDown/Move/End`, the page transform), `apps/sahne/src/content/contentModel.ts` (`clampPan`), `apps/kumanda/src/send/Send.tsx` (content controls), `apps/sahne/src/ipcLink.ts` and `apps/kumanda/src/link/CloudLink.ts` (`validScene` / content scene keys).
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/schema/state.schema.json`, `contracts/fixtures/valid/intent-content-pan.json` (new), `packages/protocol/src/intents.ts`, `packages/protocol/src/state.ts`, `packages/core/src/reduce.ts`, `packages/core/src/pan.test.ts` (new), `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts`, `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`, `apps/kumanda/src/send/PanPad.tsx` (new), `apps/kumanda/src/send/PanPad.test.tsx` (new), `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go` (`labIntentTypes`), `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Scene field:** the content scene gets an optional `pan?: { x: number; y: number }`, each finite and in −1…1: the share of the largest offset `clampPan` allows on that axis (0 = centred, 1 = the right or bottom edge in view). Absent means `{0,0}`. Both parsers accept it absent or exactly this shape (rule C); the schema makes it an optional property with `additionalProperties: false`.
  2. **Intent** `content.pan { x, y }` (both required numbers, −1…1), from `controller` and `board`; `invalid_state` unless the scene is content with media `pdf` or `image` and `zoom > 1`. The reducer stores `x` and `y` rounded to 3 decimals. `content.open`, `content.page` and `content.zoom` to level 1 leave the new scene without `pan`; other zoom levels keep it.
  3. **Board:** `contentModel.ts` gets `export function panLimits(width, height, zoom, stageWidth, stageHeight): { maxX: number; maxY: number }` (the largest offset on each axis; `clampPan` is rewritten to use it, same results), `panToPixels(pan, maxX, maxY)` and `pixelsToPan(px, maxX, maxY)` (0 when a max is 0). The sign: pan 1 shows the right or bottom edge, so the content moves left or up: `pixels = -pan × max` and `pan = -pixels / max`. `ContentStage` sets its local pixel `pan` from `scene.pan` whenever `scene.pan`, the zoom or the bounds change; a drag on the board keeps moving locally and, on pointer up after a real move (the final pixel pan differs from the pan at pointer down), dispatches `content.pan` with `pixelsToPan` of the final position. There is no ink layer today; don't add one.
  4. **Phone:** when the live scene is content, media `pdf` or `image`, and `zoom > 1`, the content controls show `PanPad`: a 4:3 box (the scene carries no page shape) holding a frame whose size is `1/zoom` of the box; dragging the frame maps its centre to `x`,`y` in −1…1 and sends `send('content-pan', 'content.pan', { x, y })`: the first move at once, then at most once per 150 ms with the latest value, plus once on release; a tap on the box moves the frame there. Label `strings.content.panHint`.
  5. **Strings (exact):** `panHint: 'Çerçeveyi sürükleyerek sayfanın görünen yerini seçin.'` in `strings.content`.
  6. Lab: `content.pan` into `labIntentTypes`.
- **Don't:** send pixels; change zoom levels or fit logic; style beyond plain markup (`[C] N1v` styles `PanPad`).
- **Release note:** `Yakınlaştırılmış sayfayı telefondan kaydırabilirsiniz.`
- **Context7:** gerekmiyor (Pointer Events and `setPointerCapture` are already used in `ContentStage.tsx`).
- **Acceptance (red first):** `pan.test.ts`: accepted only on zoomed pdf/image, range and argument errors, rounding, cleared by open/page/zoom 1 and kept by zoom 2→3. Parser tests for the new field. `contentModel.test.ts`: `panLimits` (and `clampPan` unchanged), the two conversions both ways with the sign, including max 0. `PanPad.test.tsx`: corner drags send ±1, throttling sends at most one intent per 150 ms of fake time plus the release, a tap sends once. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the classroom board through the lab, zoom 2 and pan to each corner.

### Audit 2026-12-14-02 — D135: recently opened files in the board's handle menu
- **Why (user chose "Tahtada son açılanlar", 2026-12-14):** the board keeps every sent file for 7 days (`vaultRetention`), but only a phone can open one again. A teacher at the board without the phone reopens yesterday's worksheet from the handle menu.
- **Needs:** D117 ticked (this card follows its pattern and edits the same lists); otherwise mark `[?] D135 bekleniyor (D117)` and stop.
- **Read:** the shared overlay rules A–J (heading `D115`; rules H, I and J), `apps/sahne/src/StageWindow.tsx` (`dispatch`, `deliver`, the window effect with `applyStageWindow`, `engine.handle` results, the vault lookup effect), `apps/sahne/src/handleMenu.ts`, `apps/sahne/src/HandleWindow.tsx`, `apps/sahne/src-tauri/src/vault.rs` (`vault_lookup`), `packages/protocol/src/intents.ts` (`content.open`), `contracts/schema/intents.schema.json`, `packages/core/src/reduce.ts` (`content.open`), `apps/kumanda/src/send/bag.ts` (`reopenFromBag`, `displayName`), `apps/kumanda/src/send/Send.tsx` (the first `content.open` after an upload), D117's `ClassListEditor.tsx` and how `StageWindow` opens it (the pattern to follow).
- **Files (only these):** `contracts/schema/intents.schema.json`, `contracts/fixtures/valid/intent-recent-view.json` (new), `contracts/fixtures/valid/intent-content-title.json` (new), `packages/protocol/src/intents.ts`, `packages/core/src/reduce.ts`, `packages/core/src/content.test.ts`, `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/titleAnnounce.ts` (new), `apps/kumanda/src/send/titleAnnounce.test.ts` (new), `apps/sahne/src/boardRecent.ts` (new), `apps/sahne/src/boardRecent.test.ts` (new), `apps/sahne/src/RecentView.tsx` (new), `apps/sahne/src/RecentView.test.tsx` (new), `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/handleMenu.ts`, `apps/sahne/src/handleMenu.test.ts`, `apps/sahne/src/HandleWindow.tsx`, `apps/sahne/src/lab.ts`, `apps/sahne/src/lab.test.ts`, `packages/theme/src/strings.ts`, `internal/server/lab_api.go`, `internal/server/lab_api_test.go`, `apps/kumanda/src/lab/LabApp.tsx`, `docs/PROTOCOL.md`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **The title travels separately (measured: a single sent file opens through the daemon's `system.material` `ready`, which carries no name, and the phone sends `content.open` only for the first file of a batch, `batch.ts:103`):** a new no-state intent `content.title { materialId, title }` from `controller` only: `title` a string of 1–80 UTF-16 code units without control characters (the reducer is the authority; the schema's `maxLength: 80` counts code points and may differ for emoji); `invalid_state` unless the live scene is content with that `materialId`; ack only, state unchanged. `titleAnnounce.ts` exports `nextTitleAnnouncement(openSceneId, bag, announced: Set<string>)`, returning `{ materialId, title: displayName }` the first time the live scene shows a `materialId` that is in the phone's bag; `Send.tsx` sends it once per `materialId` per page load (`send('content-title', 'content.title', …)`). Not in `labIntentTypes`; the lab page's intent list (`LabApp.tsx:13` filter) excludes `content.title` and `recent.view`.
  2. **Board-only list (`boardRecent.ts`):** `localStorage` key `tp.boardRecent.v1`, at most 5 entries `{ materialId, media, title?, openedAt }`, newest first, deduplicated by `materialId`, entries older than 7 days dropped on read and write, unreadable JSON = empty. `StageWindow` records an entry (keeping a known title) whenever `engine.handle` returns `ok` and the new state's scene is content with a different `materialId` than before — this covers `content.open` and `system.material` `ready` on both its `dispatch` and `deliver` paths; an accepted `content.title` sets that entry's `title`. Shown title: `title` or `strings.recent.untitled(media)` when absent.
  3. **Menu:** `extraHandleItems` adds `strings.recent.open` (`data-lab="handle.recent"`, present only when the list is not empty), which sends a new no-state intent `recent.view {}` (origin `board` only: add it to `BOARD_ONLY`; ack only, no state change; in the schema and `INTENT_TYPES`, not in `labIntentTypes`: the lab sends as controller and `lab_api.go:40` forbids board-only intents); `StageWindow` opens `RecentView` when `engine.handle` accepts it, the same way D117 opens the class list editor on `classlist.edit`. `extraHandleItems(state, hasRecent: boolean)`: `HandleWindow` reads `boardRecent` on each render and passes whether it is non-empty. While `RecentView` is open, `recentOpen` joins both conditions of the `applyStageWindow` call like `overlay`, so the window shows on an idle board.
  4. **`RecentView`:** a full-screen stage view listing the entries (title, media label from `strings.recent.media`, day and time: `strings.bag.today` / `strings.bag.yesterday` as on the phone (`bagWhen` in `apps/kumanda/src/send/bag.ts`, D115v), else `12 Aralık 09:30` via `Intl.DateTimeFormat('tr-TR')`), each a button (`data-lab="stage.recent-0"` … `-4`); a tap calls `vault_lookup`: found → dispatch `content.open { materialId, media }` with origin board and close the view; missing → remove the entry and show `strings.recent.gone` for 4 s. A close button `strings.recent.close` (`data-lab="stage.recent-close"`).
  5. **Strings (exact), added to the existing `strings.recent` (keep its `title` and `reopen`, used by the phone's `RecentStrip`):** `open: 'Son açılanlar'`, `close: 'Kapat'`, `gone: 'Bu dosya tahtada artık yok.'`, `untitled: (media) => \`Adsız ${media === 'pdf' ? 'belge' : media === 'image' ? 'fotoğraf' : media === 'video' ? 'video' : 'ses'}\``, `media: { pdf: 'Belge', image: 'Fotoğraf', video: 'Video', audio: 'Ses' }`.
  6. Lab targets (rule J): `handle.recent`, `stage.recent-0` … `stage.recent-4`, `stage.recent-close` into `labTargets`, `LabApp.tsx` `targets` and `LAB_TARGETS`.
- **Don't:** send titles to the daemon or a log, or add them to the upload (the title is part of `content.title`'s args, relayed opaquely by the server like every intent); add `title` to `content.open`; put the list into `BoardState`; show the list on the phone; style beyond plain markup (`[C] N1v`).
- **Release note:** `Tahtada son açtığınız beş dosyayı kenar menüsünden telefonsuz yeniden açabilirsiniz.`
- **Context7:** gerekmiyor.
- **Acceptance (red first):** `content.test.ts`: `content.title` accepted at 80 code units and rejected at 81, with a control character, a non-string, a board origin or another `materialId` than the scene's; state is unchanged. `titleAnnounce.test.ts`: announces once per `materialId`, nothing for a scene not in the bag. `boardRecent.test.ts`: dedupe keeping the title, cap 5, 8-day-old dropped, broken JSON. `RecentView.test.tsx`: day labels for today, yesterday and older (fixed clock), a missing file removes the entry and shows the gone text. `handleMenu.test.ts`: item only when `hasRecent`. `lab.test.ts` (D136's three-list test), `lab_api_test.go`: `press handle.recent` accepted, `intent recent.view` and `intent content.title` rejected. Full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: on the classroom board through the lab, open two files from the lab, reopen one from the handle menu.

### Audit 2026-12-14-02 — [C] N1v: look of the page sheet, the pan pad and the board's recent list
- **(Claude)** After D133–D135: `PageSheet` and `PanPad` on the phone, `RecentView` and its handle item on the board, in the notebook/painted language of DESIGN.md (Kalem method), checked at 320/390 px and on the classroom board through the lab.

### Audit 2026-12-14-02 — [C] D136: lab fixes found on the classroom board
- **(Claude, shipped in this audit)** `apps/sahne/src/lab.ts` `LAB_TARGETS` gains `handle.screen-show` (the shell answered `bad_target`; rule J now names this list); `tp-lab state` returns the live `rev` inside the document too (the server patched the stored snapshot but left its `rev` field at the snapshot's value); the shell's `hello` frame reports `screen` as `<width>x<height>@<devicePixelRatio>` so `tp-lab info` shows the board's real screen (it was always empty).

### Audit 2026-12-14-02 — [C] D115v and D116v: phone look of blank/freeze and of the recent list
- **(Claude, shipped in this audit)** D115 reached teachers in 0.230 with browser-default buttons: the Tools tab's `Karart` / `Dondur` become one notebook row like the attention switch, and the live tab's status line sits on the preview as a painted note. D116 keeps files for 7 days, so the bag no longer says "Bu derste": title `Son gönderilenler`, empty text `Son yedi günde gönderdiğin dosyalar burada görünür.`, and each entry shows `Bugün`, `Dün` or the date before its time. The web manifest and `theme-color` move from the dark `#0B1422` to the paper colour `#FBF8EF`, so Android's splash and status bar match the page.

### Audit 2026-11-06-20 — D104: the lab never shows another board's result, self-test names in Turkish, and the C2PA guard covers WebP and JPEG
- **Why:** Kalem audit of `[C] 1.35v` (2026-11-06, three rounds): (1) after choosing another board in the lab page, the receipt "Son komutun sonucu" and the status line still show the previous board's result — a developer can diagnose the wrong board; `chooseBoard` clears the screenshot and the state but not `output` and `feedback`. (2) The self-test stamp shows English check ids ("başarısız: media, vault") in a Turkish page. (3) Claude's painted art for 2.4v/1.35v ships as `.webp`; the ADR 0015 guard in `scripts/guards.mjs` checks only `svg|png|gif`, so a WebP or JPEG with an embedded C2PA manifest would pass.
- **Read:** `apps/kumanda/src/lab/LabApp.tsx` (`chooseBoard`, the board list), `packages/theme/src/strings.ts` (`lab`), `scripts/guards.mjs` (the ADR 0015 block), `apps/kumanda/src/lab/labApi.test.ts`.
- **Files (only these):** `apps/kumanda/src/lab/LabApp.tsx`, `apps/kumanda/src/lab/labApi.ts`, `apps/kumanda/src/lab/labApi.test.ts`, `packages/theme/src/strings.ts`, `scripts/guards.mjs` (this card is the user-approved change of a protected file: only the regular expression of the ADR 0015 loop).
- **Technique — apply literally:**
  1. In `chooseBoard`, directly after `setStateDoc(null)` add `setOutput('')` and `setFeedback('')`.
  2. In `strings.ts` → `lab` add `checkNames: { version: 'sürüm', server: 'sunucu', clock: 'saat', shell: 'kabuk', office: 'ofis', media: 'medya', vault: 'kasa', stage: 'sahne', system: 'sistem' } as Record<string, string>,`. In `labApi.ts` export `export function selftestNames(failed: string[]): string { return failed.map((name) => strings.lab.checkNames[name] ?? name).join(', ') }` (import `strings` from `@tahtapilot/theme`); in `LabApp.tsx` replace `board.selftest.failed.join(', ')` with `selftestNames(board.selftest.failed)`.
  3. In `scripts/guards.mjs`, ADR 0015 loop: change `/\.(svg|png|gif)$/i` to `/\.(svg|png|gif|webp|jpe?g)$/i`. Nothing else in that file changes.
- **Don't:** change the lab API, polling, the token handling, any CSS or class name, other guards.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `labApi.test.ts` gains `self-test names are Turkish`: `selftestNames(['media', 'vault', 'unknown'])` equals `medya, kasa, unknown`. Item 1 has no DOM test in this repository (phone tests render without a DOM); Claude checks it in the lab preview (`[~] visual check pending (Claude)`). `node scripts/guards.mjs` passes on the repository (all shipped `.webp` files are clean). Phone tests, typecheck, full gate `Hepsi geçti.`.
- **Kanıt:** 2026-11-06: new translation test failed first, then lab 5/5 and phone 124/124 passed; C2PA guard clean (618 files), typecheck passed, full gate `Hepsi geçti.` (`EXIT:0`). Lab preview visual review pending (Claude).

### Audit 2026-11-03-16 — [C] D103v: the ten-file notice is not drawn as a success
- **Why:** In the phone demo at 320 px (11 photos) the notice `send.batchLimit` appears in success green with the small drawn check, because a fast batch is already in phase `opened` while the notice has priority in the status text. A limit warning must not look like "sent". Look-only: while the notice shows, the status keeps its default blue ink and no check icon (DESIGN §7.3 status line); no new token, string or timing.
- **Files:** `apps/kumanda/src/send/Send.tsx` (the status `div` class and the check `Icon` condition only). Built by Claude.

### Audit 2026-11-03-15 — D101: the ten-file notice stays four seconds even when the batch is faster
- **Why:** 2.9 decision 1 (and D99) say the line `send.batchLimit` stays on the status line for 4 s. D99 also clears it in the `finally` of `chooseMany`, so when the batch ends sooner (small photos on good mobile data) the notice vanishes at once and the teacher never learns that only the first 10 of 11 files went. Claude reproduced it in the phone demo at 320 px: 11 photos, the batch finished in under 0.5 s and the notice was never visible. **Decision (user, 2026-11-03):** the notice always stays its full 4 s; no new text.
- **Read:** `apps/kumanda/src/send/Send.tsx` (`chooseMany`, its `finally`, the unmount effect that already clears `limitTimer`), `apps/kumanda/src/send/SendingSheet.test.tsx` (the D99 test `more than ten files start preparing at once`).
- **Files (only these):** `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/SendingSheet.test.tsx`.
- **Technique — apply literally:**
  1. In `chooseMany`, replace
     ```ts
           if (files.length > BATCH_MAX_FILES) {
             if (limitTimer.current !== null) clearTimeout(limitTimer.current)
             setBatchLimit(true)
     ```
     with
     ```ts
           if (limitTimer.current !== null) {
             clearTimeout(limitTimer.current)
             limitTimer.current = null
           }
           setBatchLimit(false)
           if (files.length > BATCH_MAX_FILES) {
             setBatchLimit(true)
     ```
     (a new batch never shows the previous batch's notice).
  2. In the `finally` of `chooseMany`, delete exactly these lines and nothing else:
     ```ts
           if (limitTimer.current !== null) {
             clearTimeout(limitTimer.current)
             limitTimer.current = null
           }
           setBatchLimit(false)
     ```
     The timer clears itself after 4 s; the existing unmount effect (`if (limitTimer.current !== null) clearTimeout(limitTimer.current)`) still clears it when the panel goes away.
- **Don't:** change the 4000 ms, the strings, the status priority, `batch.ts` or the unmount effect.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: 10'dan fazla dosya seçtiğinde «ilk 10 dosya gönderiliyor» uyarısı artık hep görünüyor.`
- **Acceptance:** `SendingSheet.test.tsx`, same harness and fake timers as the D99 test: `the ten-file notice outlives a fast batch` (11 files whose stubbed `prepareFile`/`uploadFile` resolve at once; after the batch promise settles and before any timer advance the status text is still `send.batchLimit`; after `advanceTimersByTime(4000)` it is not) and `a new batch does not show the previous notice` (11 files, let the batch settle, then 2 files before advancing timers: the status text is not `send.batchLimit`). Both red before the change. Phone tests, typecheck, phone production build, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)` joins the existing 2.9 line.
- **Evidence:** Both new regressions failed before the change and passed afterward (5/5 targeted). Phone tests 123/123, TypeScript, production Vite build and full gate passed (`Hepsi geçti.`, `EXIT:0`). Physical-phone visual check remains in the 2.9 field item.

### Release 2026-11-01 — D88: every release page names the one file to install on the board
- **Why:** The user (2026-11-01, before the first classroom installation on 2 Nov): "release'de birden çok deb gördüm, neyi kuracağım, neyi nereye kuracağım hiç belli değil … hepsi bir arada tek bir deb". The board package is already all-in-one (shell, daemon, updater, system-update units, self-test files; dependencies from the Pardus repositories). What confuses is the release page: it also lists the VPS server binary, the web bundle and the two signature files, and nothing says which one goes on the board. **Decision (user, 2026-11-01):** today only make the page unmistakable and keep the update pipeline untouched; the server files move to their own repository after the field test (D89/D90); the file name stays `tahtapilot_<version>_amd64.deb`; old releases except the newest five were deleted by Claude.
- **Read:** `.github/workflows/ci.yml` steps "Write release notes" and "Publish signed release", `cmd/tp-release/page.go` (`renderReleasePage`, `pageHistory`), `cmd/tp-release/page_test.go` (`TestPageLatest`, `TestPageHistoryFromReleases`), `docs/release-page/README.md` (`## Kurulum`, already rewritten by Claude).
- **Files (only these):** `.github/workflows/ci.yml` (the "Write release notes" step only), `cmd/tp-release/page.go`, `cmd/tp-release/page_test.go`.
- **Technique — apply literally:**
  1. `ci.yml`, step "Write release notes": add `TP_VERSION: ${{ steps.version.outputs.value }}` to its `env:` (next to `RANGE`). Inside the `{ … } > dist/packages/release-notes.md` group, **before** the `while IFS= read -r revision` loop, print exactly these lines (a blank line where shown):
     ```bash
            printf '**Tahtaya kuracağın dosya:** `tahtapilot_%s_amd64.deb`\n\n' "$TP_VERSION"
            printf '%s\n\n' 'Tahtada yalnızca bu dosyayı indirip çift tıklaman yeterli; uygulama, arka plan hizmeti ve otomatik güncelleme bu tek pakette. Aşağıdaki öteki dosyalar sunucunun ve güncellemenin kendi dosyaları, onları indirmen gerekmiyor.'
            printf '%s\n\n' '**Bu sürümde:**'
     ```
     Nothing else in the step changes: the bullets keep the `- ` prefix (the page history reads only `- ` lines, so the new lines never reach the history table), the empty-note fallback and `Kaynak:` stay.
  2. `page.go`, `renderReleasePage`: the latest line becomes
     ```go
     latestHTML := fmt.Sprintf(
         `<p align="center"><b>Son sürüm: %s (%s)</b> · %s · <a href="../../releases/download/v%s/tahtapilot_%s_amd64.deb">Tahta paketini indir</a></p>`,
         latest, version.Codename(latest), turkishDate, latest, latest,
     )
     ```
     (a direct link to the board package of exactly that version; it stays valid after a newer release).
- **Don't:** rename or drop any release file, touch the manifest, signing, upload list, mirror, updater or version selection; add a release-page marker; change `docs/release-page/README.md` (Claude owns that text); add lines starting with `- ` to the notes header.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`). D64: this commit makes no release; the next product release carries the new header.
- **Acceptance:** `TestPageLatest` expects `<p align="center"><b>Son sürüm: 0.023 (Melinda)</b> · 2 Kasım 2026 · <a href="../../releases/download/v0.023/tahtapilot_0.023_amd64.deb">Tahta paketini indir</a></p>`; new `TestPageHistoryIgnoresInstallHeader`: a release body that starts with the three header lines of item 1 followed by `- Yeni not.` yields exactly one history bullet `Yeni not.`, and a body with the header plus only `- Küçük düzeltmeler ve iyileştirmeler.` is skipped. Run the notes group locally in Git Bash with `TP_VERSION=0.155` and a one-commit `RANGE`, and quote the first three output lines in the log. `go test ./cmd/tp-release/`, full gate `Hepsi geçti.`. After the next product release Claude checks the release body and the page link (`[~] live check pending (Claude)`).

### Release 2026-11-01 — D89: the VPS server takes its files from its own repository (transition)
- **Why:** Second half of the user's decision (2026-11-01): the release page of `bingoweb/tahtapilot-releases` must carry only the board package and its signature files. The user chose a separate public repository `bingoweb/tahtapilot-sunucu` for the server binary and the web bundle. This card makes the VPS updater read them there while the board release still carries them too, so the updater installed by hand on the VPS (`infra/vps/README.md`, `/usr/local/bin/tahtapilot-server-update`, it never updates itself) keeps working until Claude reinstalls it. D90 then removes them from the board release.
- **Starts only when** STATUS → Kullanıcı kuyruğu "D89 setup" is `[x]` (the repository exists and `TP_RELEASES_TOKEN` can write to it); until then the queue line stays `[?]`.
- **Read:** `cmd/tahtapilot-server-update/main.go`, `internal/update/manifest.go` (`DefaultRepo`, `repoPattern`, `SourceURLs`), `internal/update/server.go` (`downloadAsset`, `Round`), `internal/update/server_test.go`, `.github/workflows/ci.yml` step "Publish signed release", `infra/vps/README.md`.
- **Files (only these):** `internal/update/manifest.go`, `internal/update/manifest_test.go`, `cmd/tahtapilot-server-update/main.go`, `.github/workflows/ci.yml` (steps "Publish signed release" and "Keep the newest five releases" only), `infra/vps/README.md`.
- **Decisions (literal):**
  1. `manifest.go`: new constant `DefaultServerAssetRepo = "bingoweb/tahtapilot-sunucu"` next to `DefaultRepo`, and `func ServerAssetBase(repo string) (string, error)`: `repo` must match `repoPattern` (else error `invalid TP_SERVER_ASSET_REPO`); returns `"https://github.com/" + repo + "/releases/download"`.
  2. `main.go`: read `TP_SERVER_ASSET_REPO` (trimmed; empty → `update.DefaultServerAssetRepo`), call `ServerAssetBase`; on error log `update source configuration` and exit 1 as today; set `sources[0].PackageBase` to the result (`TagDir` stays `true`, so files come from `…/tahtapilot-sunucu/releases/download/v<version>/`). The manifest and its signature are still read from `bingoweb/tahtapilot-releases` latest; the SHA-256 and size checks in `downloadAsset` stay the only trust check.
  3. `ci.yml`, "Publish signed release": **before** the board release loop, publish the server release, with the same three-attempt pattern:
     ```bash
          for attempt in 1 2 3; do
            if gh release create "v$TP_VERSION" \
              --repo bingoweb/tahtapilot-sunucu --latest \
              --title "Sunucu $TP_VERSION" \
              --notes "TahtaPilot $TP_VERSION sunucu dosyaları." \
              "dist/packages/tahtapilot-server_${TP_VERSION}_linux_amd64" \
              "dist/packages/tahtapilot-web_${TP_VERSION}.tar.gz"; then
              break
            fi
            sleep 20
            if gh release view "v$TP_VERSION" --repo bingoweb/tahtapilot-sunucu; then
              gh release upload "v$TP_VERSION" \
                "dist/packages/tahtapilot-server_${TP_VERSION}_linux_amd64" \
                "dist/packages/tahtapilot-web_${TP_VERSION}.tar.gz" \
                --repo bingoweb/tahtapilot-sunucu --clobber
              break
            fi
            if [[ "$attempt" -eq 3 ]]; then
              exit 1
            fi
          done
     ```
     The server files must exist before the board release is published, because publishing the board release wakes the VPS updater. The board release loop stays unchanged in this card (it still uploads all five files).
  4. `infra/vps/README.md`: in the updater section add one Turkish sentence: `Güncelleme aracı imzalı listeyi tahtapilot-releases deposundan, sunucu ve web dosyalarını tahtapilot-sunucu deposundan alır; başka bir depo için TP_SERVER_ASSET_REPO ortam değişkeni kullanılır.`
  5. `ci.yml`, step "Keep the newest five releases" (D91): the loop line becomes `for repo in bingoweb/tahtapilot-releases bingoweb/tahtapilot-sunucu; do` (the server repository keeps five releases too; user rule 2026-11-01). Nothing else in that step changes.
- **Don't:** change the manifest schema, the signature, the board updater, the server's board mirror, `tp-release`, version selection or the release page; remove files from the board release (D90); store a token anywhere.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `manifest_test.go`: `TestServerAssetBase` (default repo → `https://github.com/bingoweb/tahtapilot-sunucu/releases/download`; `bad repo` and `a/b/c` rejected). `go test -race ./internal/update/`, Linux vet, full gate `Hepsi geçti.`. CI of the pushed commit green, and `gh release view v<that version> -R bingoweb/tahtapilot-sunucu` lists both server files (quote the asset names in the log). Then `[~] VPS updater reinstall pending (Claude, User queue "D89 VPS")`.
- **Kanıt:** `TestServerAssetBase` failed before the implementation and passed afterward. Workflow order assertions, YAML validation, Go update race tests, Linux vet and full gate passed (`Hepsi geçti.`). The pushed commit's CI and two server assets are pending live verification by Claude; VPS reinstall remains `[~]`.

### Release 2026-11-01 — D90: the board release carries only the board package
- **Why:** Finishes D89 (user decision 2026-11-01): once the VPS updater reads from `bingoweb/tahtapilot-sunucu`, the board release keeps only `tahtapilot_<version>_amd64.deb`, `manifest.json` and `manifest.json.sig`.
- **Starts only when** User queue "D89 VPS" is `[x]` (Claude reinstalled the updater from D89's commit and saw one successful round).
- **Read:** `.github/workflows/ci.yml` steps "Write release notes" and "Publish signed release".
- **Files (only these):** `.github/workflows/ci.yml`.
- **Decisions (literal):**
  1. In the board release loop (`--repo bingoweb/tahtapilot-releases`) delete the two lines naming `tahtapilot-server_…` and `tahtapilot-web_…` from both `gh release create` and `gh release upload`. Everything else stays.
  2. Notes header (D88 item 1): the second line becomes `'Tahtada yalnızca bu dosyayı indirip çift tıklaman yeterli; uygulama, arka plan hizmeti ve otomatik güncelleme bu tek pakette. Yanındaki iki küçük imza dosyası otomatik güncellemenin kendi dosyaları, onları indirmen gerekmiyor.'`
- **Don't:** touch the server release loop, signing (`tp-release sign` still signs all three files), the manifest or the updaters.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** full gate `Hepsi geçti.`; CI green; after the next product release `gh release view -R bingoweb/tahtapilot-releases --json assets` lists exactly the deb, `manifest.json`, `manifest.json.sig` (quote in the log) and the VPS reaches the same version (`/healthz`). `[~] live check pending (Claude)`.

- **Kanıt:** Red publishing checks first failed; six green assertions verify the split asset lists, unchanged signing and exact notes. Workflow YAML and full gate passed (`Hepsi geçti.`, `EXIT:0`). CI, live three-asset list and VPS `/healthz` remain `[~]` for Claude.

### Field 2026-11-02 — D93: the board package points at the live server; the QR view can be closed [x]
- **Why:** After installing 0.171 the board showed "Kod alınamadı. İnternet bağlantısını kontrol et." and a full-screen QR view that could not be closed (user, 2026-11-02). Causes: the shipped `/usr/lib/tahtapilot/board.env` was generated from `board.env.example`, which still held the placeholder `TP_SERVER_URLS` (`tahta.ornek-alan-adi.org`), so the daemon never enrolled (the server has no board rows); the unpaired idle board showed the QR view without a close button by design. Also found: the autostart and menu entry pointed at a missing `/opt/tahtapilot/bin/tahtapilot-sahne` with a missing icon, Tauri added a second English-described menu entry, every board was named "3/A Akıllı Tahta", and the system-update units were missing from the mode fix.
- **User decisions (2026-11-02):** the QR view always has a close button; closing the automatic view keeps it closed until the shell restarts, the handle menu's "Telefonla bağlan" opens it again. Claude implements and releases it today ("Sen yap, bugün yayımla").
- **Done (Claude):** `board.env.example` → `TP_SERVER_URLS=https://tahtapilot.taylansoylu.tech,https://tahtapilot-edge.taylansoylu.workers.dev`, no `TP_BOARD_NAME` (daemon default "Akıllı Tahta"); `tahtapilot-sahne.desktop` → `Exec=/usr/bin/tahtapilot-sahne`, `Icon=tahtapilot-sahne`; `build.sh` drops Tauri's `TahtaPilot Sahne.desktop` (and its md5sums line) and sets 0644 on the system-update units; `qrModel.ts` `dismissed` input, `StageWindow.tsx` always passes `onClose`; DESIGN §7.5 amended.
- **Evidence:** `qrModel.test.ts` red then green (two D93 cases); local CI-identical build 0.172 → smoke `SMOKE OK` with the new URL, Exec/icon and single-menu-entry checks; the packaged server key derived-matches the live server key; full gate `Hepsi geçti.`.

### Field 2026-11-02 — D92: boards with the old field app refuse the package [x]
- **Why:** On the field-test board, the Pardus Package Installer stopped with "Bağlantı Hatası!" (user, 2026-11-02). Cause, reproduced in the ETAP 23 container: the old field app (package `tahta-pilot-sahne`, v0.0.2-saha) owns `/usr/bin/tahtapilot-sahne`, so dpkg refuses to overwrite it; the installer labels every failed `apt` run as a connection error.
- **Done (Claude, at the user's request "bunu sen düzelt ve release'e gönder"):** `packaging/debian/build.sh` adds `Conflicts: tahta-pilot-sahne` and `Replaces: tahta-pilot-sahne` to the control file, so apt removes the old field app and installs `tahtapilot` in one go; `packaging/debian/smoke.sh` checks both fields and installs a stand-in old field package before the real install.
- **Evidence:** python-apt `DebPackage.check()` (what the installer runs) → `True`; installer's `apt install` line → old package removed, `tahtapilot` installed, no stderr line the installer reads as an error. Smoke on the published 0.170 failed at the new `Conflicts` check; on the fixed package `SMOKE OK`. Full gate `Hepsi geçti.`.

### Release 2026-11-01 — D91: the release list always holds only the newest five releases
- **Why:** User rule (2026-11-01, permanent): "release'de her zaman sadece 5 sürüm olmalı, release şişmemeli". Claude pruned the list once by hand (v0.151–v0.155 left); from now on every release removes the older ones itself. Nothing needs an old release: boards and the VPS read only `latest`, the board mirror serves only the latest package, rollback uses the board's own cached package, version selection reads the newest tag, and the page history shows at most what is left.
- **Read:** `.github/workflows/ci.yml` job `release` (steps "Choose next release version" and "Publish signed release") and job `release-page`.
- **Files (only these):** `.github/workflows/ci.yml`.
- **Technique — apply literally:**
  1. In job `release`, directly **after** step "Publish signed release" and before the job ends, add this step (same `if:` and token as the publish step):
     ```yaml
      - name: Keep the newest five releases
        if: steps.credentials.outputs.enabled == 'true'
        shell: bash
        env:
          GH_TOKEN: ${{ secrets.TP_RELEASES_TOKEN }}
        run: |
          set -uo pipefail
          for repo in bingoweb/tahtapilot-releases; do
            tags=$(gh release list --repo "$repo" --limit 100 --json tagName --jq '.[].tagName') || {
              echo "::warning::release list failed for $repo"
              continue
            }
            old=$(grep -E '^v[0-9]+\.[0-9]{3}$' <<< "$tags" | sort -rV | tail -n +6 || true)
            while IFS= read -r tag; do
              [[ -n "$tag" ]] || continue
              gh release delete "$tag" --repo "$repo" --yes --cleanup-tag || echo "::warning::could not delete $tag in $repo"
            done <<< "$old"
          done
     ```
     Indentation must match the neighbouring steps of the job. The step never fails the job (a failed delete is only a warning; the next release tries again). Tags that do not match `v<A>.<BBB>` are never touched.
  2. Nothing else changes: the newest release stays `--latest`, the `release-page` job still runs after `release` and reads what is left.
- **Don't:** delete before publishing; make the number configurable; touch the private repository's releases, the board/server updaters, the mirror or `tp-release`; add a scheduled workflow.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`). D64: this commit makes no release.
- **Acceptance:** run the `old=` pipeline locally in Git Bash on the sample list `v0.149 v0.155 v0.150 v0.154 v0.153 v0.152 v0.151 v1.002 saha-x` (one per line) and quote the result in the log: exactly `v0.151`, `v0.150`, `v0.149` (one per line). Full gate `Hepsi geçti.`; CI green. After the next product release Claude checks that `gh release list -R bingoweb/tahtapilot-releases` shows exactly five releases (`[~] live check pending (Claude)`).
- **Kanıt:** D91 cleanup added to CI; the Git Bash sample selected v0.151, v0.150 and v0.149 in order; red/green presence check and full gate `Hepsi geçti.` passed. Live release count pending after the next product release (Claude).

### Audit 2026-11-01-10 — D87: the lab state is the whole board state; finished waiters are released
- **Why:** (1) `GET /v1/lab/boards/{board}/state` returns the newest `state` envelope, but the board sends a `snapshot` only on connect or `sync` and `patch` envelopes for every change (PROTOCOL §2.3). After the first change the route returns a patch without `scene`, so 1.34's `until`/`expect` and 1.35's state panel cannot work. (2) `labWaiterHub.wait(id)` keeps a channel for every polled id that never finishes afterwards (already done, unknown, or a wait that timed out on a finished command); the map grows with every lab command and is never emptied.
- **Read:** `internal/server/lab.go`, `internal/server/lab_api.go`, `internal/server/lab_test.go`, `internal/server/lab_api_test.go`, `internal/protocol/protocol.go` (`PatchOp`, `Envelope.Rev`, `Snapshot`), `internal/server/controller.go:354` (sync envelope), PROTOCOL §2.3–2.4.
- **Files (only these):** `internal/server/labstate.go` (new), `internal/server/labstate_test.go` (new), `internal/server/lab.go`, `internal/server/lab_api.go`, `internal/server/lab_test.go`, `internal/server/lab_api_test.go`, `docs/PROTOCOL.md` (the lab paragraph only).
- **Technique — apply literally:**
  1. `labstate.go`: `func applyStatePatch(doc any, ops []protocol.PatchOp) (any, error)`. `doc` is a value decoded by `json.Unmarshal` into `any` (objects `map[string]any`, arrays `[]any`). Work on a deep copy (marshal + unmarshal the input once) so an error leaves the caller's document unchanged. Ops: `add`, `replace`, `remove` only (anything else → error). JSON Pointer (RFC 6901): path `""` means the whole document and allows `add`/`replace` only; otherwise the path must start with `/`; split on `/`, unescape `~1` → `/` then `~0` → `~`. Parents must exist. Object member: `add` sets it, `replace` and `remove` require it to exist. Array: the token is a decimal index without leading zeros (`"0"` allowed) or `-` (only for `add`, appends); `add` inserts at 0…len, `replace`/`remove` need index < len. `Value` is decoded with `json.Unmarshal` into `any`; `add`/`replace` without a value → error.
  2. `labMemory` keeps per board `doc any`, `rev int64`, `ok bool` and `lastSync time.Time` instead of the raw envelope. `setState(board, env)`: a `snapshot` decodes into `doc`, sets `rev = *env.Rev` (0 when nil) and `ok = true`. A `patch`: if `!ok`, `env.Rev == nil` or `*env.Rev != rev+1` → `ok = false`; else apply; on error `ok = false`; on success store the new doc and `rev = *env.Rev`. `lastState(board)` returns `(doc, rev, ok)`. `labObserve` passes the decoded envelope; nothing else in it changes.
  3. `handleLabState`: when `ok` → 200, header `X-TP-Rev: <rev>`, `Cache-Control: no-store`, body = the board state document itself (`json.Marshal(doc)`), so `scene.kind` is a top-level path. When not `ok` → if `now - lastSync ≥ 10 s` enqueue one sync exactly as `controller.go:354` builds it (`protocol.Envelope{V: 1, Kind: protocol.KindSync}`) and set `lastSync = now`; answer 404 `{"error":"no_state"}`. The lab intent `baseRev` keeps using `rev` (0 when not ok).
  4. **Waiters:** `labWaiterHub` stores `map[string]*labWaiter` with `ch chan struct{}` and `n int`. `wait(id) (<-chan struct{}, func())` increments `n` and returns a release func; release decrements `n` and deletes the entry when `n == 0` (if `notify` has not already removed it). `notify(id)` closes and deletes as today. `handleLabCommandGet` calls `wait` before `labGet` as today and `defer release()`.
- **Don't:** change phone routing, the hub, snapshot or patch handling anywhere else, the poll, or PROTOCOL's patch rules; log state contents; add dependencies.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `labstate_test.go`: `TestPatchReplaceAddRemove`, `TestPatchPointerEscapes` (`/a~1b`, `/m~0n`), `TestPatchArrayIndexAndAppend` (insert at 0, `-`, leading zero rejected), `TestPatchErrorLeavesDocUnchanged`. `lab_test.go`: `TestLabStateFollowsPatches` (snapshot rev 5, patches 6 and 7 → GET returns the full patched document, `X-TP-Rev: 7`), `TestLabStateGapRequestsSyncOnce` (patch with rev gap → 404 `no_state`; two GETs within 10 s enqueue exactly one sync; another after 10 s with the fake clock), `TestLabWaitersReleased` (after GETs with `wait` for a done id, an unknown id and a pending id that times out, the waiter map is empty). `go test -race ./internal/server/`, Linux vet, full gate `Hepsi geçti.`.
- **Kanıt:** All seven acceptance tests passed (including strict array index validation). Go server race tests, Linux vet and full quality gate passed with `Hepsi geçti.`. The lab route returns the full reconstructed document with the revision header; gaps request rate-limited sync and command waiters are released.

### Audit 2026-11-01-08 — D85: a failed share never shows an older shared file (P-28) [x]
- **Why:** After D83, if reading or saving a new share fails, the inbox still holds the previous share (up to 10 minutes old) and the app would offer it. P-28 showed that writing an empty record in the `catch` is not enough, because that write can fail too. **Decision (Claude, 2026-11-01):** every share attempt gets its own time stamp; the service worker opens the app with that stamp and the app accepts only the record carrying exactly that stamp. A failed attempt can therefore never match an older record, whatever the storage does.
- **Read:** `apps/kumanda/src/sw.ts`, `apps/kumanda/src/sw.test.ts`, `apps/kumanda/src/send/shareInbox.ts`, `apps/kumanda/src/send/shareInbox.test.ts`, `apps/kumanda/src/main.tsx`, `apps/kumanda/src/App.tsx` (the `shareLaunch` effect), P-28.
- **Files (only these):** `apps/kumanda/src/sw.ts`, `apps/kumanda/src/sw.test.ts`, `apps/kumanda/src/send/shareInbox.ts`, `apps/kumanda/src/send/shareInbox.test.ts`, `apps/kumanda/src/main.tsx`, `apps/kumanda/src/App.tsx`.
- **Technique — apply literally:**
  1. `handleShare`: first line `const at = Date.now()`; the saved record uses this `at`; the `catch` stays empty (`catch { /* fall through */ }`, no extra save); the final line becomes `return Response.redirect(`/?paylas=${at}`, 303)`.
  2. `shareInbox.ts`: `export async function takeShared(expectedAt?: number): Promise<Shared>`. The record is still read **and deleted** exactly as today. After reading: `if (!entry || Date.now() - entry.at > MAX_AGE_MS) return null`, then `if (expectedAt !== undefined && entry.at !== expectedAt) return null`. Everything else unchanged.
  3. `main.tsx`: replace the `shareLaunch` line with
     ```ts
     const shareParam = new URLSearchParams(location.search).get('paylas')
     const shareLaunch = shareParam !== null
     const shareAt = shareParam !== null && /^[0-9]{13}$/.test(shareParam) ? Number(shareParam) : undefined
     ```
     and pass `shareAt={shareAt}` to `<App>`.
  4. `App.tsx`: the props gain `shareAt?: number`; the effect calls `takeShared(shareAt)`. A launch without a 13-digit stamp (an old installed service worker still redirecting to `/?paylas=1`) keeps today's behaviour (`expectedAt` undefined).
- **Don't:** write an empty record; delete the database; add strings, logs or a new storage key; change the server `/paylas` fallback route.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `sw.test.ts`: `redirects with the attempt stamp after saving` (location `/?paylas=<at>` and the saved record has the same `at`, fake `Date.now`), `redirects with the stamp when formData throws` (no save call). `shareInbox.test.ts`: `returns the record whose at matches`, `rejects and deletes a record with another at`, `without expectedAt behaves as before`. Phone tests, typecheck, phone production build (the built `sw.js` contains no `export`), full gate `Hepsi geçti.`.
- **Kanıt:** Five named acceptance tests, 70 phone tests, typecheck, production build and full `pnpm check` passed (`Hepsi geçti.`); built worker has no `export`. Visual and Android field checks pending.

### Audit 2026-11-01-07 — D86: the daemon waits for its status writer before it returns [x]
- **Why:** ChatGPT's finding (D63): `Daemon.Run` starts `runStatus` in a goroutine (`internal/board/daemon.go:145`) and can return while it is still writing `status.json`; on Windows `TestDaemonConfigurationErrorsStopWithoutNetwork` then fails intermittently with `TempDir RemoveAll cleanup: … Dizin boş değil.` A process that stops should also not leave a half-finished write behind.
- **Read:** `internal/board/daemon.go` (`Run`), `internal/board/status.go` (`runStatus`), `internal/board/daemon_retry_test.go`.
- **Files (only these):** `internal/board/daemon.go`, `internal/board/daemon_status_test.go` (new).
- **Technique — apply literally:** replace `go runStatus(ctx, statusPath(d.Cfg.StateDir, d.Cfg.Dev), d.Log, use)` with
  ```go
  statusDone := make(chan struct{})
  go func() {
  	defer close(statusDone)
  	runStatus(ctx, statusPath(d.Cfg.StateDir, d.Cfg.Dev), d.Log, use)
  }()
  defer func() {
  	cancel()
  	<-statusDone
  }()
  ```
  (`cancel` is the `context.WithCancel` cancel created just above; calling it twice is safe.)
- **Don't:** change `runStatus`, the status interval or the file format; add sleeps to tests.
- **Release note:** none.
- **Acceptance:** `daemon_status_test.go`: `TestRunReturnsOnlyAfterStatusWriterStopped` (a `Run` that fails on configuration after the status goroutine started leaves no running writer: the test removes the state directory right after `Run` returns and repeats 50 times without error). `go test -race -count=3 ./internal/board/`, Linux vet, full gate `Hepsi geçti.`.
- **Kanıt:** 50-iteration test, board race suite three times, Linux vet and full `pnpm check` passed (`Hepsi geçti.`); pre-fix run also passed and did not reproduce the intermittent failure.

### Audit 2026-11-01-06 — D84: the brief starts with the card, so a cut never loses it [x]
- **Why:** `talvora_agent_brief` caps its output at 60 000 characters and cuts from the **end** (`Talvora-MCP/src/Talvora/Tools/AgentBriefTools.cs`). Today the AGENTS.md sections are ≈ 31 000 characters and `Get-CodexContext.ps1` prints ≈ 54 000, with the current card, the open proposals and the pending queue additions **last** — so they are cut off. Claude measured it on 2026-11-01. The new script prints the card first and leaves out finished `[x]` queue lines (≈ 23 000 characters in total).
- **Read:** `scripts/Get-CodexContext.ps1`, `docs/reference/d84/Get-CodexContext.ps1`, `docs/reference/d84/SHA256SUMS`.
- **Files (only these):** `scripts/Get-CodexContext.ps1`.
- **Technique — apply literally:** replace the whole content of `scripts/Get-CodexContext.ps1` with `docs/reference/d84/Get-CodexContext.ps1` byte for byte (LF line endings, UTF-8 without BOM). Verify with `Get-FileHash -Algorithm SHA256 scripts/Get-CodexContext.ps1` that the hash equals the one in `docs/reference/d84/SHA256SUMS`.
- **Don't:** change the reference file, the card-id regexes or the STATUS section names; add output.
- **Release note:** none (tooling only, makes no release).
- **Acceptance:** the hash matches; `pwsh -NoProfile -File scripts/Get-CodexContext.ps1` prints `===== current card:` as its first line and its output is under 30 000 characters; `-Card 1.31` prints that card first; full gate `Hepsi geçti.`.
- **Kanıt:** Reference SHA-256 matched; default output starts with the current card and is 17,694 characters; explicit 1.31 starts with its card; full `pnpm check` passed (`Hepsi geçti.`).

### Audit 2026-11-01-05 — D83: a shared file that cannot be read still lands in the app [x]
- **Why:** In `apps/kumanda/src/sw.ts` the share-target handler awaits `event.request.formData()` and `saveShared(...)` without a `catch`. If Android hands over a body the browser cannot parse, or IndexedDB refuses the write (storage full, private mode), `respondWith` rejects and the teacher sees the browser's network error page instead of TahtaPilot. The app already shows `share.noFile` "Paylaşılan dosya bulunamadı. Tekrar dene." when the inbox is empty, so every failure should simply land there.
- **Read:** `apps/kumanda/src/sw.ts`, `apps/kumanda/src/send/shareInbox.ts` and its test, Step 2.6.
- **Files (only these):** `apps/kumanda/src/sw.ts`, `apps/kumanda/src/sw.test.ts` (new).
- **Technique — apply literally:** wrap the body of the async function passed to `respondWith` in `try { … } catch { /* fall through */ }` and return `Response.redirect('/?paylas=1', 303)` after it in every case (success or failure). Export the handler body as `export async function handleShare(request: Request, save: typeof saveShared): Promise<Response>` so it can be tested without a service worker; the `fetch` listener calls it.
- **Don't:** add size limits, logging or new strings; change the inbox format (2.9 changes it later).
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `sw.test.ts`: `redirects after saving`, `redirects when formData throws`, `redirects when saving throws`. Phone tests, typecheck, full gate `Hepsi geçti.`.
- **Kanıt:** Three D83 tests, 67 phone tests, typecheck, production build and full `pnpm check` passed (`Hepsi geçti.`); visual and existing Android field checks pending.

### Audit 2026-11-01-03 — D76: every signed board request is unique, so nothing waits for the next second (P-25, P-26) [x]
- **Why:** P-25 measured p50 ≈ 2 s per command: `LongPoll.signTime` (`internal/board/transport.go:96-117`) allows one signed request per method + path per Unix second, because the server's replay key is `(board, unix, signature)` (`internal/server/authcache.go:12`) and Ed25519 signatures are deterministic. P-26 showed that keying the wait by content still lets a clock correction (`adjustClock`) repeat an identical signature. **Decision (user, 2026-11-01): every signed board request carries a random nonce in its query**, so two requests never share a signature, the per-second wait disappears and clock corrections cannot cause a collision. The server, `reqsign`, the replay cache, the 6-minute window and the skew handling stay exactly as they are: the server already signs/verifies `r.URL.RequestURI()` (query included) and ignores unknown query parameters.
- **Read:** `internal/board/transport.go` (`signTime`, poll, events), the callers in `forget.go`, `invite.go`, `lease.go`, `material.go`, `pairing.go`, `report.go`, `internal/reqsign/reqsign.go`, `internal/server/boardauth.go`, `internal/server/poll.go` (query parsing), P-26.
- **Files (only these):** `internal/board/transport.go`, `internal/board/nonce.go` (new), `internal/board/nonce_test.go` (new), `internal/board/forget.go`, `internal/board/invite.go`, `internal/board/lease.go`, `internal/board/material.go`, `internal/board/pairing.go`, `internal/board/report.go`, `internal/board/transport_test.go`, `internal/board/signtime_test.go`, `internal/server/boardauth_test.go`.
- **Technique — apply literally:**
  1. `nonce.go`:
     ```go
     // withNonce appends a random n=<16 chars> query parameter so that no two
     // signed board requests share a canonical string (P-26).
     func withNonce(requestURI string) string {
     	var b [12]byte
     	if _, err := rand.Read(b[:]); err != nil {
     		panic("crypto/rand: " + err.Error())
     	}
     	sep := "?"
     	if strings.Contains(requestURI, "?") {
     		sep = "&"
     	}
     	return requestURI + sep + "n=" + base64.RawURLEncoding.EncodeToString(b[:])
     }
     ```
     (`crypto/rand`, `encoding/base64`, `strings`.)
  2. In every signed request (the eight `reqsign.Sign` call sites): build `uri := withNonce(<the path with its query, exactly as today>)` **once**, sign `uri`, and send the request to `<endpoint base> + uri` — the signed string and the URL's path+query must be byte-identical. Where today the target URL is assembled separately from the signed `path` (poll: `target + "?cursor=…"`), assemble it from `uri` instead. `receiveClockSkew` and the response-signature check use the same `uri`.
  3. Delete `signTime`, `lastSigned` and `signMu`; callers take `t := l.now()` directly. Remove the tests that asserted the per-second wait (`signtime_test.go` keeps only what still applies; delete the file if nothing does).
- **Don't:** touch the server code, `reqsign`, the replay cache, the skew window, `PollRetryDelay` or the enroll request (unsigned); add a header; change any response handling beyond using `uri`.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Telefondan arka arkaya verilen komutlar tahtaya daha hızlı ulaşıyor.`
- **Acceptance:** `nonce_test.go`: `TestWithNonceQuerySeparator` (`/a` → `/a?n=…`, `/a?x=1` → `/a?x=1&n=…`, 16 characters, base64url alphabet), `TestWithNonceUnique` (1000 calls, no duplicate). `transport_test.go`: `TestSameSecondRequestsDoNotWait` (fake clock frozen: two polls with the same cursor and two identical events bodies are sent without waiting and with different signatures), `TestClockRollbackNoDuplicateSignature` (the P-26 sequence 100 → 103 → 100 with identical request A: signatures differ), `TestSignedURIEqualsRequestURI` (the fake server compares `r.URL.RequestURI()` with what was signed for poll, events, material GET and report POST). `boardauth_test.go`: `TestNonceQueryAcceptedAndReplayStillRejected` (a request with `n=` is accepted once and the identical replay is rejected 401). `go test -race -count=1 ./internal/board/ ./internal/server/ ./internal/e2e/`, Linux vet, full gate `Hepsi geçti.`.
- **Kanıt:** D76 acceptance tests, board/server/e2e race tests, Linux vet and full `pnpm check` passed (`Hepsi geçti.`).

### Audit 2026-11-01-02 — D74: send flow states the teacher can trust [x]
- **Why:** audit 2026-11-01-02 on the real phone screens (390 px, demo link): (1) while a large file is being read and hashed the line already says "Gönderiliyor… %0"; (2) when the server already has the file (`dedup`) the line stays at "%0" until the board reacts, as if nothing moved; (3) after the upload, if the board is not online the line stays "Gönderiliyor… %100" for ever with no hint; (4) the zoom buttons' screen-reader labels are bare numbers ("1.5"); (5) Bag rows have no time although DESIGN.md §7.3 asks for "name and time".
- **Files (only these):** `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/upload.ts`, `apps/kumanda/src/send/upload.test.ts`, `apps/kumanda/src/send/bag.ts`, `apps/kumanda/src/send/bag.test.ts`, `apps/kumanda/src/App.tsx`, `packages/theme/src/strings.ts`.
- **Technique — apply literally:**
  1. `strings.send`: add `preparing: 'Hazırlanıyor…'` and `waitingBoard: 'Dosya hazır. Tahta bağlanınca açılacak.'`; `strings.content`: add `zoomIn: 'Yakınlaştır'`, `zoomOut: 'Uzaklaştır'`, `prevPage: 'Önceki sayfa'`, `nextPage: 'Sonraki sayfa'`.
  2. `Send.tsx` phase type becomes `'idle' | 'preparing' | 'uploading' | 'waiting' | 'opened'`. In `choose()` set `'preparing'` (not `'uploading'`) before `prepareFile`; `transmit()` keeps setting `'uploading'`. `statusText`: `phase === 'preparing'` → `strings.send.preparing` (checked right after the `opened` branch). The progress bar stays only for `'uploading'`.
  3. `upload.ts`: in the `dedup` branch call `onProgress(100)` before returning. Test `dedup reports full progress`.
  4. `SendPanel` gets a new prop `status: LinkStatus` (pass `status` from `LiveTab`). When `phase === 'waiting'`, no `incoming` status for the active material and `status !== 'board-online'` → `strings.send.waitingBoard` instead of the uploading text.
  5. Content controls: page buttons `aria-label={strings.content.prevPage}` / `{strings.content.nextPage}`; zoom buttons `aria-label={strings.content.zoomOut}` / `{strings.content.zoomIn}`.
  6. `BagItem` gets `sentAt: number` (ms). `App.tsx` `onSent` passes `{ ...item, sentAt: Date.now() }` (SendPanel builds the item without it: type the `onSent` parameter as `Omit<BagItem, 'sentAt'>`). In `BagPanel`, replace the badge `<span className={'k-badge …'}>…</span>` with `<span className="k-bag-meta">` + that same badge + `<time className="k-bag-time">{new Date(item.sentAt).toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' })}</time></span>`. Do not change any class name or CSS (Claude styled `.k-bag-meta`/`.k-bag-time` already). Reopen keeps the original `sentAt`.
- **Don't:** touch `app.css`; add other strings; change upload limits or the ticket flow.
- **Acceptance:** `upload.test.ts` `dedup reports full progress`; `bag.test.ts` `keeps sentAt when a reopened item gets a new material id`; kumanda tests, typecheck, full gate. `[~] visual check pending (Claude)`.
- **Evidence:** 2026-11-01 D74: both named regressions failed before implementation and passed afterward; 56 kumanda tests, TypeScript and the full gate passed (`Hepsi geçti.`). Plain existing markup and CSS only; visual verification remains [~] for Claude.

### Audit 2026-11-01-02 — D75: the guard allows the approved web-address opener in one file only (P-24) [x]
- **Why:** P-24. AGENTS.md §6.5 allows a user-approved http/https address to open in the board's browser (card 2.7), but `scripts/guards.mjs` and `scripts/audit.mjs` forbid the word `xdg-open` everywhere. **The user approved this narrow exception on 2026-11-01** (audit question: "Tarayıcıda, dar istisna"), which is the permission §6.15 requires to change these two protected files.
- **Files (only these):** `scripts/guards.mjs`, `scripts/audit.mjs`.
- **Technique — apply literally:**
  1. `guards.mjs`, the §6.5 loop: keep the same files and pattern, but for the single path `apps/sahne/src-tauri/src/link.rs` test the file text with every line `std::process::Command::new("xdg-open")` removed first (`text.replaceAll('std::process::Command::new("xdg-open")', '')`), and additionally `fail('§6.5 xdg-open', 'apps/sahne/src-tauri/src/link.rs: tam bir kez Command::new("xdg-open") olmalı')` when that file exists and the literal occurs more than once. Every other file is checked exactly as today.
  2. `audit.mjs`, inside the rule loop: `if (rule.startsWith('§6.5') && file === 'apps/sahne/src-tauri/src/link.rs' && /std::process::Command::new\("xdg-open"\)/.test(text) && !/shell\.open\(|open::that|UseShellExecute/.test(text)) continue`.
- **Don't:** loosen the rule for any other path, pattern or file type; touch the PDF/image hand-off ban.
- **Acceptance:** a scratch check (not committed) shows: `xdg-open` in `apps/sahne/src/x.ts` still fails the guard; one `std::process::Command::new("xdg-open")` in `link.rs` passes; two in `link.rs` fail. Write the three results in the log. Full gate.
- **Evidence:** 2026-11-01 D75: scratch guard tests (not committed) confirmed other file rejected, one exact link.rs call accepted and two rejected; a mixed opener was also rejected. Audit-loop scratch checks confirmed the same single-file exception. Both JS syntax checks and the full gate passed (`Hepsi geçti.`); all other viewer bans stayed unchanged.

### Audit 2026-11-01-01 — D73v [C]: three visual fixes on the phone (Claude) [x]
- **Why:** visual audit of 2026-11-01 on the real phone screens (390 px): (1) on the "Tahtadaki kodu okut" screen the yellow ruler crosses the viewfinder corners; (2) on the Live tab the running timer is shown twice — on the board preview as `2:58` and below it in a ring as `02:58` — two formats for one value, and a large empty gap above the buttons; (3) every timer tile in Tools repeats the subtitle "Sayaç" under "1 dk sayaç", which says nothing new.
- **Owner:** Claude (AGENTS.md point 8; theme and presentational components only).
- **Do:** move the ruler below the viewfinder with one row of grid space; show the remaining time once (the board preview) and use the freed space for the controls, or keep the ring as a progress ring of the same `m:ss` value — decided in DESIGN.md §7 before coding; replace the tile subtitle with a useful line from strings ("Tahtada geri sayım") or remove it.
- **Acceptance:** screenshots at 390 px before/after in the log; full gate.

### Audit 2026-10-31-13 — D50: a longer poll hold would mark a healthy board offline [x]
- **Why:** `controllerBoardOnline` calls a board online only if `last_seen_at` is at most 60 s old, `last_seen_at` is written at most every 30 s (D16), and `TP_POLL_HOLD` may be set up to 110 s ("tuned after the field measurement"). With a hold above ~25 s an idle, healthy board looks offline and every phone intent gets `shell_offline`.
- **Files (only these):** `internal/server/controller.go`, `internal/server/controller_online_test.go` (new).
- **Technique — apply literally:** in `controllerBoardOnline` replace `<= 60` with `<= int64(max(60*time.Second, s.cfg.PollHold+40*time.Second)/time.Second)` (40 s = the 30 s write throttle + 10 s margin).
- **Acceptance (amended by P-23, 2026-11-01):** with `PollHold` 25 s: last seen 65 s ago online, 66 s offline; with 90 s: 130 s online, 131 s offline. `go test -race ./internal/server/`, full gate.
- **Evidence:** 2026-11-01 D50: red regression at 25 s/65 s and 90 s/130 s, green all four online/offline boundaries after the prescribed formula; server Go race passed; full gate ended `Hepsi geçti.`.

### Audit 2026-10-31-14 — D51: the automatic self-test also reports the clock and the vault [x]
- **Why:** Monday's first real install (2 Nov) is judged by the automatic self-test report (`selftest.go` → `POST /v1/board/report`). It checks version, server, shell, Office and media, but not the two things most likely to break on a real board: the clock difference to the server (D46) and whether the session user can read the vault after the switch from `DynamicUser` to the static `tahtapilot` user (otherwise every sent file fails on the stage although the daemon downloaded it).
- **Depends on:** D46 (offset).
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/board/daemon.go`, `internal/board/transport.go`, `internal/server/report.go`, `internal/server/report_test.go`.
- **Technique — apply literally:**
  1. `transport.go`: `func (l *LongPoll) ClockOffset() (time.Duration, bool)` returns `offset, clockKnown` under `mu`.
  2. `selftestRunner` gains `clock func() (time.Duration, bool)` and `vaultDir string`. `daemon.go` sets `clock` to a closure that returns `(0, false)` until `carrierReady` is closed and `carrier.ClockOffset()` afterwards, and `vaultDir: filepath.Join(d.Cfg.StateDir, "vault")`.
  3. After the `server` check, add `clock`: known → passed, detail `fmt.Sprintf("%+d ms", offset.Milliseconds())`; unknown → failed, detail `"no server time"`.
  4. After `media`, add `vault`: `os.MkdirAll(vaultDir, 0o755)`; `real, err := filepath.EvalSymlinks(stateDir)`; passed when `err == nil`, `real` has no path element `private`, and both `stateDir` and `vaultDir` have the mode bits `0o005` set; detail `"readable by the session"` or `"state directory not readable by the session"`.
  5. `report.go`: `validBoardReport` also accepts the names `clock` and `vault` (limit of 8 checks unchanged).
- **Deploy order:** server first (an old server rejects the two new names with 400).
- **Acceptance:** `selftest_test.go`: report has 7 checks in the order version, server, clock, shell, office, media, vault; `clock` failed when unknown and `+1500 ms` for 1.5 s; `vault` failed for a 0700 state directory and for a state directory reached through a `private` symlink (temp dirs), passed for 0755. `report_test.go`: `clock` and `vault` accepted, `other` rejected. `go test -race ./internal/board/ ./internal/server/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D51: red/green seven-check report, known/unknown clock, vault permissions and symlink tests, server allowlist, board/server Go race (-count=1), Linux vet and full gate `Hepsi geçti.` Real ETAP 23 vault permission check remains [~].

### Audit 2026-10-31-14 — D52: the server writes field measurements for the gate (ack time, breaks) [x]
- **Why:** Kapı 1 asks for numbers from the real classroom — ack p95 < 1 s, a 40-minute lesson without a break (or breaks that heal within 5 s), phone to control < 3 s — and AGENTS §6.19 forbids asking the teacher to measure anything. Today nothing records them. The server sees every intent, ack and reconnect, so it logs them; Claude reads the server journal (read-only) after the test.
- **Files (only these):** `internal/server/hub.go`, `internal/server/controller.go`, `internal/server/boardauth.go`, `internal/server/server.go`, `internal/server/field_metrics_test.go` (new).
- **Technique — apply literally:** every line uses `s.log.Info` with the message prefix `field ` and the key `board` = the first 8 characters of the board id (never device ids, names or IPs).
  1. `controllerPending` gains `sentAt time.Time` and `kind string`; `track(c, id, kind string)` stores `h.server.now()` and the intent type (`controller.go` passes `env.Type`). In `Publish`, for an ack that matches a pending entry: log `"field ack"` with `type`, `ms` (`now - sentAt` in milliseconds) and `ok` (the ack's `ok`), then delete the entry so a repeated ack is not counted twice.
  2. `Server` gains `fieldMu sync.Mutex` and `boardSeen map[string]time.Time` (initialised in `New`). In `withBoardAuth`, right after the replay check accepted the request: under `fieldMu`, if a previous time exists and `now - previous > s.cfg.PollHold + 15*time.Second`, log `"field board gap"` with `s` (whole seconds); then store `now`.
  3. `controllerHub` gains `gone map[string]time.Time` (device id → when its socket closed). `detach` stores `h.server.now()` for `c.deviceID`. In `handleControllerWS`, after `ready` was sent: log `"field phone ready"` with `ms` = time since the WebSocket was accepted; and if `gone[deviceID]` is set and less than one hour old, log `"field phone gap"` with `ms` and delete the entry.
- **Don't:** store metrics in the database; log device ids, names, IPs or intent arguments; change any response.
- **Acceptance:** `field_metrics_test.go` with a JSON `slog` handler on a buffer (set `s.log` in the test, same package) and a fake clock: one `field ack` with `type` and `ms` for a tracked intent, none for a second identical ack; `field board gap` for two authenticated board requests 45 s apart with `PollHold` 25 s, none at 35 s; `field phone gap` on a reconnect of the same device 20 s after its socket closed. `go test -race ./internal/server/`, full gate.

- **Evidence:** 2026-10-31 D52: red/green JSON slog tests for exactly one ACK log, 35/45 s board gap threshold and 20 s phone reconnect; `go test -race -count=1 ./internal/server/`, Linux vet and full gate `Hepsi geçti.` The existing replaced-socket test was synchronized with the new detach timestamp to keep the race check clean; Monday live measurements remain [~].

### Audit 2026-10-31-14 — D53: an update installs in the middle of a lesson [x]
- **Why:** Every code commit on `main` becomes a release, and the board checks every 2 minutes and at once on the server's signal (`tahtapilot-update.timer`, `.path`). The install restarts the daemon, and the new daemon version restarts the stage (`shouldRestartShell`), so whatever the teacher shows disappears for a while — in the middle of a lesson, and on Monday in the middle of the field test whenever a card is committed. Kapı 1 asks for a 40-minute lesson without a break.
- **Decision (Claude):** while a phone holds control of the board, an update waits; it never waits longer than 12 hours. "Holds control" is what the board already sees: the last `system.controller` notice carried a name and no `lease.end` followed.
- **Files (only these):** `internal/board/status.go`, `internal/board/status_test.go`, `internal/board/link.go`, `internal/board/link_test.go`, `internal/board/daemon.go`, `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:**
  1. `status.go`: `type useTracker struct { mu sync.Mutex; inUse bool; changed chan struct{} }` with `func (u *useTracker) Set(v bool)` (stores; on a change sends to `changed` without blocking, buffer 1) and `Get() bool`. `WriteStatus(path, at, inUse bool)` adds `"inUse"` to the JSON. `runStatus` takes the tracker, writes on its 30 s ticker **and** whenever `changed` fires.
  2. `link.go`: `link` gains `use *useTracker` (nil-safe). In `deliver`, for an intent of type `system.controller`: decode `args` into `` struct{ Name *string `json:"name"` } ``; `Name != nil` → `Set(true)`, `null` → `Set(false)`. For a forwarded intent of type `lease.end`, and in the `release` frame case of `OnShellFrame`, `Set(false)`.
  3. `daemon.go`: create one tracker, pass it to `runStatus` and to `link`.
  4. `updater.go`: `State` gains `` DeferredSince string `json:"deferredSince,omitempty"` ``. In `checkRelease`, after the rollout check and before `cachePrevious`: read `u.StatusPath`; if it decodes with `inUse == true` and `now - at <= 120 s`, and `DeferredSince` is empty or less than 12 hours old → set `DeferredSince` (RFC 3339, only if empty), `LastResult = "deferred-in-use"`, return nil. Clear `DeferredSince` whenever the round installs, rolls back or finds the board up to date.
- **Don't:** look at the scene or content; touch the server; change the timer or path units.
- **Acceptance:** `status_test.go`: `inUse` in the JSON, immediate write on a change. `link_test.go`: `system.controller` with a name → in use, `null` → not, `lease.end` and `release` → not. `updater_test.go`: in use and fresh → `deferred-in-use`, nothing downloaded; status older than 120 s → installs; deferred for more than 12 h → installs; `DeferredSince` cleared after install. `go test -race ./internal/board/ ./internal/update/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D53: red/green status, controller events and updater acceptance (fresh/stale status, 12-hour cap, install/up-to-date/rollback state reset); board/update Go race (-count=1), Linux vet and full gate `Hepsi geçti.` Real ETAP 23 lesson verification remains [~].

### Audit 2026-10-31-15 — D54: remote test cycle — the self-test report always arrives and can be asked for again [x]
- **Why:** The user installs the package once, leaves the board on and tests from home: push → release → the board updates itself → the self-test reports. Checked end to end on 2026-10-31 (real server and daemon binaries, fake shell): the report arrives and is stored. Three gaps remain for remote work: (1) the board gives up after 10 attempts (about 4 minutes) and only tries again at the next daemon start, so a short network outage after an update loses the report for that version; (2) a test can only be repeated by publishing a new release; (3) the report is only in the server database, which needs a database tool on the server to read.
- **Depends on:** D46 (`clock=1` marks a board that understands new poll fields).
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/board/daemon.go`, `internal/board/transport.go`, `internal/protocol/board.go`, `internal/server/poll.go`, `internal/server/report.go`, `internal/server/report_test.go`, `internal/server/selftest_request_test.go` (new), `infra/vps/README.md`.
- **Technique — apply literally:**
  1. **Delivery never gives up:** in `selftestRunner.run`, replace the 10-attempt loop by a loop that retries until success or `ctx` ends, waiting `PollRetryDelay(min(attempt, 5), rand.Float64())` between attempts (so at most ~30 s). The marker is still written only after a delivered report.
  2. **Ask again:** the server stats `filepath.Join(filepath.Dir(s.cfg.DBPath), "selftest-request")` on every poll that carries `clock=1`; if it exists, the poll response gets `` Selftest int64 `json:"selftest,omitempty"` `` = its modification time in Unix seconds (`PollResponse` gains the field). The board (`LongPoll.OnSelftest func(int64)`, called after a verified 200 when `Selftest > 0`) passes it to the daemon; the daemon stores the last handled value in `<StateDir>/selftest-request.json` (`{"handled":<n>}`, 0600) and, when a larger value arrives, runs the self-test once more **ignoring the version marker**. At most one self-test runs at a time; a request that arrives during a run is handled after it.
  3. **Readable report:** after storing a report, `handleBoardReport` logs `s.log.Info("field selftest", "board", <first 8 characters of the board id>, "version", v, "failed", <comma-separated names of failed checks, empty if none>)`.
  4. `infra/vps/README.md`: a short section "Uzaktan öz test" with the one command `sudo -u tahtapilot touch /var/lib/tahtapilot-server/selftest-request` and `journalctl -u tahtapilot-server | grep field` to read results.
- **Acceptance:** `selftest_test.go`: delivery keeps retrying past 10 failures and writes the marker after the first success (fake report and sleep); a larger `selftest` value runs again with an unchanged version, an equal value does not. `selftest_request_test.go`: no file → no field; file → `selftest` equals its mtime; without `clock=1` never present. `report_test.go`: the `field selftest` log line (JSON `slog` handler). `go test -race ./internal/board/ ./internal/server/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D54: red/green signed poll request, 13-attempt delivery, queued repeat and durable marker, cancellation, JSON field journal; concurrent request race repeated 10 times, full board/server Go race (-count=1), Linux vet, complete gate `Hepsi geçti.` Real ETAP 23 remote test remains [~].

### Audit 2026-10-31-21 — D62: empty releases, technical release notes and a frozen release page [x]
- **Why (user, 2026-10-31: "sürüm numarası sürekli artıyor ama sürümün kendisi hiç değişmiyor gibi"):** three faults. (1) The `release` job skips only `docs/*`, `*.md`, `.context7/*`, `.talvora/*`; a test-only commit (B1, `ceb5712`, only `internal/board/selftest_test.go`) became release 0.098 with no product change, and every board reinstalled it. (2) Release notes are commit subjects ("Öz test işaretçisi kontrolü kararlı hâle getirildi") that mean nothing to a teacher. (3) The page's "Sürümler" table reads `docs/release-page/CHANGELOG.md`, which was never filled, so the public page shows "Henüz sürüm yok." under "Son sürüm: 0.098".
- **User decisions (2026-10-31):** a commit that changes nothing in the product makes no release; release notes come from a Turkish `Sürüm notu:` line Claude writes in each card; the page's release table fills itself from the published releases.
- **Files (only these):** `.github/workflows/ci.yml`, `cmd/tp-release/page.go`, `cmd/tp-release/page_test.go`, `cmd/tp-release/main.go` (the `page` flags), `docs/release-page/CHANGELOG.md` (delete).
- **Technique — apply literally:**
  1. `release` job, step "Check changed files and commit type": extend the skip pattern to `docs/*|*.md|.context7/*|.talvora/*|*_test.go|*.test.ts|*.test.tsx) ;;`. Nothing else in that step changes.
  2. Step "Write release notes": replace the loop body so that for each revision of `git rev-list "$RANGE"` (still skipping `Card: P-<n>` commits) it collects the lines of `git show -s --format=%B "$revision"` that match `^Sürüm notu: (.+)$` and prints `- <text>` for each, skipping a text already printed, at most 20 lines. If no line was printed, print exactly `- Küçük düzeltmeler ve iyileştirmeler.` The trailing `Kaynak:` line stays.
  3. `tp-release page`: replace `-changelog <file>` with `-releases <file>`, a JSON array of `{"tagName":"v0.098","publishedAt":"2026-10-31T12:34:40Z","body":"…"}` objects. HISTORY → same table `| Sürüm | Tarih | Yenilikler |`, at most 10 rows, newest version first (`update.CompareVersion` on the tag without `v`; skip tags that do not match `^v[0-9]+\.[0-9]{3}$`). Row text = the body lines that start with `- ` (prefix removed), joined with `; `, cut to 160 characters with `…` as today. Date = `publishedAt` converted to `time.FixedZone("TRT", 3*60*60)`, in the existing Turkish date format. An empty array keeps the template content. LATEST and everything outside the two markers stay exactly as today.
  4. `release-page` job: before rendering, `gh release list --repo bingoweb/tahtapilot-releases --limit 10 --json tagName --jq '.[].tagName'`, then for each tag `gh release view "$tag" --repo bingoweb/tahtapilot-releases --json tagName,publishedAt,body`, combined with `jq -s '.'` into `$RUNNER_TEMP/tp-releases.json`; pass `-releases "$RUNNER_TEMP/tp-releases.json"` instead of `-changelog …`. Delete `docs/release-page/CHANGELOG.md`.
- **Don't:** change version numbering (`nextVersion`), signing, the manifest, the release title, the LATEST line or any Turkish wording of the template; write anything back into this repository from CI.
- **Acceptance:** `page_test.go`: `TestPageHistoryFromReleases` (11 releases → 10 rows, newest first; `v0.100` sorts above `v0.099`; a tag `v1.2` is skipped; `publishedAt` `2026-10-31T22:30:00Z` shows `1 Kasım 2026`; long text cut with `…`; the `Kaynak:` line is not part of the row), `TestPageHistoryEmptyKeepsTemplate`; existing LATEST and outside-marker tests unchanged. `bash -n` on every changed `run:` block (extract them to temp files as in 1.18b's evidence). Go race for `./cmd/tp-release/`, full gate. Claude checks the first real release and page on GitHub.
- **Evidence:** 2026-10-31 D62: red/green new page-history tests, preserved LATEST/outside markers, Go release race, YamlDotNet validation, `bash -n` on all three updated `run:` blocks and full gate `Hepsi geçti.` Live release and public page remain [~] for Claude.

### Audit 2026-10-31-20 — D59: a board whose clock runs fast spins the CPU while signing [x]
- **Why:** `signTime` (D42) waits with `wait := min(time.Until(time.Unix(last+1, 0)), time.Second)`. `time.Until` uses the board's raw local clock, but `last` is in the corrected clock (`l.now()` = local + D46 offset). On a board whose clock is ahead of the server (negative offset — common on MEB boards, the reason D46 exists) the wait is ≤ 0, the timer fires at once and the loop spins until the corrected second changes: up to one second of busy CPU for every repeated request on the same path (download retries, invite, send).
- **Files (only these):** `internal/board/transport.go`, `internal/board/signtime_test.go`.
- **Technique — apply literally:** inside the loop of `signTime` replace the `wait :=` line with
  ```go
  wait := min(max(time.Unix(last+1, 0).Sub(t), time.Millisecond), time.Second)
  ```
  (`t` is the corrected time the loop just checked). Nothing else in `signTime` changes.
- **Don't:** change the signature format, the per-path map, the mutex, `now()` or the clock correction.
- **Acceptance:** `signtime_test.go`: `TestSignTimeFastBoardClockDoesNotSpin` — a `LongPoll` with `offset = -10 * time.Minute` and `Now` = a wrapper around `time.Now` that counts its calls; two `signTime` calls on the same path → the second returns a later second than the first, and `Now` was called at most 5 times during the second call (a spin calls it thousands of times). Red before, green after. `go test -race ./internal/board/`, Linux vet, full gate.
- **Evidence:** 2026-11-01 D59: regression red (2,268,356 reads), then green after the exact one-line change. Uncached board Go race, Linux vet and full gate `Hepsi geçti.` Real ETAP 23 verification remains in the D42 field queue.

### Audit 2026-10-31-20 — D60: an old playback promise can pause the next file [x]
- **Why:** D40 sends `content.pause` when `play()` rejects with `NotAllowedError` or `AbortError`. `AbortError` also comes from a play promise that was overtaken: the teacher pauses quickly, or opens another file and the old `ContentStage` (keyed by `materialId`) unmounts. The old effect's `catch` still runs and dispatches `content.pause` (or `setError(true)` on an unmounted component) for a scene that is no longer its own — an extra intent and a stray state change for the new file.
- **Files (only these):** `apps/sahne/src/content/ContentStage.tsx`.
- **Technique — apply literally:** in the playback `useEffect` (the one with `element.play()`), start with `let live = true`, wrap the body of the `catch` callback in `if (!live) return` as its first line, and end the effect with `return () => { live = false }`. `element.pause()` for `!scene.playing` stays as it is. `playFailure` and its tests do not change.
- **Don't:** change `playFailure`, the media `onError`/`onEnded` handlers, the dependency list or any markup.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Bir videodan başka bir dosyaya hızlıca geçince yeni dosya artık kendiliğinden duraklamıyor.`
- **Acceptance:** sahne tests, tsc, full gate. `[~] visual check pending (Claude)` is not needed (nothing visible changes); write `Visual: none` in the log.
- **Evidence:** 2026-11-01 D60: red/green delayed playback checks (stale abort/pause and stale error ignored; active cases retained), 44 Sahne tests, TypeScript and full Go-race gate all passed (`Hepsi geçti.`). Visual: none.

### Audit 2026-10-31-20 — D61: the self-test reports "no answer from the stage" when the files were never prepared [x]
- **Why:** In `runWithForce` the `stage` detail stays `no answer from the stage` when the vault or the Office PDF failed and the files were never written, or when `sendStage` itself failed. A remote reader then looks for a stage problem although the cause is the vault or Office (already reported as their own checks).
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/board/selftest_linux_test.go` (new; `//go:build linux`, because `syscall.Umask` does not exist on Windows).
- **Technique — apply literally:** after the preparation loop, `if !prepared { stageDetail = "test files not prepared" }`. When `r.sendStage(...)` returns an error, set `stageDetail = "stage not connected"`. The success detail and the timeout detail (`no answer from the stage`) stay as they are; vault cleanup stays unconditional.
- **Acceptance:** `selftest_test.go`: a failing `convert` (no PDF) → `stage` failed with detail `test files not prepared` and `sendStage` never called; a `sendStage` returning an error → detail `stage not connected`; existing stage tests unchanged. `go test -race ./internal/board/`, Linux vet, full gate.
- **Evidence:** 2026-11-01 D61: red/green tests for unprepared files and stage send failure; stage success and timeout regressions, board Go race, Linux vet and full gate all passed (`Hepsi geçti.`); vault cleanup remained unconditional.

### Audit 2026-10-31-22 — D63: a failed self-test marker write waits for the next request (P-21 root cause) [x]
- **Why (P-21, P-22 finding 1, verified by Claude):** On Windows `os.Rename` onto a file fails with "access denied" while another handle reads that file (scratch check: 663 of 2000 renames failed while a loop read the target). `TestSelftestRequestArrivingDuringRunIsQueued` polls `selftest-request.json` every 5 ms while the coordinator renames its new marker over it; when the rename loses, `selftestCoordinator.run` logs (with `log=nil`: nothing) and `continue`s to wait for a new `wake`, which the test never sends. A longer deadline (B1) cannot help. On the board (Linux) the next poll re-sends the request, but a transient write error should not need one.
- **Files (only these):** `internal/board/daemon.go`, `internal/board/selftest_test.go`.
- **Technique — apply literally:**
  1. `daemon.go`: add `var writeMarkerFile = identity.WriteFileAtomic` (package level, beside `selftestCoordinator`) and
     ```go
     // writeHandled retries briefly: on Windows a rename fails while another
     // handle reads the target (P-21).
     func writeHandled(ctx context.Context, path string, n int64) error {
     	data, err := json.Marshal(struct {
     		Handled int64 `json:"handled"`
     	}{Handled: n})
     	if err != nil {
     		return err
     	}
     	for attempt := 0; ; attempt++ {
     		err = writeMarkerFile(path, append(data, '\n'), 0o600)
     		if err == nil || attempt == 9 {
     			return err
     		}
     		select {
     		case <-ctx.Done():
     			return ctx.Err()
     		case <-time.After(50 * time.Millisecond):
     		}
     	}
     }
     ```
  2. In `run`, replace the `json.Marshal` + `identity.WriteFileAtomic` block after a successful `runWithForce` with `err := writeHandled(ctx, path, n)`; the existing `if err != nil { … log … continue }` and `stored.Handled = n` stay.
- **Don't:** change B1's 10 s deadline or the 5 ms polling in the existing test; touch `selftest.go` or `identity`; add a retry of the whole self-test.
- **Acceptance:** `selftest_test.go`: `TestSelftestHandledMarkerRetriesWrite` — replace `writeMarkerFile` (restore with `t.Cleanup`) by a wrapper that fails the first 3 calls, then calls `identity.WriteFileAtomic`; one request → the marker holds that value. Red before, green after. On Windows: `go test -race -count=20 -run "TestSelftestRequestArrivingDuringRunIsQueued|TestSelftestHandledMarkerRetriesWrite" ./internal/board/` green; then `go test -race -count=1 ./internal/board/`, Linux vet, full gate.
- **Evidence:** 2026-11-01 D63: red/green injected write failure test; 20 repeat Windows race checks, uncached board Go race, Linux vet and full gate `Hepsi geçti.` An unrelated parallel daemon temporary-directory cleanup flake was recorded in STATUS for Claude.

### Audit 2026-10-31-22 — D64: tooling-only commits still publish; the page shows empty releases and a UTC date (P-22 findings 2 and 3) [x]
- **Why (verified on GitHub):** release 0.100 was built from D62 (`b3f35d4`), which changed only CI, `cmd/tp-release` and tests — every board reinstalled an unchanged product. The skip list is a deny list, so anything not listed (`.github/`, `cmd/tp-release/`, `scripts/`, `tools/`) counts as product. The page's table now shows three rows of "Küçük düzeltmeler ve iyileştirmeler." in a row. LATEST takes the UTC date while HISTORY uses TRT, so a release published after 21:00 UTC shows two different days.
- **User decisions (2026-10-31):** only a product change makes a release; the page's table hides releases without a real note (they stay under GitHub Releases).
- **Files (only these):** `.github/workflows/ci.yml`, `cmd/tp-release/page.go`, `cmd/tp-release/page_test.go`.
- **Technique — apply literally:**
  1. Step "Check changed files and commit type": replace the `case` block inside the `while` loop with an allow list (tests and documents first):
     ```bash
     case "$path" in
       *_test.go|*.test.ts|*.test.tsx|*.md|docs/*|*/testdata/*) ;;
       apps/*|packages/*|internal/*|contracts/*|packaging/*|cmd/tahtapilotd/*|cmd/tahtapilot-update/*|cmd/tahtapilot-server/*|cmd/tahtapilot-server-update/*|cmd/tp-netprobe/*|tools/etap-spike/fixtures/content/*|go.mod|go.sum|package.json|pnpm-lock.yaml|pnpm-workspace.yaml|tsconfig.base.json)
         publish=true; break ;;
     esac
     ```
  2. `pageHistory`: after collecting `bullets` of a release, skip the release when `bullets` is empty or is exactly `["Küçük düzeltmeler ve iyileştirmeler."]`. Do this **before** the 10-row cut (filter first, then sort and cut). If nothing remains, return `""` (the template content stays).
  3. Step "Render and publish the public page": `gh release list … --limit 30` instead of `--limit 10`; `published=$(TZ=Europe/Istanbul date +%F)` instead of `date -u +%F`; for an existing release `published=$(TZ=Europe/Istanbul date -d "$(jq -r '.publishedAt' <<< "$release_json")" +%F)` instead of the `split("T")` line.
- **Don't:** change `nextVersion`, the release-note step, signing, the manifest, the template wording or the LATEST format.
- **Acceptance:** `page_test.go`: `TestPageHistorySkipsReleasesWithoutNotes` (2 real + 3 fallback-only + 1 without bullets → 2 rows; only fallback releases → template kept); existing page tests green. Scope dry run in the log (extract the step's `case` to a temp script, as P-22 did): `.github/workflows/ci.yml` → false, `cmd/tp-release/page.go` → false, `scripts/check.mjs` → false, `internal/board/selftest_test.go` → false, `internal/board/link.go` → true, `cmd/tahtapilotd/main.go` → true, `tools/etap-spike/fixtures/content/ornek.mp3` → true, `pnpm-lock.yaml` → true. `bash -n` on both changed `run:` blocks, Go race for `./cmd/tp-release/`, full gate. Claude checks the next real release and page.
- **Evidence:** 2026-11-01 D64: red/green release-history test (2 real, 3 fallback-only, 1 no bullets), Go release race, both changed YAML `run:` blocks pass `bash -n`, eight scope dry-run cases pass and full gate `Hepsi geçti.` Next live release/page check is [~] for Claude on Ubuntu.

### Audit 2026-10-31-22 — D65: the full gate says "Hepsi geçti." while the CI race test fails (P-22 finding 4) [x]
- **Why:** `scripts/check.mjs` runs plain `go test ./...`; CI runs `go test -race -count=1 ./...`. The D59 attempt had a green local full gate and a red race test.
- **Files (only these):** `scripts/check.mjs`.
- **Technique — apply literally:** the `go test` step gets `args: fast ? ['test', './...'] : ['test', '-race', '-count=1', './...']` and `name: fast ? 'go test' : 'go test -race'`. Nothing else changes.
- **Acceptance:** `node scripts/check.mjs --fast` shows `go test`; the full gate shows `go test -race` and ends `Hepsi geçti.` (with the long-command technique; note the new duration in the log).
- **Evidence:** 2026-11-01 D65: red/green gate configuration assertion; fast gate shows `go test` and passes; full gate shows `go test -race` (76.7 s), finishes in 93.8 s and ends `Hepsi geçti.`

### Audit 2026-10-31-22 — D66: Turkish text files are refused at random [x]
- **Why (verified in a scratch program):** `sniffOK` checks `.txt` with `utf8.Valid(head)` on exactly the first 512 bytes. When a two- or three-byte character (ş, ç, ğ, €) straddles byte 512, the cut makes the head invalid and the upload gets 415. With ordinary Turkish text about one file in four is refused.
- **Files (only these):** `internal/server/sniff.go`, `internal/server/sniff_test.go`.
- **Technique — apply literally:** replace the `txt` case with
  ```go
  case "txt":
  	text := head
  	if len(text) == 512 {
  		// The read may have cut the last character in half.
  		for i := 1; i < utf8.UTFMax && i <= len(text); i++ {
  			if utf8.RuneStart(text[len(text)-i]) {
  				if !utf8.FullRune(text[len(text)-i:]) {
  					text = text[:len(text)-i]
  				}
  				break
  			}
  		}
  	}
  	return utf8.Valid(text) && !bytes.ContainsRune(text, 0)
  ```
- **Don't:** accept other encodings (Windows-1254, UTF-16) or change any other signature.
- **Acceptance:** `sniff_test.go`: `TestSniffTxtCutCharacter` — 511 × `a` + `şçğ` cut to 512 bytes → true; 510 × `a` + `€x` cut to 512 → true; 511 × `a` + `0xff` → false; NUL still false. Red before, green after. Server Go race, full gate.
- **Evidence:** 2026-11-01 D66: red/green four-case `TestSniffTxtCutCharacter` (truncated Turkish UTF-8 accepted; invalid byte and NUL rejected), server Go race and full gate `Hepsi geçti.`; only the `txt` signature changed.

### Audit 2026-10-31-22 — D67: a cleanup error leaves a converted file "being prepared" forever [x]
- **Why:** In `materialQueue.process`, after a successful download and conversion, an error from `os.Remove(sourcePath)` or from `sweepVault` (an unrelated old file it cannot delete) returns before `notify(…, "ready", …)`. The file is ready in the vault, but the stage and the phone stay on "Dosya hazırlanıyor…" with no way out.
- **Files (only these):** `internal/board/material.go`, `internal/board/material_test.go`.
- **Technique — apply literally:** add `var sweepVaultFunc = sweepVault` and call it instead of `sweepVault` in `process`. In `process`: an `os.Chmod(finalPath, 0o644)` error → `_ = m.notify(ctx, n.MaterialID, "failed", "convert", "")` and return the error; an `os.Remove(sourcePath)` error → `m.log.Warn("material source cleanup failed")` (only if `m.log != nil`) and continue; a `sweepVaultFunc` error → `m.log.Warn("vault sweep failed")` (same guard) and continue. Then `notify(…, "ready", …)` as today.
- **Don't:** change download, retries, conversion, the vault limits or the notice format.
- **Acceptance:** `material_test.go`: with `sweepVaultFunc` replaced (restored by `t.Cleanup`) by one returning an error, a valid PDF material still ends with a `ready` notice. Red before, green after. Board Go race, Linux vet, full gate.
- **Evidence:** 2026-11-01 D67: red before the sweep injection hook, green after the literal cleanup/notify change; injected sweep failure preserves PDF and `[downloading ready]` notice. Board Go race, Linux vet and full gate `Hepsi geçti.`; visual status check pending (Claude).

### Audit 2026-10-31-22 — D68: a phone paired with two boards controls the wrong one [x]
- **Why (verified in code):** one phone has one key for every board. The controller socket picks the device row with the newest `approved_at`, and scanning a board that already knows the phone does not change that row. A teacher paired with class A and later with class B who scans A's code the next day controls B's board.
- **User decision (2026-10-31):** the board whose code the phone scanned last wins.
- **Files (only these):** `internal/server/pair.go`, `internal/server/controller.go`, `internal/server/controller_test.go`.
- **Technique — apply literally:** in `handlePairRedeem`, when the existing-device lookup succeeds (`err == nil`, status approved), inside the same transaction run `UPDATE devices SET approved_at = ? WHERE id = ?` with `now` and `existingID`; an error → 500 `internal` as the other statements. In `handleControllerWS` change the order to `ORDER BY devices.approved_at DESC, devices.rowid DESC LIMIT 1`. (PROTOCOL.md was updated by Claude.)
- **Don't:** add a column or migration; change the phone, the board, leases or the pairing statuses.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Bir telefon iki tahtayla eşleştiyse, en son kodunu okuttuğun tahtaya bağlanıyor.`
- **Acceptance:** `controller_test.go`: `TestControllerConnectsToLastScannedBoard` — boards A and B, the same key approved on A then on B (later `approved_at`); a new invite of A is redeemed → `approved`; the controller socket's `ready` carries A's board name. Red before, green after. Server Go race, full gate.
- **Evidence:** 2026-11-01 D68: red/green HTTP pairing and controller WebSocket test proved B was selected before the fix and A after the fix; server Go race and full gate passed (`Hepsi geçti.`). Visual check pending (Claude).

### Audit 2026-10-31-22 — D69: iPhone videos (.mov) can be sent [x]
- **Why:** a video picked from the iPhone gallery reaches the browser as `.mov` (QuickTime, H.264/AAC); the type list rejects it, so an iPhone teacher cannot send a video. The board already has `gstreamer1.0-plugins-good` (QuickTime demuxer) and `gstreamer1.0-libav`.
- **User decision (2026-10-31):** `.mov` is accepted as video.
- **Files (only these):** `packages/protocol/src/intents.ts`, any `packages/protocol/src/*.test.ts` that lists the extensions, `contracts/schema/intents.schema.json`, `internal/server/spool.go`, `internal/server/sniff.go`, `internal/server/sniff_test.go`, `internal/board/material.go`, `internal/board/material_test.go`, `apps/sahne/src-tauri/src/vault.rs`.
- **Technique — apply literally:** add `mov` after `webm` everywhere the video extensions are listed (`MATERIAL_EXTENSIONS.video`, the schema `ext` enum, `spoolExtensions`, `materialMedia` → `"video", "mov"`, `EXTENSIONS` in `vault.rs` → `("mov", "video")`). `sniffOK`: `case "mov": return len(head) >= 8 && (bytes.Equal(head[4:8], []byte("ftyp")) || bytes.Equal(head[4:8], []byte("moov")) || bytes.Equal(head[4:8], []byte("mdat")) || bytes.Equal(head[4:8], []byte("wide")) || bytes.Equal(head[4:8], []byte("free")) || bytes.Equal(head[4:8], []byte("skip")))`.
- **Don't:** transcode, add other extensions, or touch the phone (card 2.5 already lists `.mov`).
- **Acceptance:** `sniff_test.go`: a `ftyp qt  ` head and a `moov` head → true, a PDF head named `.mov` → false; `material_test.go`: `mov` → media `video`, final extension `mov`; the vault lookup test finds a `.mov` as `video`; contracts validation, protocol tests, cargo check, server/board Go race, full gate. `[~] field (Claude/user):` an iPhone video plays on the ETAP board after 2.5.
- **Evidence:** 2026-11-01 D69: red/green MOV signature, board mapping and Rust vault tests; protocol 37 tests, contracts, cargo check, server/board Go race and full gate `Hepsi geçti.`; physical ETAP 23 playback remains [~] after 2.5.

### Audit 2026-10-31-15 — D55: the self-test opens a PDF, a video and an audio file in the real stage [x]
- **Why:** For testing from home, "the daemon downloaded and converted the file" is not enough: the teacher sees what the stage (WebKit on the board) renders. The self-test today stops at the daemon (Office conversion, GStreamer decode). This card lets the stage itself open the test files from the vault — the same path a sent file takes — which also proves that the session can read the vault.
- **Depends on:** D51 (check list), D54.
- **Files (only these):** `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/board/ipc.go`, `internal/board/daemon.go`, `internal/server/report.go`, `internal/server/report_test.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `apps/sahne/src/content/selfTestProbe.ts` (new), `apps/sahne/src/content/selfTestProbe.test.ts` (new), `apps/sahne/src/StageWindow.tsx`.
- **Technique — apply literally:**
  1. Fixed material ids (22 characters, valid `MATERIAL_ID_PATTERN`): `selftestpdf00000000000`, `selftestvideo000000000`, `selftestaudio000000000`.
  2. Daemon, after the `office` check: keep the converted PDF (convert into the temp dir as today, then copy it before the temp dir is removed) and write into the vault (0644, atomic like `material.go`): `<pdf id>.pdf`, `<video id>.mp4` (from `ornek-h264.mp4`), `<audio id>.mp3` (from `ornek.mp3`). Send the shell `Frame{T: "selftest-stage"}` and wait at most 60 s for a shell frame `{"t":"selftest-stage-result","pdfPages":<int>,"video":<bool>,"audio":<bool>}` (route it from `OnShellFrame` to the runner through a channel). Add check `stage`: passed when `pdfPages > 0 && video && audio`; detail `"pdf <n> pages, video ok|failed, audio ok|failed"` or `"no answer from the stage"`. Remove the three vault files afterwards. New `Frame` fields: `` PdfPages *int `json:"pdfPages,omitempty"` ``, `` Video *bool `json:"video,omitempty"` ``, `` Audio *bool `json:"audio,omitempty"` ``.
  3. `report.go`: also accept the name `stage` (8 checks in total now: version, server, clock, shell, office, media, vault, stage).
  4. Stage: `ipcLink.ts` parses `{"t":"selftest-stage"}` (exactly that key). `selfTestProbe.ts` exports `async function runStageSelfTest(lookup, makeMedia, openPdf): Promise<{ pdfPages: number; video: boolean; audio: boolean }>` with injected dependencies for tests; in `StageWindow` it is called with `invoke('vault_lookup')`, `document.createElement`, and `createPdfBackend()` + `fetch(convertFileSrc(path))`. PDF: open and return `total` (0 on any error), destroy afterwards. Video/audio: element never attached to the page, `muted = true`, `preload = 'auto'`, `src = convertFileSrc(path)`; resolve `true` on `canplay`, `false` on `error` or after 20 s; then `removeAttribute('src')` and `load()`. Send `{"t":"selftest-stage-result",...}` with `sendToDaemon`. Nothing is drawn; the scene does not change.
- **Don't:** show anything on the board; change the board state; keep test files in the vault.
- **Acceptance:** Go: a fake shell answering the frame → `stage` passed with the detail; no answer → failed after the (shortened in test) timeout; vault files removed in both cases. TS: `selfTestProbe.test.ts` — all good → `{pdfPages: 2, video: true, audio: true}`; media `error` → false; 20 s timeout (fake timers) → false; missing vault entry → 0/false. `ipcLink.test.ts`: frame parsed, extra key rejected. `go test -race ./internal/board/ ./internal/server/`, Linux vet, sahne tests, full gate.
- **Evidence:** 2026-10-31 D55: red/green Go stage reply/timeout/cleanup and server `stage` report tests; Sahne media readiness/error/timeout/missing tests and strict IPC; board/server Go race, Linux vet, Sahne 40 tests, TypeScript and full gate `Hepsi geçti.`; real ETAP 23 field verification pending [~].

### Audit 2026-10-31-18 — D58: app releases install at once again, even during a lesson (ADR 0012 stands) [x]
- **Why:** D53 made a new TahtaPilot release wait while a phone holds control, which contradicts ADR 0012 ("install at once, no busy check"). Asked on 2026-10-31, the user confirmed ADR 0012: releases install immediately, even during a lesson. The in-use state itself stays — Pardus system updates (ADR 0013, D57) still wait for it.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:**
  1. Move the D53 status read out of `checkRelease` into `func (u *Updater) inUse() bool` (unchanged rule: status decodes, `inUse == true`, `at` at most 120 s old).
  2. In `checkRelease`, delete the whole deferral block and every `DeferredSince` assignment; delete the `DeferredSince` field from `State`. `checkRelease` no longer reads the status file except through `checkHealth` as before.
  3. In `Round`, replace `if state.LastResult != "deferred-in-use"` with `if !u.inUse()` around the `upgradeDependencies` call (dependency upgrades keep waiting during a lesson, D56).
  4. Keep `useTracker`, the `inUse` status field and D56's `initialInUse` on the board unchanged.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Yeni sürümler yayımlandığı anda bütün tahtalara kuruluyor.`
- **Acceptance:** replace the D53 updater tests: a newer release with a fresh `inUse: true` status **installs** (no `deferred-in-use`); `inUse()` true only for a fresh in-use status; `Round` skips `upgradeDependencies` when in use and runs it when not. The D56 updater test stays green. `go test -race ./internal/update/`, Linux vet, full gate.
- **Evidence:** 2026-11-01 D58: red/green in-use immediate install, freshness and dependency skip/run tests; updater Go race, Linux vet and full gate passed (`Hepsi geçti.`). Real ETAP field and visual checks pending (Claude/user).

### Audit 2026-10-31-17 — D57: silent, fully automatic Pardus system updates (ADR 0013) [x]
- **Why:** Almost no board in the school has ever received Pardus updates: teachers do not know how, and their accounts have no administrator password. `tahtapilot-update` already runs as root and reaches the Pardus/ETAP repositories, but only upgrades our six dependencies. User decision (2026-10-31, ADR 0013): install every Pardus update silently whenever the board is not under phone control; never reboot.
- **Depends on:** D49 (`dpkg --configure -a` in the runner allowlist), D55 (eight checks), D56 (board in-use state), D58 (`Updater.inUse()`).
- **Read:** ADR 0013, `internal/update/updater.go` (`Round`, `upgradeDependencies`, the D53 status read, `ExecRunner`), `internal/board/selftest.go`, `internal/server/report.go`, `packaging/debian/postinst`.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`, `internal/update/system_linux.go` (new), `internal/update/system_other.go` (new, `//go:build !linux`), `internal/board/selftest.go`, `internal/board/selftest_test.go`, `internal/server/report.go`, `internal/server/report_test.go`, `docs/PROTOCOL.md` (one line in the self-test check list if it lists checks).
- **Technique — apply literally:**
  1. Use the existing `func (u *Updater) inUse() bool` (D58); do not touch `checkRelease`.
  2. `State` gains `LastSystemAttempt string` and `LastSystemUpgrade string` (`omitempty`, RFC 3339). New constant `SystemStatusPath = "/var/lib/tahtapilot-update/system.json"`; `Updater` gains `SystemStatusPath string` and `FreeBytes func(path string) (uint64, error)` (`cmd/tahtapilot-update` is not changed: zero values fall back to the constant and to `systemFreeBytes`). `system_linux.go`: `systemFreeBytes` uses `syscall.Statfs` (`Bavail * Bsize`); `system_other.go` returns an error.
  3. Replace `upgradeDependencies` with `func (u *Updater) upgradeSystem(parent context.Context, state *State) error`, called from `Round` where `upgradeDependencies` is called today, without the surrounding `if !u.inUse()` (the function checks it itself). Remove `requiredDependencies` and `upgradeDependencies` (their packages are part of the system upgrade). Steps, in order:
     - return nil if `u.inUse()`;
     - return nil if `LastSystemUpgrade` is less than 24 h old, or `LastSystemAttempt` is less than 6 h old and newer than `LastSystemUpgrade`;
     - set `LastSystemAttempt = now`;
     - free space of `/` below 2 GiB → write the system status with result `low-disk`, return nil;
     - `ctx, cancel := context.WithTimeout(context.WithoutCancel(parent), 3*time.Hour)`;
     - `dpkg --configure -a`; `apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 update`; `apt-get -o DPkg::Lock::Timeout=600 -o Acquire::Retries=3 -o Acquire::http::Dl-Limit=2048 <aptConfOptions> -y upgrade --with-new-pkgs`; `apt-get clean`. The first failing step stops the round with result `failed` and its error.
     - on success `LastSystemUpgrade = now`, result `upgraded`.
  4. System status file (0644, atomic via `identity.WriteFileAtomic`): `{"at":"<RFC 3339>","result":"upgraded|failed|low-disk","rebootRequired":<true if /run/reboot-required exists>}`, written after every attempt that passed the 24 h / 6 h check.
  5. Self-test: after `stage`, add check `system` from `/var/lib/tahtapilot-update/system.json` (path as a `selftestRunner` field for tests): missing → failed, detail `"no system update yet"`; otherwise passed when `result == "upgraded"`, detail `"<result> <date> · restart pending"` (the suffix only when `rebootRequired`) or `"<result> <date>"`; failed for any other result with the same detail.
  6. `report.go`: accept the name `system`; raise the check limit from 8 to 9.
  7. Never run `dist-upgrade`, `full-upgrade`, `autoremove`, `reboot` or `shutdown`; `ExecRunner` keeps refusing every command except `dpkg-query`, `apt-get`, `systemctl` and the exact `dpkg --configure -a`.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Tahta, telefonla yönetilmediği zamanlarda Pardus güncellemelerini de sessizce kendisi kuruyor.`
- **Acceptance:** fake-runner tests: in use → no command; 24 h after success → no command; failure 2 h ago → no command, 7 h ago → runs; low disk → no apt command and `low-disk` status; success → the four commands in the exact order and arguments above, status `upgraded`, `LastSystemUpgrade` set; a failing `upgrade` → no `clean`, status `failed`; a cancelled parent context does not cancel the upgrade context (`WithoutCancel`). Self-test: the three `system` details. `report_test.go`: `system` accepted, nine checks accepted, ten rejected. `go test -race ./internal/update/ ./internal/board/ ./internal/server/`, Linux vet, full gate. Field: the first round on Monday's board after the release that contains this card — Claude reads the `system` check.
- **Evidence:** 2026-11-01 D57: fake-runner red/green upgrade timing, disk, command order, failure, cancellation; board system self-test and nine-check server validation; Go race (-count=1), Linux vet and full gate `Hepsi geçti.`. First real ETAP system round and ninth report check pending [~] Claude.

### Audit 2026-10-31-16 — D56: dependency upgrades also wait during a lesson; "in use" survives a daemon restart [x]
- **Why (audit of D53):** (1) `Round` still runs `upgradeDependencies` (`apt-get install --only-upgrade` of WebKitGTK, GStreamer and LibreOffice) after the release was deferred; upgrading WebKitGTK under a running stage can break the next web process it starts, i.e. the lesson. (2) The in-use tracker starts as "not in use" after every daemon start; if the board restarts during a lesson, the phone keeps its lease, no new `system.controller` arrives, and an update can install while the teacher works.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`, `internal/board/daemon.go`, `internal/board/status.go`, `internal/board/status_test.go`.
- **Technique — apply literally:**
  1. `Round`: call `upgradeDependencies` only when `state.LastResult != "deferred-in-use"` after `checkRelease`.
  2. `status.go`: `func initialInUse(snapshot []byte) bool` — true only if `snapshot` decodes as a JSON object whose `controller` is a JSON object (anything else, including errors, → false). `daemon.go`: before `runStatus`, read `<StateDir>/state.json` (`SnapshotFile`; ignore read errors) and `use.Set(initialInUse(data))`. A stale value is cleared by the server's `system.controller` `null` (queued `system.*` intents are delivered after a restart) or by the 12-hour cap.
- **Acceptance:** `updater_test.go`: deferred round → no `apt-get … --only-upgrade` call; up-to-date round → the call happens as today. `status_test.go`: `initialInUse` true for `{"controller":{"name":"A","since":"…"}}`, false for `{"controller":null}`, `{}`, invalid JSON. `go test -race ./internal/board/ ./internal/update/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D56: red/green deferred vs up-to-date dependency upgrade and 10 initial snapshot JSON cases; board/update Go race (-count=1), Linux vet and full gate `Hepsi geçti.` Real classroom ETAP 23 active-lease restart verification pending [~].

### Audit 2026-10-31-12 — D41: the QR view comes back after the teacher approves [x]
- **Why:** "Telefonla bağlan" from the menu opens the QR view for 3 minutes (`manualUntil`). The phone scans, the Yoklama card replaces the QR view, the teacher touches "Onayla" — and the QR view returns for the rest of the 3 minutes, so the teacher has to close it by hand right after pairing.
- **Files (only these):** `apps/sahne/src/StageWindow.tsx`.
- **Technique — apply literally:** in the `approval.decide` branch of `dispatch` (where `decisionFrame` is sent after `out.ack.ok`), also call `setManualUntil(null)`. Nothing else changes.
- **Acceptance:** tsc, sahne tests, full gate; Claude checks the flow on the board.
- **Evidence:** 2026-10-31 D41: focused red/green approval-decision branch check, Sahne 34 tests, TypeScript and complete gate `Hepsi geçti.`; visual check by Claude and real ETAP 23 acceptance remain [~].

### Audit 2026-10-31-12 — D42: two board requests in the same second look like a replay [x]
- **Why:** Board requests are signed with Ed25519 over method, path, Unix second and body (`reqsign.Sign`). Ed25519 signatures are deterministic, so the same bodiless request to the same path in the same second produces the identical signature, and the server's replay cache (`boardauth.go`, key = board + second + signature) answers 401. Concretely: a material download that breaks and is retried after 0.8–1.2 s (`PollRetryDelay`) can land in the same second; `receiveMaterial` treats the 401 as permanent (`errMaterialDownload`) and the file fails with "download". Opening the QR view twice within a second gets `invite-error` the same way.
- **Read:** `internal/reqsign/reqsign.go`, `internal/server/boardauth.go`, `internal/board/transport.go`, `material.go`, `invite.go`, `lease.go`, `forget.go`, `pairing.go`, `report.go` (every `reqsign.Sign` call).
- **Files (only these):** `internal/board/transport.go`, `internal/board/material.go`, `internal/board/invite.go`, `internal/board/lease.go`, `internal/board/forget.go`, `internal/board/pairing.go`, `internal/board/report.go`, `internal/board/signtime_test.go` (new), `internal/board/clock_test.go` (fixture clocks only, P-19).
- **Technique — apply literally:**
  1. `LongPoll` gains `signMu sync.Mutex` and `lastSigned map[string]int64` (key `method + " " + path`).
  2. `func (l *LongPoll) signTime(ctx context.Context, method, path string) (time.Time, error)`: under `signMu`, `t := l.now()`; while `t.Unix() <= lastSigned[key]`, release the lock, wait until the next whole second (`time.Until(time.Unix(lastSigned[key]+1, 0))`, at most 1 s, honouring `ctx`), lock and read `l.now()` again; then store `lastSigned[key] = t.Unix()` and return `t`.
  3. Every `reqsign.Sign(l.Identity.Private, M, path, l.now(), body)` in the files above uses `t, err := l.signTime(ctx, M, path)` instead of `l.now()` (on error return it like the surrounding code returns a context error). The server side does not change.
- **Don't:** weaken the replay cache; add a nonce header; change the signed canonical string.
- **Acceptance:** `signtime_test.go` with a fake clock: `two signatures for the same path never share a second` (two calls at the same fake time → the second waits and gets the next second), `different paths do not wait`, `a cancelled context returns its error`. `go test -race ./internal/board/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D42: red/green same-path, different-path and cancellation tests; P-19 frozen-clock fixtures advanced with fake server times; board Go race, Linux vet and full gate `Hepsi geçti.` Real ETAP 23 validation remains [~].

### Audit 2026-10-31-12 — D43: reloading the "Hazırsın" screen forgets an approved phone [x]
- **Why:** `tp.paired` is written only when the teacher touches "Derse başla". If the page is reloaded or closed on the "Hazırsın" screen (an approved device), the phone opens the scan screen again and needs a new code, although the board already trusts it.
- **Files (only these):** `apps/kumanda/src/pairing/Pairing.tsx`.
- **Technique — apply literally:** at both places that call `setStep('done')`, first `localStorage.setItem('tp.paired', '1')`. The button keeps its own write (harmless) and its `history.replaceState` + `onStart()`.
- **Acceptance:** existing pairing tests green; kumanda tsc, full gate.
- **Evidence:** 2026-10-31 D43: red/green two-approval-path assertion, Kumanda 35 tests, TypeScript and full gate `Hepsi geçti.`; real-phone ready-screen reload and visual verification pending [~].

### Audit 2026-10-31-12 — D44: a timed-out LibreOffice keeps running and blocks every later conversion [x]
- **Why:** `convertToPDF` kills only the started `soffice` process when the 120 s limit hits. On Debian/Pardus `soffice` is a wrapper that starts `soffice.bin`; the child survives, keeps the fixed profile (`lo-profile`), and the next `soffice` call hands its job to that stuck instance and exits — no PDF appears, so every later Office file fails with "convert" until the daemon restarts.
- **Read:** `internal/board/convert.go`; Go `os/exec` (`Cmd.Cancel`, `Cmd.WaitDelay`), `syscall.SysProcAttr`.
- **Files (only these):** `internal/board/convert.go`, `internal/board/convert_linux.go` (new), `internal/board/convert_other.go` (new, `//go:build !linux`), `internal/board/convert_test.go`.
- **Technique — apply literally:** a helper `prepareOffice(cmd *exec.Cmd)` — Linux: `cmd.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}` and `cmd.Cancel = func() error { return syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL) }`; other systems: no-op. Call it in `convertToPDF` before `Run`, and set `cmd.WaitDelay = 5 * time.Second`.
- **Acceptance:** `convert_test.go` (Linux only, `runtime.GOOS` guard): a fake `soffice` shell script that starts a background `sleep 300` child and waits → with `sofficeTimeout` set to 1 s the call fails and, after it returns, the child process no longer exists (`kill -0` fails). `go test -race ./internal/board/`, Linux vet, full gate.
- **Evidence:** 2026-10-31 D44: red/green helper test, fake soffice child process regression added (runtime skipped on Windows), board Go race, Linux vet and complete gate `Hepsi geçti.`; Linux `kill -0` runtime confirmation remains [~] for Claude.

### Audit 2026-10-31-12 — D45: broken uploads leave files in the server spool forever [x]
- **Why:** An upload writes `<spool>/<materialId>.part` and removes it with a `defer`. If the server stops during an upload, the file stays in the spool root; the start-up scan only reads board folders, and the sweep never sees it.
- **Files (only these):** `internal/server/spool.go`, `internal/server/spool_test.go`.
- **Technique — apply literally:** in `newMaterialSpool`, while reading `dir`, remove every regular file in the spool root whose name ends with `.part` (ignore a remove error, log nothing).
- **Acceptance:** `spool_test.go`: `TestSpoolRemovesOrphanParts` (a `.part` file in the root before `newMaterialSpool` → gone afterwards; a board folder file stays). `go test -race ./internal/server/`, full gate.
- **Evidence:** 2026-10-31 D45: red/green orphan part test, uncached server Go race and full gate `Hepsi geçti.`; no real-board check required by this card.

### Audit 2026-10-31-11 — D38: intents right after "open file" are rejected [x]
- **Why:** For a phone `content.open`, `StageWindow` first awaits the async `vault_lookup` and only then hands the envelope to the engine; every other controller intent goes to the engine at once. A teacher who opens a PDF and quickly taps "next page" gets `invalid_state` for the page (the scene is not `content` yet), and the order of intents is no longer the order they were sent.
- **Read:** `apps/sahne/src/StageWindow.tsx` (the `EVT_IPC_IN` handler, `deliver`, the `content.open` branch).
- **Files (only these):** `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/content/intentQueue.ts` (new), `apps/sahne/src/content/intentQueue.test.ts` (new).
- **Technique — apply literally:** a small pure-ish queue `createIntentQueue(run: (task: () => Promise<void> | void) => …)`: every inbound `intent` frame becomes a task appended to one promise chain (`chain = chain.then(task).catch(() => {})`), so tasks run strictly in arrival order; the `content.open` task awaits `vault_lookup` inside the chain. `sync`, `welcome`, `invite`, `invite-error` frames stay outside the queue (handled at once, as today).
- **Don't:** change the vault check itself, the ack text, or board-origin dispatches.
- **Acceptance:** `intentQueue.test.ts`: `runs tasks in arrival order even when the first one awaits` (first task resolves after 50 ms with fake timers, second is synchronous → second runs after the first), `a failing task does not stop the queue`. sahne tests, tsc, full gate.
- **Evidence:** 2026-10-31 D38: two red/green queue tests, stage daemon intents chained through awaited vault lookup; Sahne 42 tests, TypeScript and full gate `Hepsi geçti.`

### Audit 2026-10-31-11 — D39: the QR view can show an expired code for a moment [x]
- **Why:** `StageWindow` keeps the last invite URL when the QR view closes. When the view opens again minutes later, the old (expired) code is shown until the new invite arrives; a teacher who scans it fast gets "Kodun süresi doldu".
- **Read:** `apps/sahne/src/StageWindow.tsx` (the 1.7c QR state and the `showQr` effect).
- **Files (only these):** `apps/sahne/src/StageWindow.tsx`.
- **Technique — apply literally:** in the `showQr` effect, when `showQr` is false, `setInvite({ url: null, error: false, requestedAt: null })`. Nothing else changes (the card draws an empty white sheet until a URL exists).
- **Acceptance:** tsc, sahne tests, full gate; Claude checks the view in the next audit.
- **Evidence:** 2026-10-31 D39: focused red/green QR hide assertion, Sahne Vitest (34 tests), TypeScript, full gate `Hepsi geçti.` Visual check by Claude and real ETAP 23 QR reopen remain [~].

### Audit 2026-10-31-11 — D40: a blocked autoplay shows "file cannot be opened" [x]
- **Why:** `ContentStage` treats any rejection of `element.play()` as a broken file (`setError(true)` → `content.openFailed`). A browser autoplay refusal (`NotAllowedError`) is not a broken file; the teacher then sees a false error.
- **Read:** `apps/sahne/src/content/ContentStage.tsx` (the play/pause effect).
- **Files (only these):** `apps/sahne/src/content/ContentStage.tsx`, `apps/sahne/src/content/contentModel.ts`, `apps/sahne/src/content/contentModel.test.ts`.
- **Technique — apply literally:** pure helper `playFailure(error: unknown): 'pause' | 'broken'` in `contentModel.ts` → `'pause'` when `error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError')`, otherwise `'broken'`. In the effect: `'pause'` → `dispatch('content.pause')`; `'broken'` → `setError(true)`. Media `onError` handlers stay as they are.
- **Acceptance:** `contentModel.test.ts`: `NotAllowedError and AbortError pause`, `other errors are broken`. tsc, full gate.
- **Evidence:** 2026-10-31 D40: red/green autoplay and broken-file classifications, Sahne 44 tests, TypeScript and full gate `Hepsi geçti.`; stage visual review pending Claude [~].

### Audit 2026-10-30-10 — D37: a late page count can land on the wrong file
- **Why:** The stage dispatches `content.pages {count}` after pdf.js opened a PDF (2.4). If the teacher opens file A and, before A finishes loading, opens file B, A's late result sets B's page count (and may clamp B's page). The agent noted it (STATUS finding, `docs/ROADMAP.md:2934`). The intent must name the file it measured.
- **Read:** `contracts/schema/intents.schema.json` (`content.pages`), `packages/protocol/src/intents.ts`, `packages/core/src/reduce.ts` (`case 'content.pages'`), `packages/core/src/content.test.ts`.
- **Files (only these):** `contracts/schema/intents.schema.json`, `packages/protocol/src/intents.ts`, `packages/core/src/reduce.ts`, `packages/core/src/content.test.ts`, `docs/PROTOCOL.md` (the one `content.pages` line).
- **Technique — apply literally:**
  1. Schema: `content.pages` → `"required": ["materialId", "count"]`, `properties` gains `"materialId": { "type": "string", "pattern": "^[A-Za-z0-9_-]{22}$" }` (the same pattern `content.open` uses); `additionalProperties: false` stays.
  2. TS: `'content.pages': { materialId: string; count: number }`.
  3. Reducer: `onlyKeys(args, ['materialId', 'count'])`, `materialId` must match the content.open pattern (else `bad_args`); keep the count checks; when the scene is not `content` → `invalid_state` `'no content scene'`; when `state.scene.materialId !== args.materialId` → `reject('invalid_state', 'stale page count')` and no state change. Otherwise unchanged.
  4. `docs/PROTOCOL.md`: the `content.pages` row reads `{materialId, count}` and "ignored unless it names the open file".
  5. 2.4 (not built yet) dispatches `content.pages` with the opened file's `materialId`; this card changes no stage code.
- **Don't:** change any other intent; touch the stage or phone; loosen the board-only rule.
- **Acceptance:** `content.test.ts`: existing `pages is board-only and clamps page` updated to pass `materialId`; new `pages for another file is rejected as stale` (open A, `content.pages` for B → `invalid_state`, `pageCount` still 0); new `pages without materialId is bad_args`. Contract validation and both fixture suites green; full gate.
- **Evidence:** 2026-10-30: Two regression tests failed before the fix; all 14 content tests passed after it. JSON Schema contracts, Go and TypeScript fixtures, TypeScript checks and the full gate passed (`Hepsi geçti.`).

### Audit 2026-10-30-08 — D34: a temporary server error makes the phone forget its pairing
- **Why:** The phone treats WebSocket close code 4401 as "this phone is no longer known": it deletes `tp.paired` and shows the pairing screen for good (1.8d). The server sends 4401 not only for a bad signature or an unknown device but also for any database error in the device lookup and for any `AcquireLease` error — and `AcquireLease` returns an error even after it has committed the lease, when only the `system.controller` notice could not be queued (for example a full board queue after a long holiday). A short server problem would therefore force every teacher to pair again. No code path ever sets `revoked_at`, so today a real 4401 can only come from these errors.
- **Read:** `internal/server/controller.go` (`handleControllerWS`, `controllerRestoreLease`), `internal/server/lease.go` (`AcquireLease`, `enqueueController`), `apps/kumanda/src/link/CloudLink.ts` (`closed`).
- **Files (only these):** `internal/server/controller.go`, `internal/server/lease.go`, `internal/server/controller_test.go`.
- **Technique — apply literally:**
  1. `lease.go` `AcquireLease`: when `enqueueController` fails after the commit, log `s.log.Warn("controller notice enqueue failed")` and return `id, nil` (the lease exists). All other behaviour is unchanged.
  2. `controller.go` `handleControllerWS`: device lookup → `errors.Is(err, sql.ErrNoRows)` closes with 4401 `"unauthorized"`; any other error closes with `websocket.StatusInternalError` and reason `"internal"`. `AcquireLease` → `errors.Is(err, ErrDeviceUnknown)` closes with 4401; any other error closes with `websocket.StatusInternalError`, `"internal"`. Bad JSON, bad auth frame and a failed signature stay 4401.
- **Don't:** change the phone; change the 4409/4410 paths; add a retry inside the server.
- **Acceptance:** `controller_test.go`: new `TestControllerDatabaseErrorIsNotForgotten` (an approved device; the server's database is closed before the auth frame → close status `StatusInternalError`, not 4401); new `TestControllerReadyWhenNoticeQueueFull` (the board queue holds `MaxQueuedPerBoard` envelopes → the phone still receives `ready` and the lease is open); existing controller tests unchanged and green. `go test -race ./internal/server/`, Linux vet, full gate.
- **Kanıt:** D34 red/green regression tests passed; Go race, Linux vet and full gate ended `Hepsi geçti.`. See `docs/STATUS.md` (2026-10-30 D34).

### Audit 2026-10-30-08 — D35: a lost phone can never be removed from a board
- **Why:** Approved devices live in `devices`; `revoked_at` exists since 1.1 but nothing ever sets it, and no card plans it. A teacher who loses a phone (or gives it away) cannot stop it from taking control of the classroom board and showing anything to the students. The board itself is the trusted place for approvals (ADR 0005), so it is also the place to forget phones: one physical action on the board revokes every phone of that board; the teacher then pairs the phones they still have again.
- **Read:** ADR 0005; `internal/server/lease.go` (`handleBoardLeaseEnd`, `EndLease`, `enqueueController`), `internal/server/hub.go` (`controllerHub`), `internal/server/server.go` (routes), `internal/board/lease.go` (`EndLease` client), `internal/board/link.go`, `internal/board/ipc.go` (`MarkPaired`), `apps/sahne/src/ipcLink.ts`.
- **Files (only these):** `internal/server/forget.go` (new), `internal/server/forget_test.go` (new), `internal/server/hub.go`, `internal/server/server.go`, `internal/board/forget.go` (new), `internal/board/forget_test.go` (new), `internal/board/link.go`, `internal/board/link_test.go`, `internal/board/ipc.go`, `internal/board/ipc_paired_test.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `docs/PROTOCOL.md` (endpoint and two IPC frames), `docs/SECURITY.md` (one paragraph: revocation).
- **Technique — apply literally:**
  1. **Server endpoint:** `POST /v1/board/devices/forget` behind `withBoardAuth`, bodyless (any body byte → 400 `bad_request`, as in `handleBoardLeaseEnd`). In one transaction with `now = s.now().Unix()`: `UPDATE devices SET revoked_at = ? WHERE board_id = ? AND revoked_at IS NULL`; `UPDATE leases SET ended_at = ?, end_reason = 'board' WHERE board_id = ? AND ended_at IS NULL`; `UPDATE pairings SET status = 'rejected' WHERE board_id = ? AND status = 'pending_approval'`; `DELETE FROM invites WHERE board_id = ? AND used_at IS NULL`. After the commit: `s.controllers.forget(board)` and `s.enqueueController(ctx, board, map[string]any{"name": nil})` (error ignored); respond `s.writeSigned(w, r, http.StatusNoContent, nil)`. Log one line `devices forgotten` with the number of revoked rows only.
  2. **Hub:** `func (h *controllerHub) forget(board string)` removes `h.active[board]` and `h.pending[board]` under the lock, then (outside the lock, like `attach`) closes that connection with status 4401 and reason `"unauthorized"`.
  3. **Board client:** `func (l *LongPoll) ForgetDevices(ctx context.Context) error` — the same shape as `EndLease` (signed bodyless POST to `/v1/board/devices/forget`, only a signed 204 with an empty body is success; other status → `ErrPollStatus`; bad signature → the existing signature error). Add it to the `carrier` interface.
  4. **IPC and link:** shell frame `{"t":"forget-devices"}`. Before enrollment `link` answers `{"t":"forget-error"}`. Otherwise one goroutine calls `ForgetDevices`; on success `shell.ForgetPaired()`, on error `{"t":"forget-error"}`. `IPCServer.ForgetPaired() error`: remove `<StateDir>/owner.json` (a missing file is fine), then send a new `welcome` to the connected shell (it now carries `paired:false`). Add `ForgetPaired` to the `shell` interface.
  5. **Stage `ipcLink.ts`:** `forgetDevicesFrame()` → exactly `{"t":"forget-devices"}`; `Inbound` gains `{ t: 'forget-error' }` (only the key `t`). No UI in this card: Claude adds the menu entry and its confirmation to 1.12 in the next audit.
  6. **Phone:** nothing changes: a revoked phone gets 4401 and shows the existing "Bu telefon artık tanınmıyor" screen.
- **Don't:** delete device rows (keep them with `revoked_at`, so re-approval reuses the row as today); let a phone call this endpoint; add any UI or Turkish text; change pairing or lease rules.
- **Acceptance:** `forget_test.go`: `TestForgetDevicesRevokesEverything` (two approved devices, an open lease, a pending pairing and an unused invite → after the signed call: both devices revoked, lease ended with `board`, pairing `rejected`, invite gone, response 204 with a valid server signature, a `system.controller` with `name:null` queued); `TestForgetDevicesClosesController` (a connected phone's WebSocket closes with 4401; a new connection with the same key also gets 4401); `TestForgetDevicesRejectsBody` (one body byte → 400); unsigned → 401. `internal/board/forget_test.go` `TestForgetDevices` (signed 204 → nil; unsigned → signature error; 500 → `ErrPollStatus`). `link_test.go` `TestLinkForgetFrames` (before enrollment → `forget-error`; success → `ForgetPaired` once; error → `forget-error`). `ipc_paired_test.go` `TestForgetPairedWelcome` (after `MarkPaired` then `ForgetPaired`: no `owner.json`, the next `welcome.paired == false`). `ipcLink.test.ts`: the new frame and `forget-error` (extra key → `null`). `go test -race` server and board, Linux vet, full gate.
- **Kanıt:** D35 regression tests failed before implementation, then passed; Go race for server and board, Linux vet, Stage Vitest (9 tests) and full gate passed (`Hepsi geçti.`). See `docs/STATUS.md` D35 log.

### Audit 2026-10-30-08 — D36: one GitHub HTTP 500 drops a release
- **Why:** CI run 41070112585 (D31) built and signed `0.002`, then `gh release create` got `HTTP 500` from the GitHub API and the job failed; that release never appeared and its notes were lost (the next push released the code as the next `0.002`). A transient GitHub error should not lose a release.
- **Read:** `.github/workflows/ci.yml` (`release` job, step "Publish signed release").
- **Files (only these):** `.github/workflows/ci.yml` (only the "Publish signed release" step).
- **Technique — apply literally:** keep the existing `gh release create …` command as it is and run it in a loop of at most 3 attempts. After a failed attempt: `sleep 20`; if `gh release view "v$TP_VERSION" --repo bingoweb/tahtapilot-releases` now succeeds (the release was created before the error), run `gh release upload "v$TP_VERSION" <the same five files> --repo bingoweb/tahtapilot-releases --clobber` and `gh release edit "v$TP_VERSION" --repo bingoweb/tahtapilot-releases --latest` and stop with success; otherwise try `gh release create` again. After the third failure exit 1.
- **Don't:** delete a release; change any other step, the version choice or the files.
- **Acceptance:** YAML validation; `bash -n` of the step body; full gate.
- **Kanıt:** D36 retry check failed first then passed; all four mocked release paths, YamlDotNet validation, Bash syntax and the full gate passed (`Hepsi geçti.`). See `docs/STATUS.md` D36 log.

### Audit 2026-10-30-07 — D31: a failed server release is installed again every two minutes
- **Why:** The 1.20 server updater rolls back when the new release fails its health check, but it does not remember the failure. Two minutes later the timer runs again, the current link points to the previous version, the manifest is still newer, so the same broken release is downloaded, the service is restarted, fails, and is rolled back again — two restarts every round, and every board loses its long-poll each time. The board updater already avoids this with `failedVersion` (1.17).
- **Read:** 1.20; `internal/update/server.go` (`Round`); `internal/update/updater.go` (`State`, `failedVersion`, `saveState`).
- **Files (only these):** `internal/update/server.go`, `internal/update/server_test.go`.
- **Technique — apply literally:**
  1. Add `StatePath string` to `ServerUpdater`; when empty it is `filepath.Join(u.RootDir, "state.json")`. The file is `{"failedVersion":"<A.BBB>"}`, written with `identity.WriteFileAtomic(path, data+"\n", 0600)`; a missing file means no failed version; an unreadable or invalid file is an error of the round.
  2. In `Round`, after both assets are validated and **before** `currentVersion`: if `m.Version` equals the stored `failedVersion`, return `nil` (no download, no restart).
  3. Whenever `healthErr != nil`, write `failedVersion = m.Version` before any further step of the failure branch (rollback, restore or plain return). A write error is joined to the returned error.
  4. `cmd/tahtapilot-server-update` stays unchanged (the default path is used).
- **Don't:** clear `failedVersion` automatically; roll back the database; change the health check, timeouts or the symlink switch.
- **Acceptance:** new `TestServerUpdateSkipsFailedVersion` (round 1: health fails → rolled back and `state.json` holds the version; round 2 with the same manifest → no asset request and no `systemctl` call; round 3 with a newer manifest → installed); `TestServerUpdateRollsBack` also asserts `state.json`. `go test -race ./internal/update/`, Linux vet, full gate.
- **Kanıt:** 2026-10-30: the rollback and failed-version tests were red before the implementation, then green. Invalid/unreadable state and retention on a newer release were also tested; Go race, Linux vet and full gate (`Hepsi geçti.`) passed. VPS updater deployment remains in the user queue.

### Audit 2026-10-30-07 — D32: the release mirror blocks manifests during a package download and limits a whole school to 30 requests
- **Why:** `mirrorPackage` holds the same mutex as `mirrorLatest` for the whole upstream download (up to 300 MiB, 15 min), so every manifest request waits behind it. The download uses the requesting board's context: when that board disconnects, the download is aborted and the next board starts again. The limiter allows 30 requests per minute per IP, but all boards of a school leave through one public address; when GitHub is unreachable and the mirror is the boards' only source, a release (manifest + signature + package, plus the 20-second signal-window retries) exceeds 30 at once and most boards get 429.
- **Read:** `internal/server/updatemirror.go`; `internal/server/probe.go` (`probeBlobLimiter`); PROTOCOL §7.1b.
- **Files (only these):** `internal/server/updatemirror.go`, `internal/server/updatemirror_test.go`, `internal/server/probe.go`, `internal/server/server.go`, `docs/PROTOCOL.md` (§7.1b, the limit sentence).
- **Technique — apply literally:**
  1. `probe.go`: add a field `limit int` to `probeBlobLimiter`; `allow` uses `limit` when it is greater than 0, otherwise 30 as today. Nothing else in `allow` changes.
  2. `server.go` (`New`): set `s.mirrorLimiter.limit = 600`. The probe blob and hook limiters keep 30.
  3. `updatemirror.go`: add `pkg sync.Mutex` to `updateMirrorState`; `mirrorPackage` locks `state.pkg` instead of `state.mu`, so `mirrorLatest` never waits for a package. The upstream package request uses `context.WithoutCancel(ctx)`; the existing 15-minute client timeout still bounds it.
  4. PROTOCOL §7.1b: "A separate per-IP limit allows 600 requests per minute (all boards of a school share one address); subsequent requests receive 429 and `Retry-After: 60`."
- **Don't:** verify or change mirrored bytes; change the 30-second manifest cache, the file-name rules or the three-package cache; change the probe or hook limits.
- **Acceptance:** `TestMirrorRateLimit` → 600 requests 200, the 601st 429 with `Retry-After: 60`; new `TestMirrorManifestNotBlockedByPackageDownload` (the fake upstream holds a package response until released; a manifest request meanwhile returns 200 within 1 s); new `TestMirrorDownloadSurvivesClientCancel` (the first package request's context is cancelled during the download → the file still lands in the cache; a second request makes no new upstream package request); existing probe limit tests unchanged and green. `go test -race ./internal/server/`, Linux vet, full gate.
- **Kanıt:** 2026-10-30: all three acceptance tests were red first, then passed; five repeated race runs, the complete server race suite, Linux vet and full gate (`Hepsi geçti.`) passed. VPS deployment and live verification remain [~] with the user or Claude.

### Audit 2026-10-30-07 — D33: CI cancels pending pushes before release; unit files are packaged executable
- **Why:** The workflow-level `concurrency` (group `ci-<ref>`) has no `queue`, so GitHub keeps only one pending run: a third push cancels the second one before its gate and release run. Its code is still built by the third run, but its release notes are lost, and if the third push changes only docs the second push's code is not released until the next code push. `queue: max` (GitHub, May 2026) keeps up to 100 runs waiting in order. Separately, Tauri copies the four systemd units into the package with mode 0755; `systemd-analyze verify` warns about it (1.13 finding).
- **Read:** `.github/workflows/ci.yml` (top of the file); `packaging/debian/build.sh` (repackage step); `packaging/debian/smoke.sh`.
- **Files (only these):** `.github/workflows/ci.yml` (only the top-level `concurrency` block), `packaging/debian/build.sh`, `packaging/debian/smoke.sh`.
- **Technique — apply literally:**
  1. `ci.yml`: the top-level block becomes `concurrency:` / `group: ci-${{ github.ref }}` / `cancel-in-progress: false` / `queue: max`. Jobs are not touched.
  2. `build.sh`: directly after `dpkg-deb -R "${tp_packages[0]}" "$tp_repackage"` add `chmod 0644 "$tp_repackage"/lib/systemd/system/tahtapilotd.service "$tp_repackage"/lib/systemd/system/tahtapilot-update.service "$tp_repackage"/lib/systemd/system/tahtapilot-update.timer "$tp_repackage"/lib/systemd/system/tahtapilot-update.path`.
  3. `smoke.sh`: in the existing unit loop also check `test "$(stat -c %a "/lib/systemd/system/$tp_unit")" = 644`.
- **Don't:** change any job, step, secret or trigger; change other file modes.
- **Acceptance:** YAML validation of `ci.yml`; `build.sh` + `smoke.sh` in Docker with the default `TP_VERSION` end in `SMOKE OK` and the `systemd-analyze verify` output has no "executable" warning (quote the line count in the Günlük); full gate.
- **Kanıt:** 2026-10-30: all three checks were red before the changes and green afterward; YAML validator and Bash syntax passed. Default-version Debian package built in Docker (`EXIT:0`), fresh Pardus 23.5 installation and unattended reinstall passed (`SMOKE OK`, `EXIT:0`), with 0 systemd executable warnings. Full gate ended `Hepsi geçti.`; actual ETAP 23 field verification remains [~].

### Audit 2026-10-30-06 — D30: flaky Pardus mirrors make the updater download the package again
- **Why:** P-13 showed that `depo.pardus.org.tr` redirects package downloads to mirrors that miss files (185 × HTTP 404 in one clean install; a fresh run against `ulakbimdepo2` had none). Boards use the same Pardus sources. When a release needs a new dependency and a mirror answers 404, `apt-get install` fails; `checkRelease` then deletes the already verified release package, so every two-minute round downloads up to 300 MiB again over the MEB network. Without `Acquire::Retries` apt does not try a failed file again, so a retry cannot land on another mirror.
- **Read:** `internal/update/updater.go` (`checkRelease`, `upgradeDependencies`, `downloadPackage`); D28.
- **Files (only these):** `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:**
  1. Add `"-o", "Acquire::Retries=3"` to every `apt-get` call directly after `"-o", "DPkg::Lock::Timeout=600"` and before `aptConfOptions` where present: `update`, the new-package `install`, the rollback `install` and the daily `--only-upgrade`.
  2. In the `install-failed` branch remove `_ = os.Remove(pkg)`. The verified package stays in the cache and the next round reuses it through the existing `validPackage` check in `downloadPackage`. The health-check failure branch keeps deleting the failed package.
- **Don't:** change the board's apt sources; retry inside one round; add any other apt or dpkg option.
- **Acceptance:** the exact-argument assertions of `TestUpdaterInstallsAtOnce`, `TestUpdaterRollsBackWhenServiceFails` and `TestDepsUpgradeOncePerDay` include `Acquire::Retries=3`, and `TestUpdaterInstallsAtOnce` also asserts the exact `apt-get … update` call; new `TestUpdaterKeepsPackageAfterInstallFailure` (the fake runner fails the first install → `lastResult` `install-failed` and the package is still in the cache; the next round installs it without a second package request). `go test -race ./internal/update/`, Linux vet, full gate.
- **Kanıt:** D30 red/green acceptance tests, `go test -race -count=1 ./internal/update/`, Linux vet and full gate (`Hepsi geçti.`) passed on 2026-10-30.

### Audit 2026-10-30-05 — D28: 1.17 does not match its amended card; stale partial downloads
- **Why:** Claude amended 1.17 (commit c52a72b, silent updates) three minutes after the agent had implemented it, so the code still follows the old text. `tahtapilot-update.service` reads only `/etc/tahtapilot/board.env`; after 1.13 the package ships its defaults in `/usr/lib/tahtapilot/board.env`, so the updater would lose `TP_SERVER_URLS` and with it every server mirror. `apt-get install` has no `Dpkg::Options`, so a configuration-file question can stop an unattended upgrade (stdin is already the null device, so it fails instead of waiting — still a failed update). The rollback install and the daily dependency upgrade have the same gap (LibreOffice ships configuration files under `/etc`). Separately, `prunePackages` only matches `*_amd64.deb`: when a download is interrupted and a newer release appears before the next round, the old `.part` file (up to 300 MiB) stays in the root cache forever.
- **Read:** ROADMAP Step 1.17 items 1, 5, 7, 8, 9; `internal/update/updater.go`; `packaging/debian/tahtapilot-update.service`.
- **Files (only these):** `packaging/debian/tahtapilot-update.service`, `internal/update/updater.go`, `internal/update/updater_test.go`.
- **Technique — apply literally:**
  1. `tahtapilot-update.service`: replace the single `EnvironmentFile=` line with two lines in this order: `EnvironmentFile=/usr/lib/tahtapilot/board.env`, then `EnvironmentFile=-/etc/tahtapilot/board.env`.
  2. `updater.go`: add `var aptConfOptions = []string{"-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold"}` and insert these four arguments directly after `"-o", "DPkg::Lock::Timeout=600"` in all three `apt-get … install` calls (the new package, the rollback with `--allow-downgrades`, the daily `--only-upgrade`). `apt-get update` stays unchanged. `ExecRunner` keeps `cmd.Stdin` nil; add one comment line there saying that Go then connects stdin to the null device.
  3. `prunePackages`: additionally delete every regular file in the cache whose name ends with `.deb.part`. It runs only after a successful install, so no download is in progress.
- **Don't:** any other `--force` option; change the round logic, timeouts or the order of commands; touch `tahtapilotd.service` (1.13 owns it).
- **Acceptance:** `TestUpdaterInstallsAtOnce` asserts the exact install argument list including both `Dpkg::Options`; `TestUpdaterRollsBackWhenServiceFails` asserts them in the rollback call; `TestDepsUpgradeOncePerDay` asserts them in the upgrade call; new `TestUpdaterPrunesStalePartials` (a `tahtapilot_0.021_amd64.deb.part` in the cache is gone after a successful install of 0.023; the same file survives a round that ends `up-to-date`). `go test -race ./internal/update/`, Linux vet, full gate.
- **Kanıt:** D28 red/green acceptance tests, `go test -race -count=1 ./internal/update/`, Linux vet, and the full gate (final line `Hepsi geçti.`) passed on 2026-10-30.

### Audit 2026-10-30-05 — D29: the first automatic upgrade has no rollback package
- **Why:** Rollback installs `<cache>/tahtapilot_<installed>_amd64.deb`, but the cache only holds packages the updater itself downloaded. Every board starts from a package installed by hand (1.13), so the first automatic upgrade — and any upgrade after the cache was lost — has nothing to roll back to. Because every board installs every release at the same time (ADR 0012), one broken release would leave the daemon down on all boards until a fixed release ships. Every GitHub release already carries its own `manifest.json` and `manifest.json.sig` (1.18 item 2, step 5), so the updater can fetch the installed release's signed package before it upgrades.
- **Read:** 1.17; 1.18 item 2; `internal/update/updater.go` (`checkRelease`, `downloadPackage`, `fetchBytes`); `internal/update/manifest.go` (`Source`, `VerifyManifest`).
- **Files (only these):** `internal/update/manifest.go`, `internal/update/updater.go`, `internal/update/updater_test.go`, `docs/ARCHITECTURE.md` (one sentence in the `cmd/tahtapilot-update` section).
- **Technique — apply literally:**
  1. `manifest.go`: add `func (s Source) ReleaseManifest(tag string) (manifest, signature string, ok bool)`. For a `TagDir` source it returns `s.PackageBase + "/" + tag + "/manifest.json"`, `s.PackageBase + "/" + tag + "/manifest.json.sig"`, `true`; for any other source `"", "", false`.
  2. `updater.go`: in `checkRelease`, after the rollout check and **before** `downloadWithFallback`, call `u.cachePrevious(ctx, key, installed)`. `cachePrevious` returns at once when `installed` does not match `versionPattern` or `<cache>/tahtapilot_<installed>_amd64.deb` already exists. Otherwise, for each source whose `ReleaseManifest("v"+installed)` is ok: fetch both files with `fetchBytes` (same size limits), `VerifyManifest`, require `m.Version == installed`, then `downloadPackage(ctx, source.Package(m), m)`; stop at the first success. It returns nothing; every failure is ignored and the new release is installed anyway (ADR 0012).
  3. The rollback code stays exactly as it is; it already uses that path.
- **Don't:** delay or skip the new install when the previous package cannot be fetched; accept an unsigned or mismatching manifest; use the GitHub API; add a state field, an HTTP header or a log line.
- **Acceptance:** `TestUpdaterCachesInstalledReleaseForRollback` (installed `0.022`, empty cache; the fake GitHub serves a signed `v0.022` manifest and package and `latest` = `0.023`; the 0.023 health check fails → the rollback call installs `<cache>/tahtapilot_0.022_amd64.deb`); `TestUpdaterInstallsWhenPreviousReleaseUnavailable` (`v0.022` → 404; 0.023 is installed and healthy, `lastResult` = `installed`); `TestUpdaterRejectsUnsignedPreviousRelease` (wrong signature for `v0.022` → no 0.022 file in the cache, 0.023 still installed). `go test -race ./internal/update/`, Linux vet, full gate.
- **Kanıt:** D29 three red/green acceptance tests, `go test -race -count=1 ./internal/update/`, Linux vet and the full gate (last line `Hepsi geçti.`) passed on 2026-10-30.

### Audit 2026-10-30-04 — D27: flaky e2e test after a repeated welcome
- **Why:** `TestDaemonForwardsServerIntentsToShell` failed once in CI (run 41006765373, D26's commit, which changed only `scripts/audit.mjs`): `intent frame 0: {"t":"welcome","boardName":"E2E Board","enrollment":"registered"}`. The daemon may send `welcome` again after enrollment (the shell must accept that); the test reads exactly one welcome and then expects the next line to be an intent, so it depends on timing. A flaky gate makes every agent stop and every audit lose time.
- **Read:** `internal/e2e/daemon_link_test.go` (the intent read loop, lines ~123–135), `internal/board/ipc.go` (when `welcome` is sent).
- **Files (only these):** `internal/e2e/daemon_link_test.go`.
- **Technique — apply literally:** in the loop `for i, origin := range []string{"controller", "system"}`, read lines until a frame with `f.T != "welcome"` arrives (skip any `welcome` frame, also a repeated `registered` one), then apply the existing checks to that frame. Do not change product code and do not add sleeps.
- **Don't:** change `internal/board`; add `time.Sleep`; loosen the intent/origin/ID checks.
- **Acceptance:** `go test -race -count=20 -run '^TestDaemonForwardsServerIntentsToShell$' ./internal/e2e/` passes; full gate; in the log, the count of passing runs.

### Audit 2026-10-30-03 — D26: the commit check misses "yapay zekâ"
- **Why:** D20's `AI_WORDS` ends with `\b`. Without the `u` flag `â` is not a word character, so after "zekâ" followed by a space or the end there is no word boundary and "yapay zekâ" is never reported (only "yapay zeka" is). The rule (§8) names exactly that word.
- **Read:** `scripts/audit.mjs` (the `commits` section).
- **Files (only these):** `scripts/audit.mjs` (protected file; this card is the user-approved exception through Claude's audit).
- **Technique — apply literally:** replace the `AI_WORDS` line with
  ```js
  const AI_WORDS = /(?<![\p{L}\p{N}_])(co-authored-by|generated with|claude|chatgpt|codex|talvora|openai|anthropic|yapay zek[aâ])(?![\p{L}\p{N}_])/iu
  ```
- **Don't:** change any other check.
- **Acceptance:** in the Günlük, the output of `node -e` that runs this regex on `"yapay zekâ ile"`, `"Yapay zeka"`, `"claudette"` and `"ChatGPT'ye"` → `true true false true`. Full gate.

### Audit 2026-10-30-02 — D25: one unreadable queue row must not block a board
- **Why:** Since D22, `readQueue` decodes every row and returns an error when one fails; that row would then fail every poll and the board's queue would be stuck for good. Rows are validated on insert, so this only matters after a future protocol change, but a stuck classroom board is not acceptable.
- **Read:** `internal/server/poll.go` (`readQueue`), `internal/server/poll_test.go`.
- **Files (only these):** `internal/server/poll.go`, `internal/server/poll_test.go`.
- **Technique — apply literally:** in `readQueue`, replace
  ```go
  		if err != nil {
  			return protocol.PollResponse{}, err
  		}
  ```
  (the one right after `protocol.Decode(env)`) with
  ```go
  		if err != nil {
  			s.log.Warn("undecodable queue envelope skipped", "seq", seq)
  			continue
  		}
  ```
  `out.Cursor = seq` stays before it, so the row is passed and deleted on the next poll.
- **Don't:** log the envelope; change anything else.
- **Acceptance:** `TestPollSkipsUndecodableRow` (insert a row with invalid JSON directly with SQL between two valid intents → the poll returns the two valid ones and the cursor passes all three). `go test -race ./internal/server/`, full gate.

### Audit 2026-10-29-15 — D24: the developer's names in the source and in every release
- **Why:** The user wants three names — Taylan, Arya and Melinda — to live inside the project: in the source code and in versioning, but **never** in the board or phone interface (user decision 2026-10-29).
- **Read:** `internal/version/version.go`, `cmd/tahtapilotd/main.go`, `cmd/tahtapilot-server/main.go` (start-up log lines), `apps/kumanda/index.html`, `apps/sahne/index.html`, `apps/sahne/src-tauri/Cargo.toml`, the root, `apps/kumanda` and `apps/sahne` `package.json` files.
- **Files (only these):** `internal/version/version.go`, `internal/version/version_test.go` (new), `cmd/tahtapilotd/main.go`, `cmd/tahtapilot-server/main.go`, `apps/kumanda/index.html`, `apps/sahne/index.html`, `apps/sahne/src-tauri/Cargo.toml`, `package.json` (root), `apps/kumanda/package.json`, `apps/sahne/package.json`.
- **Technique — apply literally:**
  1. Append to `internal/version/version.go`:
     ```go
     // Signature is carried by every build. It is never shown in the board or phone interface.
     var Signature = [3]string{"Taylan", "Arya", "Melinda"}

     // Codename names a release: for an A.BBB version it is Signature[BBB % 3]
     // (0.001 Arya, 0.002 Melinda, 0.003 Taylan, 1.000 Taylan); any other version is "Taylan".
     func Codename(v string) string {
     	dot := strings.IndexByte(v, '.')
     	if dot < 1 || len(v)-dot-1 != 3 {
     		return Signature[0]
     	}
     	n, err := strconv.Atoi(v[dot+1:])
     	if err != nil || n < 0 {
     		return Signature[0]
     	}
     	if _, err := strconv.Atoi(v[:dot]); err != nil {
     		return Signature[0]
     	}
     	return Signature[n%3]
     }
     ```
     with the imports `strconv` and `strings`.
  2. The start-up log lines get one more attribute: `tahtapilotd starting` and `tahtapilot-server listening` add `"codename", version.Codename(version.Version)` right after `"version", version.Version`.
  3. Both `index.html` files get `<meta name="author" content="Taylan, Arya, Melinda" />` directly after the `viewport` meta line.
  4. `apps/sahne/src-tauri/Cargo.toml` `[package]` gets `authors = ["Taylan", "Arya", "Melinda"]` after `version`.
  5. The three `package.json` files get `"author": "Taylan, Arya, Melinda"` right after `"name"` (and `"version"` where it exists).
- **Don't:** put the names into `packages/theme/src/strings.ts`, any component, the PWA manifest, window titles, the field app or any text the board or phone shows; change any other line; change `Cargo.lock` or `pnpm-lock.yaml` beyond what the tools regenerate for these metadata fields (none expected).
- **Acceptance:** `version_test.go` `TestCodename` (table: `0.001`→Arya, `0.002`→Melinda, `0.003`→Taylan, `0.999`→Taylan, `1.000`→Taylan, `1.001`→Arya, `dev`→Taylan, `0.0.0-dev`→Taylan, `1.01`→Taylan) and `TestSignature` (exactly the three names in this order). `go test ./internal/version/`, `cargo check`, full gate `Hepsi geçti.` `git grep -n "Arya" -- packages/theme apps/*/src` prints nothing.

### Audit 2026-10-29-12 — D18: cache headers for the phone app (mobile data)
- **Why:** Teachers use their own mobile data. Without cache headers the phone may download the whole app on every visit. Vite already gives assets content-hashed names, so they can be cached forever, while `index.html` must always be revalidated so a new release reaches the phone at once.
- **Read:** `internal/server/server.go` (SPA serving from 1.10a item 9), `internal/server/server_test.go` (`TestSPAFallback`).
- **Files (only these):** `internal/server/server.go`, `internal/server/server_test.go`.
- **Decisions (literal):** responses for files under `WebDir/assets/` get `Cache-Control: public, max-age=31536000, immutable`; `index.html` and every SPA fallback response get `Cache-Control: no-cache`. Other files in `WebDir` (e.g. icons) get `Cache-Control: public, max-age=3600`; `manifest.webmanifest` and `sw.js` get `Cache-Control: no-cache`. `/v1/` and `/healthz` responses are unchanged.
- **Don't:** add compression in Go (Cloudflare compresses); change routing.
- **Acceptance:** `TestSPACacheHeaders`: `/` and `/e/abc` → `no-cache`; `/assets/x-1a2b.js` → `public, max-age=31536000, immutable`; `/icon-192.png` → `public, max-age=3600`; `/manifest.webmanifest` → `no-cache`. `go test -race ./internal/server/`, full gate.

### Step 1.17 — Board: automatic update tool (GitHub Releases, signed manifest)
- **Why:** Boards update themselves fully automatically and continuously; a fix never travels to school on a USB stick. **Instant updates (user decision 2026-10-30, ADR 0012):** only the user publishes releases, and only outside school hours, so a board installs a new version the moment it sees it — no waiting for an idle board, no question, no password. 1.17b adds the push signal that makes a board notice a new release within seconds; this card's timer is the fallback (ADR 0009, ADR 0010, ADR 0012).
- **Read:** ADR 0009, ADR 0010, ADR 0012, `internal/config/config.go` (`TP_SERVER_URLS`), `internal/board/endpoints.go` (endpoint selector), `internal/identity` (`WriteFileAtomic`), `packaging/debian/tahtapilotd.service`, `internal/board/ipc.go` (`welcome`), `apps/sahne/src/ipcLink.ts`.
- **Files:** `cmd/tahtapilot-update/main.go` (new), `internal/update/manifest.go` (new), `internal/update/manifest_test.go` (new), `internal/update/updater.go` (new), `internal/update/updater_test.go` (new), `internal/board/status.go` (new), `internal/board/status_test.go` (new), `internal/board/ipc.go` + test (`welcome.version`), `internal/board/daemon.go`, `packaging/debian/tahtapilot-update.service` (new), `packaging/debian/tahtapilot-update.timer` (new), `packaging/debian/tahtapilot-update.path` (new), `apps/sahne/src/ipcLink.ts` + test, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/vite.config.ts` (P-11), `apps/sahne/src/buildInfo.d.ts` (new, P-11), `apps/sahne/src-tauri/src/main.rs` (`restart_shell` command), `docs/ARCHITECTURE.md` (new component), `docs/SECURITY.md` (update section). `packaging/debian/release-key.pub` already exists (Claude, 2026-10-29); do not change it.
- **Decisions (literal):**
  1. **Running:** `tahtapilot-update.service` `Type=oneshot`, `User=root`, `ExecStart=/opt/tahtapilot/bin/tahtapilot-update`, `EnvironmentFile=/usr/lib/tahtapilot/board.env`, `EnvironmentFile=-/etc/tahtapilot/board.env`, `Nice=10`, `IOSchedulingClass=idle`. `tahtapilot-update.timer` (fallback): `OnBootSec=1min`, `OnUnitActiveSec=2min`, `RandomizedDelaySec=15s`, `Persistent=true`, `WantedBy=timers.target`. `tahtapilot-update.path` (instant trigger, written by the daemon in 1.17b): `[Path]` `PathModified=/run/tahtapilot/update-now`, `Unit=tahtapilot-update.service`; `[Install]` `WantedBy=paths.target`. Each run does one round and exits; systemd never runs two rounds at once. **One channel (ADR 0012 item 6):** every board follows the newest release; there is no channel file and no test channel. **Every round checks the network** (a manifest is ≤ 4 KiB; there is no 30 min throttle).
  2. **Sources, in this order:**
     - primary (manifest and signature): `https://github.com/${TP_UPDATE_REPO}/releases/latest/download/<file>` (`TP_UPDATE_REPO` default `bingoweb/tahtapilot-releases`; GitHub redirects are followed). The package: `https://github.com/${TP_UPDATE_REPO}/releases/download/<manifest.tag>/<manifest.deb>`;
     - fallback: for each endpoint in `TP_SERVER_URLS`, `<endpoint>/v1/update/<file>` (1.18).
     Files: `manifest.json` (≤ 4 KiB), `manifest.json.sig` (≤ 256 bytes) and the package from the manifest (≤ 300 MiB). On an error, 4xx/5xx or a signature failure the next source is tried. One `http.Client` with keep-alive, no per-request timeout, whole round ≤ 30 min (`context`).
  3. **Manifest (`manifest.go`, pure):** `{"version":"0.023","codename":"Melinda","tag":"v0.023","commit":"<40 hex>","deb":"tahtapilot_0.023_amd64.deb","sha256":"<64 hex>","size":<int>,"rollout":<0..100>,"publishedAt":"<RFC3339>"}` (1.20 adds a `server` field; this card accepts it as a known optional field). Unknown fields are rejected. `version` `^\d+\.\d{3}$` (ADR 0010); `codename` = `version.Codename(version)` (D24); `tag` = `"v" + version`; `deb` = `"tahtapilot_" + version + "_amd64.deb"`; `commit` `^[0-9a-f]{40}$`. Signature: `manifest.json.sig` = Ed25519 over the raw manifest bytes, unpadded base64url, one line. Public key `/usr/share/tahtapilot/release-key.pub` (32 bytes, unpadded base64url, one line); if the file is missing or invalid the tool logs `release key missing` and installs nothing. Verify with `ed25519.Verify`; signature first, JSON parsing after.
  4. **Decision:** installed version `dpkg-query -W -f=${Version} tahtapilot`. Continue only if the manifest version is **greater**: compare `A`, then `BBB` as integers (`0.100` > `0.099`, `1.000` > `0.999`). An installed version not in this format (e.g. `0.0.0-dev`) is older than any valid manifest. Skip if `state.json.failedVersion` equals it. Staged rollout: `fnv32a(boardFingerprint) % 100 < rollout`; `boardFingerprint` = first 16 characters of `boardId` in `/var/lib/tahtapilot/server_key.json`, or `0` if the file is missing.
  5. **Download:** into `/var/cache/tahtapilot-update/` (root, 0700) as `<deb>.part`, resumed with Range after a cut; deleted if size or SHA-256 differ from the manifest. Keep the last two successful packages, delete older ones.
  6. **When to install: at once (ADR 0012).** As soon as the package is downloaded and verified it is installed in the same round. There is no busy check, no deferral, no time window and no question on the screen. **Daemon status file** (used only by the health check, item 8): the daemon writes `/run/tahtapilot/status.json` once at start and then every 30 s (`status.go`; 0644, atomic): `{"version":"<internal/version.Version>","at":<Unix s>}`.
  6b. **Signal window:** if `/run/tahtapilot/update-now` exists and its modification time is less than 3 min ago, and the manifest is not newer than the installed version (GitHub can deliver the signal a moment before the new files are visible), the round fetches the manifest again every 20 s until 3 min after that modification time, then ends. Outside the window a round fetches the manifest once.
  7. **Install:** environment `DEBIAN_FRONTEND=noninteractive`, `PATH=/usr/sbin:/usr/bin:/sbin:/bin`. First `apt-get -o DPkg::Lock::Timeout=600 update`, then `apt-get -o DPkg::Lock::Timeout=600 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y install <full path>.deb`, so new dependencies come from the Pardus repositories (ADR 0009). The two `Dpkg::Options` keep an unattended upgrade from ever stopping at a configuration-file question (silent update, user decision 2026-10-30); stdin is `/dev/null`, so nothing can wait for input. They are the only `--force` options allowed.
  8. **Health and rollback:** the package's `postinst` restarts `tahtapilotd` (1.13). The install counts as healthy when, within 90 s after `apt-get install` returns, `systemctl is-active tahtapilotd` is `active` **and** `/run/tahtapilot/status.json` reports the manifest `version` with an `at` not older than the install start. Otherwise the previous package is installed with `apt-get … -y --allow-downgrades install <previous>.deb` and `failedVersion` is written. `/var/lib/tahtapilot-update/state.json` (root, 0600): `{"lastCheck","lastResult","installedVersion","failedVersion","lastDepsUpgrade"}`.
  9. **Dependency upgrade (once a day, after the round's own work):** if `lastDepsUpgrade` is older than 24 h run `apt-get -o DPkg::Lock::Timeout=600 -y install --only-upgrade libwebkit2gtk-4.1-0 gstreamer1.0-plugins-good gstreamer1.0-libav libreoffice-writer libreoffice-impress libreoffice-calc`. Nothing else is upgraded; ETAP's own updates stay separate.
  10. **Shell refresh:** the daemon adds `"version":"<installed version>"` to `welcome` (`internal/version`). The stage compares it with its own build version and, if they differ, calls the Rust command `restart_shell` (`app.restart()`) at once, whatever the scene (ADR 0012). **Build version (P-11, decided):** `vite.config.ts` adds to its existing `define` the entry `__TP_VERSION__: JSON.stringify(process.env.TP_VERSION ?? '0.0.0-dev')`; the new `src/buildInfo.d.ts` declares `declare const __TP_VERSION__: string`; `ipcLink.ts` sets `export const SHELL_VERSION: string = typeof __TP_VERSION__ === 'string' ? __TP_VERSION__ : '0.0.0-dev'` (the `typeof` guard keeps tests that run without the define working). 1.13 `build.sh` already exports `TP_VERSION` before the Sahne build. **Restart rule:** restart only when **both** the daemon version and `SHELL_VERSION` match `^\d+\.\d{3}$` and differ, and only if `localStorage['tp.restartedFor']` is not already that daemon version; write the key just before calling `restart_shell` (localStorage survives the restart, sessionStorage would not and would loop). Development builds (`dev`, `0.0.0-dev`) never restart. Wrap storage access in try/catch; if storage fails, do not restart.
  11. **Command safety:** the tool runs only `dpkg-query`, `apt-get` and `systemctl is-active tahtapilotd`, with fixed arguments; the package path is a full path built by the tool. No shell (`sh -c`).
- **Don't:** install an unsigned package or one whose SHA does not match; run any command from the manifest; wait for an idle board, ask anything on the screen, ask for a password or use `pkexec`/polkit (ADR 0012); any other `--force` option of dpkg or apt; upgrade ETAP's other packages; use a token or secret; depend on the GitHub API (`api.github.com`) — only `releases/…/download`.
- **Acceptance:** `manifest_test.go`: `TestManifestVerifiesSignature` (valid; one changed byte → error; another key → error), `TestManifestRejectsUnknownFieldsAndBadNames`, `TestVersionCompare` (`A.BBB`, `0.0.0-dev` oldest), `TestRolloutBucket` (fixed fingerprint → expected bucket), `TestSourceURLs` (primary and mirror URLs for a given repo and endpoint list), `TestEveryRoundChecks` (two rounds one minute apart → two manifest requests). `updater_test.go`: commands through a fake `runner` interface, network through `httptest`, on every platform: `TestUpdaterInstallsAtOnce` (call order dpkg-query → update → install → is-active; no status file read before the install), `TestUpdaterRetriesInSignalWindow` (signal 30 s old, the first manifest is old, the third is new → installed), `TestUpdaterNoRetryOutsideWindow`, `TestUpdaterFallsBackToMirror` (GitHub 503 → mirror), `TestUpdaterRejectsBadSha`, `TestUpdaterRollsBackWhenServiceFails` (`failedVersion` written, the next round skips that version), `TestUpdaterRollsBackWhenNewVersionNotReported` (service active but `status.json` keeps the old version), `TestUpdaterResumesDownload`, `TestDepsUpgradeOncePerDay`. `status_test.go`: `TestStatusWritesVersion`. `ipcLink.test.ts`: `welcome.version`; `restarts once when the version differs, also during a scene`; `never restarts for dev versions`; `does not restart twice for the same daemon version` (stored key present); `SHELL_VERSION falls back to 0.0.0-dev without the define`. `go test -race` update and board, Linux vet, full gate. Field → `[~]` (a version upgrade is observed after the 1.13 package is installed; User queue).

### Step 1.17b — Instant update signal: GitHub tells the server, the server tells the boards
- **Why:** The user publishes a release and expects every board to notice it within seconds, without any password or click (user decision 2026-10-30, ADR 0012). Polling GitHub more often does not give that and costs every board traffic all day. The board already holds an open long-poll to our server, so the server is the right place to announce a release: GitHub calls the server once (webhook), the server wakes every waiting long-poll, the board starts its update round (1.17 `tahtapilot-update.path`). The 1.17 timer stays as the fallback when the webhook or the server is down.
- **Read:** ADR 0012, 1.17, `internal/server/poll.go`, `internal/server/queue.go` (`pollHub`), `internal/server/probe.go` (IP limiter pattern), `internal/server/server.go` (routes), `internal/protocol/board.go` (`PollResponse`), `internal/board/transport.go` (`LongPoll`, response decoding), `internal/board/daemon.go`, `internal/config/config.go`.
- **Files:** `internal/server/updatehook.go` (new), `internal/server/updatehook_test.go` (new), `internal/server/queue.go` (`notifyAll`), `internal/server/poll.go`, `internal/server/server.go`, `internal/protocol/board.go`, `internal/board/transport.go` + test, `internal/board/updatesignal.go` (new), `internal/board/updatesignal_test.go` (new), `internal/board/daemon.go`, `internal/config/config.go` + test, `docs/PROTOCOL.md` (hook and the `update` field), `docs/SECURITY.md` (hook secret).
- **Decisions (literal):**
  1. **Config (server):** `TP_UPDATE_HOOK_SECRET` (optional, at least 32 characters when set, else a config error). Never logged.
  2. **Endpoint:** `POST /v1/update/hook`. Without a configured secret → 404. Body through `http.MaxBytesReader` ≤ 1 MiB. Header `X-Hub-Signature-256` must be `sha256=<64 lowercase hex>` and equal `HMAC-SHA256(secret, raw body)`, compared with `hmac.Equal`; otherwise 401 `{"error":"bad_signature"}`. Rate limit 30 requests per minute per IP (the probe limiter pattern) → 429. Header `X-GitHub-Event`:
     - `ping` → 204;
     - `release` → decode only `{"action":string,"release":{"tag_name":string}}` (other fields ignored, so here unknown fields are allowed). If `action` ∈ `published`, `released`, `edited` **and** `tag_name` matches `^v\d+\.\d{3}$` → **signal** (item 3), then 204. Anything else → 204 without a signal.
     - any other event → 204.
     The handler logs one line `update hook` with `event`, `action` and `tag` only.
  3. **Signal:** the server keeps `updateSignal` (an `int64` in memory, `atomic`): on a signal it becomes `max(previous + 1, now in Unix milliseconds)`; then `pollHub.notifyAll()` closes every waiting channel, so every held long-poll returns at once. Nothing is written to the database; after a server restart the value starts again from the first signal.
  4. **Poll response:** `protocol.PollResponse` gains a field ``Update int64 `json:"update,omitempty"` `` = the current `updateSignal` on every response (signed as before, D6). `pollHub.notifyAll` is a new method next to `notify` with the same locking.
  5. **Board:** `LongPoll` accepts the new field (the decoder keeps `DisallowUnknownFields`) and passes a non-zero value to `updatesignal.go`. `updatesignal.go`: if the value differs from the content of `/run/tahtapilot/update-now` (missing file = empty), write the decimal value to that file atomically (`WriteFileAtomic`, 0644). `/run/tahtapilot` is the daemon's `RuntimeDirectory` (check `packaging/debian/tahtapilotd.service`; add `RuntimeDirectory=tahtapilot` and `RuntimeDirectoryPreserve=yes` if they are missing — then list the unit in the Günlük as a supporting change). Writing the file is the only thing the daemon does; the root `tahtapilot-update.path` (1.17) starts the round. Write errors are logged once per value and never stop the poll loop.
  6. **Setup:** Claude created the GitHub webhook on 2026-10-30 (`bingoweb/tahtapilot-releases`, payload URL = primary server endpoint + `/v1/update/hook`, `application/json`, only the **Releases** event). Its secret is kept outside the repository and goes into the server environment as `TP_UPDATE_HOOK_SECRET` (User queue `1.17b webhook`). The agent writes no secret anywhere.
- **Don't:** let the hook carry any command, URL or file to the board (it is only a wake-up; the board trusts nothing but the signed manifest); write to the database on a hook; accept a hook without the HMAC; log the secret, the body or the signature header; make the board connect to GitHub for the signal; add a second network connection to the daemon.
- **Acceptance:** `updatehook_test.go`: `TestHookRejectsBadSignature` (missing, wrong, uppercase hex → 401), `TestHookDisabledWithoutSecret` (404), `TestHookPingNoSignal`, `TestHookReleaseSignalsAndWakesPolls` (a held long-poll returns within 1 s with `update` > 0), `TestHookIgnoresOtherTagsAndActions` (`deleted`, `prereleased`, tag `kanal-test` → no signal), `TestHookRateLimit`, `TestHookSecretNeverLogged`. `transport` test: `TestPollAcceptsUpdateField`. `updatesignal_test.go`: `TestSignalWritesOnChange` (same value twice → one write; new value → second write), `TestSignalWriteErrorDoesNotStop`. Config test for the secret length. `go test -race` server and board, Linux vet, full gate. End-to-end (Claude; the webhook already exists, 2026-10-30): a release appears on GitHub → the classroom board starts its round within 10 s (journal) → User queue.

### Step 1.13 — Packaging: one `.deb` with update tool, dependencies and theme
- **Why:** The teacher installs one file; daemon, shell, update tool, units, theme and every dependency come with it (§3 System, ADR 0009). Runs after 1.17 (the update tool must be in the first package, or the first boards can never update themselves).
- **Read:** `packaging/debian/README.md`, `tools/etap-spike/build-sahne.sh` (Docker pattern), `apps/sahne/src-tauri/tauri.conf.json` (`bundle.linux.deb.files`, `beforeBundleCommand`), `packaging/debian/*`, ADR 0009–0011.
- **Files:** `packaging/debian/build.sh` (new), `packaging/debian/smoke.sh` (new), `packaging/debian/README.md`, `packaging/debian/postinst`, `packaging/debian/tahtapilotd.service` (`EnvironmentFile=/usr/lib/tahtapilot/board.env` followed by `EnvironmentFile=-/etc/tahtapilot/board.env`), `apps/sahne/src-tauri/tauri.conf.json` (only the `bundle.linux.deb` fields and `version`).
- **Decisions (literal):**
  1. **Method:** the Tauri deb bundler; Go binaries, units and data enter through `bundle.linux.deb.files`: `/opt/tahtapilot/bin/tahtapilotd`, `/opt/tahtapilot/bin/tahtapilot-update`, `/opt/tahtapilot/bin/tp-netprobe`, `/lib/systemd/system/tahtapilotd.service`, `/lib/systemd/system/tahtapilot-update.service`, `/lib/systemd/system/tahtapilot-update.timer`, `/lib/systemd/system/tahtapilot-update.path`, `/etc/xdg/autostart/tahtapilot-sahne.desktop`, `/usr/share/applications/tahtapilot-sahne.desktop`, `/usr/lib/tahtapilot/board.env` (from the existing `field-resources/board.env`; package defaults live under `/usr/lib` so an upgrade replaces them silently — a file under `/etc` could become a configuration file that stops an unattended upgrade with a question; `/etc/tahtapilot/board.env` stays an optional local override the package never ships), `/usr/share/tahtapilot/release-key.pub` (from `packaging/debian/release-key.pub`), `/usr/share/tahtapilot/build.json`, and `/usr/share/tahtapilot/selftest/ornek.docx`, `ornek-h264.mp4`, `ornek.mp3` (copied from `tools/etap-spike/fixtures/content/`; 1.19 uses them). `postInstallScript` = `packaging/debian/postinst`. The package name must be `tahtapilot`; Tauri's own package name and version are replaced after bundling (item 2, P-12 decided).
  2. **build.sh:** same container as `build-sahne.sh` (`node:26.11.1-bookworm-slim`), same cache volume. Order: `server-key.mjs --check` → `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -trimpath -ldflags "-X …/internal/version.Version=$TP_VERSION"` for `cmd/tahtapilotd`, `cmd/tahtapilot-update` and `cmd/tp-netprobe` → write `build.json` = `{"version":"$TP_VERSION","codename":"<version.Codename>","commit":"$TP_COMMIT","builtAt":"<UTC RFC3339>"}` → the Sahne build with `apps/sahne/.env.production` (1.15; `VITE_TP_THEME=$TP_THEME` when `TP_THEME` is set) → `tauri build --bundles deb --config '{"version":"<TAURI_VERSION>"}' -- --locked` → **repackage (P-12, decided 2026-10-30):** the single `.deb` from `apps/sahne/src-tauri/target/release/bundle/deb/` is unpacked with `dpkg-deb -R <deb> <tmp>`; in `<tmp>/DEBIAN/control` exactly two fields are replaced, `Package: tahtapilot` and `Version: $TP_VERSION`; then `dpkg-deb --root-owner-group --build <tmp> dist/packages/tahtapilot_${TP_VERSION}_amd64.deb` → exactly one `.deb` in `dist/packages/`. `dpkg-deb` is part of `dpkg` in the build container; nothing is installed for it; apart from the unit file modes (D33) no other file of the package changes. `TP_VERSION` default `0.0.0-dev`; any other value must match `^[0-9]+\.[0-9]{3}$`, otherwise `build.sh` fails. `TP_VERSION` goes unchanged to Go `-ldflags`, `build.json`, the Sahne build and the Debian `Version`. `TAURI_VERSION` exists only for Tauri's SemVer check: `0.0.0-dev` for the default, otherwise `A.<BBB as an integer>.0` (`0.023` → `0.23.0`, `1.000` → `1.0.0`); it appears nowhere else. `tauri.conf.json` keeps `version` `0.0.0` and its `productName`. `TP_COMMIT` default forty zeros. Go is installed in the container with the version in `go.mod`.
  3. **Theme:** build time only (1.15). No runtime theme file, no `TP_THEME_FILE`, no `welcome.theme`.
  4. **Dependencies (ADR 0009):** `bundle.linux.deb.depends`: `libwebkit2gtk-4.1-0`, `gstreamer1.0-plugins-good`, `gstreamer1.0-libav`, `libreoffice-writer`, `libreoffice-impress`, `libreoffice-calc`, `adduser`. First install: double-click the `.deb` → Pardus Package Installer installs it with its dependencies (admin password). `postinst`: `systemctl daemon-reload`, `systemctl enable tahtapilotd.service`, `systemctl restart tahtapilotd.service` (an upgrade must run the new binary at once; `enable --now` would leave the old process running), `systemctl enable --now tahtapilot-update.timer`, `systemctl enable --now tahtapilot-update.path` (each `|| true`); no network access.
  5. **smoke.sh:** in a clean `pardus/yirmiuc:23.5` container with the ETAP repository added (`deb http://depo.etap.org.tr/etap yirmiuc main contrib non-free non-free-firmware`; not the `tools/etap-docker` image; **P-13, decided 2026-10-30:** before `apt-get update` one `sed` replaces `http://depo.pardus.org.tr` with `https://ulakbimdepo2.pardus.org.tr` in `/etc/apt/sources.list`, so the three Pardus lines `pardus yirmiuc`, `pardus yirmiuc-deb` and `guvenlik yirmiuc-deb` use that mirror; only the test container is changed, the ETAP line stays as it is) run `apt-get update` and `apt-get -o Acquire::Retries=3 install -y ./<deb>`; check: `dpkg-deb -f <deb> Package Version` gives `tahtapilot` and `$TP_VERSION`, after the install `dpkg-query -W -f='${Version}' tahtapilot` equals `$TP_VERSION` (the 1.17 updater reads it), dependencies came from the repositories, files and permissions (`tahtapilotd`, `tahtapilot-update` 0755), `tahtapilotd --version` prints `$TP_VERSION (<codename>)` (a new `--version` flag in `cmd/tahtapilotd/main.go` that prints this one line and exits), `systemd-analyze verify` for the four units, `TP_SERVER_PUBKEY` set in `/usr/lib/tahtapilot/board.env`, no file of the package under `/etc` except the autostart entry, `dpkg-query --showformat='${Conffiles}\n' --show tahtapilot` lists nothing but that entry, an upgrade from the same package with a changed `board.env` finishes with `apt-get … -y install` and stdin `/dev/null` without any question, `release-key.pub` present, `build.json` valid JSON with the given version and commit, a `sahin-sevin-logo` file inside the Sahne bundle. Last line `SMOKE OK`.
  6. **Field:** User queue line `1.13 field`: the package is installed on a real ETAP board; the board enrolls by itself (ADR 0011); the handle appears. The rest of the field checklist runs at Kapı 1.
- **Don't:** Snap/Flatpak/AppImage; a secret in the package (the release **public** key and `TP_ACTIVATION_CODE=open` are not secrets, ADR 0011); a second package manager; network access in `postinst`; editing any control field other than `Package` and `Version`.
- **Acceptance:** `build.sh` and `smoke.sh` pass in Docker (`SMOKE OK`) twice: with the default `TP_VERSION` and with `TP_VERSION=0.023`; full gate; field → `[~]`.
- **Kanıt:** 2026-10-30: both `0.0.0-dev` and `0.023` built in Node/Debian 12; clean Pardus 23.5 `smoke.sh` ended `SMOKE OK` twice; full gate ended `Hepsi geçti.`. Real ETAP field check is `[~]`.

### Step 1.18 — Release pipeline: continuous releases, four-digit versions, one channel, mirror
- **Why:** Every code change on `main` that passes the gate becomes a signed release at once, and **every board installs it at the same time** (user decision 2026-10-30, ADR 0012 item 6). There is no test channel and no manual promotion; the gate, the signature, the board health check with rollback (1.17) and the self-test (1.19) protect the boards.
- **Read:** ADR 0009–0010, `.github/workflows/ci.yml` (the `gate` job), 1.13 `packaging/debian/build.sh`, 1.17 manifest format, `internal/server/server.go`, `internal/server/probe.go` (unsigned endpoint and IP limiter pattern).
- **Files:** `cmd/tp-release/main.go` (new), `cmd/tp-release/main_test.go` (new), `.github/workflows/ci.yml` (only a new `release` job; do not touch the `gate` job), `internal/server/updatemirror.go` (new), `internal/server/updatemirror_test.go` (new), `internal/server/server.go`, `internal/config/config.go` + test (`TP_UPDATE_REPO` on the server), `packaging/debian/README.md` (releasing), `docs/PROTOCOL.md` (update endpoints).
- **Decisions (literal):**
  1. **`tp-release` (developer/CI tool, never on a board):**
     - `tp-release keygen -out <file>` → writes the Ed25519 private seed (32 bytes, unpadded base64url) to `<file>` with mode 0600 and prints only the public key as one line; it **never** prints the private key. (Claude already created the current key with OpenSSL; keygen exists for rotation.)
     - `tp-release next-version -last <A.BBB|none> -message-file <file>` → ADR 0010 table: a line `Sürüm: A.BBB` in the message → that version (must be greater than `last`, else error); last line `Card: D<n>`/`Card: B<n>` → `BBB+1`; last line `Card: <digit>.<digits…>` → next ten (`BBB/10*10+10`); anything else → `BBB+1`. `BBB` above 999 → `A+1`, `BBB=000`. `none` → `0.001`. Output: one line with the version.
     - `tp-release sign -key-env TP_RELEASE_SIGNING_KEY -deb <path> -version <A.BBB> -commit <sha> -rollout <0..100> -out <dir>` → `manifest.json` in the 1.17 format (fixed field order, `codename` from `version.Codename`, `publishedAt` UTC) and `manifest.json.sig`. The key is read only from the environment variable.
  2. **`ci.yml` `release` job:** `needs: gate`; only on `push`, and only when at least one file changed in the push range is outside `docs/`, `*.md`, `.context7/`, `.talvora/` **and** the last commit does not end with `Card: P-`. Concurrency group `release` (queued, never cancelled). Steps:
     1. last version: `gh release list --repo bingoweb/tahtapilot-releases --limit 100 --json tagName` → the greatest tag matching `^v\d+\.\d{3}$` (or `none`);
     2. `tp-release next-version`;
     3. `TP_VERSION=<version> TP_COMMIT=${{ github.sha }} packaging/debian/build.sh` (1.13);
     4. `tp-release sign … -rollout 100`;
     5. `gh release create v<version> --repo bingoweb/tahtapilot-releases --latest --title "TahtaPilot <version> (<codename>)" --notes-file <notes> <deb> manifest.json manifest.json.sig` (never `--prerelease`, never `--draft`; if `releases/latest` briefly points to the new release before its files are uploaded, a board gets 404, tries the mirror and the 1.17 signal window retries). `<notes>` = the subject lines of the commits in the push range, newest first, one `- ` line each, without `Card:` lines and without commits whose last line is `Card: P-…`, at most 20 lines; then an empty line and `Kaynak: <first 7 characters of the sha>`.
     The secrets `TP_RELEASE_SIGNING_KEY` and `TP_RELEASES_TOKEN` (as `GH_TOKEN`) are used only in this job; if either is missing the job prints `::notice::release secrets not configured` and succeeds without publishing. Secret values are never printed.
  3. **One channel:** no test channel, no channel package, no promotion. A bad version is fixed by the next release (a higher number) or, by the user's decision, by a release with `Sürüm:` that reverts the code; boards never downgrade by themselves except the 1.17 health rollback.
  5. **Server mirror:** `GET /v1/update/{file}`, unsigned and read-only. `file` ∈ `manifest.json`, `manifest.json.sig` or `^tahtapilot_\d+\.\d{3}_amd64\.deb$`; everything else 404.
     - Manifest and signature come from `releases/latest/download` and are cached in memory for 30 s; a hook signal (1.17b) clears the cache.
     - A package comes from `releases/download/v<version>/<file>`, is cached on disk in `<TP_DB dir>/update-cache/`, at most 3 packages.
     - Packages are served with `http.ServeContent` (Range).
     - The mirror never verifies (the board does) or modifies content.
     - Rate limit: 30 requests per minute per IP; above that 429.
- **Don't:** write the private key to the repository, a log or output; change the `gate` job; publish a commit that failed the gate; modify content in the mirror; put source code into `tahtapilot-releases`; create prereleases, drafts or a channel.
- **Acceptance:** `cmd/tp-release/main_test.go`: `TestKeygenWritesPrivateOnlyToFile` (stdout holds only the public key; the file mode is **asserted** on Linux via `runtime.GOOS`, the test is never skipped), `TestNextVersion` (table: `none`→`0.001`; `0.014`+`Card: D3`→`0.015`; `0.014`+`Card: 2.3`→`0.020`; `0.020`+`Card: 2.4`→`0.030`; `0.999`+`Card: D1`→`1.000`; `Sürüm: 1.000`→`1.000`; `Sürüm: 0.010` below last → error), `TestSignProducesVerifiableManifest` (verified by the 1.17 `manifest.go`). `updatemirror_test.go` (`httptest` fake GitHub): `TestMirrorServesAndCaches`, `TestMirrorRangeOnDeb`, `TestMirrorRejectsOtherNames`, `TestMirrorRateLimit`. `go test -race` server and tp-release, Linux vet, full gate. The end-to-end run (after the user adds the secrets) is Claude's: one code commit → a `v0.00x` release marked latest → every board installs it → User queue.
- **Kanıt:** 2026-10-30: tp-release keygen, version and sign tests; server mirror cache, Range, file-name and rate-limit tests; TP_UPDATE_REPO validation. Go race, Linux vet, YAML/Bash checks and full gate (`Hepsi geçti.`) passed. Live signed release and board installation [~].

### Step 1.18b — The public release page updates itself
- **Why:** The public page of `bingoweb/tahtapilot-releases` tells teachers what TahtaPilot is, what works today and what is planned (user request 2026-10-29). Claude writes its content in this repository; the pipeline publishes it and fills the latest version and the release history on every release, so the page never goes stale.
- **Read:** `docs/release-page/README.md` (the template, Turkish), `docs/release-page/LICENSE.md`, `docs/release-page/assets/`, 1.18 (`release` job).
- **Files:** `cmd/tp-release/page.go` (new), `cmd/tp-release/page_test.go` (new), `cmd/tp-release/main.go` (new `page` subcommand), `.github/workflows/ci.yml` (new `release-page` job), `docs/release-page/CHANGELOG.md` (new, containing exactly the line `# Yenilikler` — Claude fills it).
- **Decisions (literal):**
  1. **Template markers:** only `<!-- AUTO:LATEST -->…<!-- /AUTO:LATEST -->` and `<!-- AUTO:HISTORY -->…<!-- /AUTO:HISTORY -->` are generated; everything else, including `AUTO:STATUS` and `AUTO:SCREENSHOTS`, is copied unchanged (Claude edits those by hand).
  2. **`tp-release page -template docs/release-page/README.md -changelog docs/release-page/CHANGELOG.md -latest <A.BBB|none> -date <YYYY-MM-DD> -out <file>`:**
     - LATEST with a version → `<p align="center"><b>Son sürüm: <A.BBB> (<codename>)</b> · <D Ay YYYY> · <a href="../../releases/latest">İndir</a></p>`; Turkish month names `Ocak Şubat Mart Nisan Mayıs Haziran Temmuz Ağustos Eylül Ekim Kasım Aralık`, day without a leading zero (e.g. `2 Kasım 2026`). With `none` the marker content stays as in the template.
     - HISTORY → a table `| Sürüm | Tarih | Yenilikler |` with at most the 10 newest changelog sections. A section is `## <A.BBB> — <YYYY-MM-DD>` followed by `- ` bullet lines; the row text is the bullets joined with `; `, cut to 160 characters with `…` if longer; the date column uses the same Turkish date format. With no sections the template content stays.
     - The output keeps the template byte for byte outside the two markers.
  3. **`release-page` job:** runs on `push` when `docs/release-page/**` changed, and after the `release` job. It reads the latest version (`gh release view --repo bingoweb/tahtapilot-releases --json tagName` without a tag = `releases/latest`; `none` if there is none), renders the page, clones `bingoweb/tahtapilot-releases` with `TP_RELEASES_TOKEN`, copies `README.md` (rendered), `LICENSE.md` and `assets/*`, and commits only when something changed, with the message `Sayfa güncellendi` + empty line + `Kaynak: <first 7 characters of the sha>` and author `TahtaPilot <6751394+bingoweb@users.noreply.github.com>`. Without the secret the job prints `::notice::release secrets not configured` and succeeds.
- **Don't:** generate or change Turkish wording beyond the two markers; mention network, hosting or infrastructure details anywhere on the page or in notes; delete files in the releases repository other than overwriting `README.md`, `LICENSE.md` and `assets/*`.
- **Acceptance:** `page_test.go`: `TestPageLatest` (version and Turkish date; `none` keeps the template), `TestPageHistory` (11 sections → 10 rows, newest first; long text cut with `…`), `TestPageKeepsTemplateOutsideMarkers`. Full gate. Claude checks the first real run on GitHub.
- **Kanıt:** 2026-10-30: three page acceptance tests failed before implementation and passed after; Go race, 11 Bash syntax blocks and full gate (Hepsi geçti.) passed. First live GitHub page sync [~] pending Claude.

### Step 1.19 — Board self-test and its result as a GitHub commit status (remote testing)
- **Why:** The user pushes a commit from home; every board installs the new version and tests itself, and the classroom board's result (and every other board's) appears on GitHub next to that commit as ✅/❌ (ADR 0010 items 5–6, ADR 0012).
- **Read:** ADR 0010, 1.17 (`status.json`, `welcome.version`), 1.13 (`build.json`, `/usr/share/tahtapilot/selftest/`), `internal/board/ipc.go` (`hello` version), `internal/board/transport.go` (`LongPoll`, signed request pattern), `internal/server/lease.go` (`withBoardAuth` endpoint pattern), `internal/server/store/migrations/`, `tools/etap-docker/check.sh` (the same checks).
- **Files:** `internal/board/selftest.go` (new), `internal/board/selftest_test.go` (new), `internal/board/convert.go` (new — 2.3 reuses it), `internal/board/convert_test.go` (new), `internal/board/report.go` (new; signed client), `internal/board/daemon.go`, `internal/server/report.go` (new), `internal/server/report_test.go` (new), `internal/server/ghstatus.go` (new), `internal/server/ghstatus_test.go` (new), `internal/server/store/migrations/0003_reports.sql` (new), `internal/server/server.go`, `internal/config/config.go` + test, `docs/PROTOCOL.md` (report endpoint), `docs/SECURITY.md` (report and GitHub token).
- **Decisions (literal):**
  1. **When:** at start the daemon reads `{version, commit}` from `/usr/share/tahtapilot/build.json`. If `version` differs from the one in `<StateDir>/selftest.json` (or the file is missing) the self-test runs. After the report is delivered, `selftest.json` = `{"version":…,"at":…}` is written atomically. The same version never runs the self-test twice.
  2. **Checks, in this order** (`checks[]`, each `{name, state: "passed"|"failed", detail}`; `detail` ≤ 120 characters, no personal data):
     - `version` — `build.json` equals `internal/version.Version`.
     - `server` — the first successful signed long-poll after start (wait ≤ 120 s).
     - `shell` — the shell sent `hello` with this version (wait ≤ 180 s). If it does not, `detail` is `"shell not connected (session closed?)"`.
     - `office` — `convert.go` turns `/usr/share/tahtapilot/selftest/ornek.docx` into PDF; output starts with `%PDF-` and has at least 1 page. `detail` `"<ms> ms, <n> pages"`.
     - `media` — `gst-launch-1.0 -q filesrc location=<file> ! decodebin ! fakesink sync=false`, 60 s limit, for `ornek-h264.mp4` and `ornek.mp3`. `detail` lists the files that passed.
  3. **`convert.go`:** `var sofficeCmd = "soffice"`. Command `soffice -env:UserInstallation=file:///var/lib/tahtapilot/lo-profile --headless --norestore --nolockcheck --convert-to pdf --outdir <dir> <file>`; environment only `HOME=/var/lib/tahtapilot`, `PATH=/usr/bin:/bin`, `LANG=tr_TR.UTF-8`; time limit **120 s** (`exec.CommandContext`), one conversion at a time. Missing output or output not starting with `%PDF-` → error; `soffice` not found → error. The self-test uses its own temporary output directory and deletes it afterwards.
  4. **Report:** signed `POST /v1/board/report` (`withBoardAuth`, body ≤ 16 KiB). Body `{"version","commit","checks":[…],"at":<Unix s>}`. Response: D6-signed 204. If delivery fails, at most 10 attempts with `PollRetryDelay`.
  5. **Server:** `0003_reports.sql` → `board_reports(id INTEGER PRIMARY KEY, board_id TEXT NOT NULL REFERENCES boards(id), received_at INTEGER NOT NULL, body TEXT NOT NULL)`. Keep the last 50 rows per board; older ones are deleted in the same transaction. The body is validated: no unknown fields, `version` `^\d+\.\d{3}$`, `commit` `^[0-9a-f]{40}$`, `checks` 1…8 items with names from the five above. Invalid → 400 `{"error":"bad_request"}`.
  6. **GitHub commit status (`ghstatus.go`):** when `TP_GITHUB_STATUS_TOKEN` and `TP_GITHUB_STATUS_REPO` (default `bingoweb/TahtaPilot`) are set, after storing the report, in the background:
     - request: `POST https://api.github.com/repos/<repo>/statuses/<commit>` with headers `Authorization: Bearer <token>`, `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`;
     - body: `{"state":"success"|"failure","context":"tahta/<boards.name>","description":"<summary>"}`;
     - `state` is `success` only if every check `passed`;
     - `description` ≤ 140 characters, Turkish, for example `"0.023 · 5/5 geçti"` or `"0.023 · shell, office başarısız"`;
     - 10 s timeout, one attempt, errors are only logged.
     The token is never logged or returned. Without the variables nothing is sent to GitHub.
- **Don't:** file names, screenshots, student/teacher data, IP addresses or keys in a report; run the self-test on every start; write to GitHub from the board (the token lives only on the server); roll back automatically on a failed self-test (that is 1.17's `is-active` health check).
- **Acceptance:** `selftest_test.go` (fake clock, fake shell, fake command runner): `TestSelftestRunsOncePerVersion`, `TestSelftestReportsShellMissing`, `TestSelftestOfficeAndMedia`. `convert_test.go` (fake `soffice` = the test binary itself, on every platform, never `t.Skip`; **P-16, decided:** the production environment stays exactly the three variables, so the fake is selected without any environment variable: `TestMain` checks whether `os.Args` contains `--convert-to`; if so it behaves as `soffice` and exits before `m.Run()`, otherwise it runs the tests. The fake's behaviour is chosen by the input file name: `ok.docx` writes `<outdir>/ok.pdf` starting with `%PDF-`; `bad.docx` writes a file not starting with `%PDF-`; `none.docx` writes nothing and exits 0; `slow.docx` sleeps longer than the test's time limit. The test sets `sofficeCmd = os.Args[0]` and a short time limit through a package variable used only by `convert.go`): `TestConvertProducesPdf`, `TestConvertTimeout` (the fake sleeps → error, process killed), `TestConvertMissingBinary`. `report_test.go`: `TestBoardReportStoresLast50`, `TestBoardReportRejectsBadBody`, `TestBoardReportRequiresSignature`. `ghstatus_test.go` (`httptest` fake GitHub): `TestStatusSuccessAndFailure` (path, headers, body), `TestStatusSkippedWithoutToken`, `TestStatusTokenNeverLogged`. `go test -race` board and server, Linux vet, full gate. Field → `[~]`: Claude verifies that a commit receives a `tahta/<name>` status from the classroom board.
- **Kanıt:** 2026-10-30: prescribed red/green acceptance tests, board/server Go race, Linux vet and full gate (`Hepsi geçti.`) passed; real Pardus ETAP 23 GitHub commit status [~] pending Claude/user field verification.

### Step 1.20 — The server updates itself from releases too
- **Why:** If server cards (1.10a, 1.19, 2.2) wait for manual deployment, the remote-test loop breaks. The server updates itself from signed releases with the same guarantees (ADR 0009/0010). The release also carries the phone app (Kumanda build), otherwise phones have nothing to open.
- **Read:** ADR 0009–0010, 1.17 (`internal/update`), 1.18 (release pipeline), `infra/vps/` (existing units), 1.10a item 9 (`TP_WEB_DIR`).
- **Files:** `cmd/tahtapilot-server-update/main.go` (new), `internal/update/server.go` (new), `internal/update/server_test.go` (new), `infra/vps/tahtapilot-server-update.service` (new), `infra/vps/tahtapilot-server-update.timer` (new), `infra/vps/tahtapilot-server.service` (`ExecStart` and `TP_WEB_DIR` to the `current` link), `infra/vps/README.md`, `.github/workflows/ci.yml` (the 1.18 `release` job also builds and uploads the server binary and the web bundle), `cmd/tp-release/main.go` (manifest `server` and `web` fields).
- **Decisions (literal):**
  1. **Release:** every version also contains `tahtapilot-server_<A.BBB>_linux_amd64` (CGO disabled) and `tahtapilot-web_<A.BBB>.tar.gz` (the `apps/kumanda` production build, `dist/` contents at the archive root). The manifest gains `"server":{"file","sha256","size"}` and `"web":{"file","sha256","size"}`; the signature covers the whole manifest.
  2. **Same release as the boards:** the server follows `releases/latest` like every board (ADR 0012 item 6). Server and board code of one release work together, and the server stays compatible with the previous board version for the minutes in which boards are still updating.
  3. **VPS tool:** `tahtapilot-server-update.timer` every 2 min, plus an immediate round after a hook signal (1.17b: the server touches `/run/tahtapilot-server/update-now`; a `.path` unit as in 1.17). Download, signature and SHA checks with the 1.17 `internal/update` code. Then:
     1. the binary goes to `/opt/tahtapilot-server/releases/<version>/tahtapilot-server` and the web bundle is extracted to `/opt/tahtapilot-server/releases/<version>/web/` (archive entries with `..` or absolute paths are rejected);
     2. the symlink `/opt/tahtapilot-server/current` is switched atomically;
     3. `systemctl restart tahtapilot-server`;
     4. if `http://127.0.0.1:8080/healthz` does not return `product=tahtapilot` and the new version within 30 s, the link goes back to the previous version and the service restarts.
     The last 3 versions are kept. Database migrations only move forward; if the previous binary cannot open the newer schema (`user_version` newer), this is logged and the new version stays running.
  4. **One-time setup by the user, or by Claude with the user's permission** (§6.18, User queue). `infra/vps/README.md` lists the steps: copy the units, put `release-key.pub` into `/etc/tahtapilot-server/`, set `TP_WEB_DIR=/opt/tahtapilot-server/current/web`, enable the timer.
- **Don't:** roll back the database; touch Cloudflare/Tunnel settings; write a token or key into the repository.
- **Acceptance:** `server_test.go`: `TestServerUpdateSwapsAndChecksHealth` (fake health), `TestServerUpdateRollsBack`, `TestServerUpdateKeepsThree`, `TestWebBundleRejectsTraversal`. Linux vet, full gate. Setup → User queue line `1.20 VPS`.
- **Kanıt:** 2026-10-30: four red/green acceptance cases, signed asset verification, Go race and 10 repeated rollback checks, Linux vet/build, phone production build, 12 workflow Bash syntax checks and full gate (`Hepsi geçti.`) passed. One-time VPS setup [~] pending user/Claude.

### Step 1.10b — Phone: device key and CloudLink
- **Why:** The phone app's only path to the board is `BoardLink`; `CloudLink` speaks the 1.10a WebSocket. The key never leaves the device (SECURITY §2). **Seamless session (user decision 2026-10-30):** every teacher owns one board and must never have to reconnect by hand during the day — not after the phone sleeps, the tab goes to the background, the browser is closed or the phone restarts. Only a deleted browser storage (or a revoked device) needs the QR again.
- **Read:** `apps/kumanda/src/link/*`, PROTOCOL §6, §7.3 (1.10a), SECURITY §2.
- **Files:** `apps/kumanda/src/link/deviceKey.ts` (new), `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/BoardLink.ts`, `apps/kumanda/src/link/cloudLink.test.ts` (new), `apps/kumanda/package.json` (only the script `"test": "vitest run --passWithNoTests"`, as in the stage app), `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  - `deviceKey.ts`: IndexedDB database `tahtapilot`, version 1, object store `keys`, key `device`. `export async function deviceKey(): Promise<CryptoKeyPair>` — reads the pair if present, otherwise `crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, false, ['sign', 'verify'])` and stores it; right after generating a new key call `navigator.storage?.persist?.()` once (result ignored; it makes the browser less likely to clear storage and needs no installation). `export async function publicKeyBase64(keys): Promise<string>` → `exportKey('raw', keys.publicKey)` (65 bytes) as unpadded base64url. `export async function signChallenge(keys, nonce): Promise<string>` → the result of `sign({ name: 'ECDSA', hash: 'SHA-256' }, privateKey, utf8("tahtapilot-controller-v1\n" + nonce))` (64 bytes) as base64url.
  - `CloudLink(url: string)` — `url` = `` `${location.origin.replace(/^http/, 'ws')}/v1/controller/ws` `` (given by `main.tsx`). States: while connecting `connecting`; `ready` + `board.online:true` → `board-online`; `ready` + `false` → `board-waiting`; no connection → `offline`.
  - `send(type, args)`: envelope `{v:1, kind:'intent', id:newIntentId(), baseRev:<last state.rev or 0>, type, args}`; pending intents in a `Map<id, …>`; frame `{"t":"intent","env":…}`. Resolve when an `ack` with the same `id` arrives. Without an ack within 10 s reject with `Error(strings.connection.noAck)` but **keep** the intent pending; after reconnecting, every pending intent at most **30 s** old is sent again with the **same id**; older ones are dropped and rejected with `Error(strings.connection.noAck)` (D22: the server never runs stale commands).
  - State: a `state` `snapshot` inside `{"t":"out"}` replaces the state; a `patch` is applied with `applyPatch` (`@tahtapilot/core`) only if `rev` is exactly the previous plus 1, otherwise send `{"t":"sync"}` and wait for a snapshot.
  - Heartbeat: after `ready`, `{"t":"ping"}` every 25 s. `clockOffsetMs()` = `challenge.serverTime − Date.now()` at the moment it arrives.
  - **Reconnecting (seamless session):**
    1. After any close other than 4401, 4409 and 4410, reconnect with delays 1, 2, 4, 8, 10, 10… s, ±20%, forever.
    2. **Wake triggers:** on `document.visibilitychange` to `visible`, `window` `online`, `pageshow` and `focus`, if the socket is not open or connecting, reset the delay and connect **at once** (no waiting for the backoff timer). The phone coming out of sleep or the tab coming back to the front reconnects within one round trip.
    3. **4409 `replaced` and 4410 `ended` (or the frames `{"t":"replaced"}` / `{"t":"ended"}`):** do not start the backoff loop; set status `standby`, call `onReplaced` / `onEnded`. The next wake trigger (item 2) **or** the next `send()` connects again automatically (the front tab or the teacher's next touch takes control back; nothing needs a dedicated button).
    4. `send()` while not connected: start connecting if not already, keep the intent pending and send it after `ready` (still subject to the 30 s age limit above).
  - **Last known state:** every applied state is also written to `localStorage['tp.lastState']` (JSON of `BoardState`; it holds no personal data). `CloudLink` starts with that state (if it parses with the same strict check the stage uses for snapshots) so the phone shows the board at once after a reload or a restart, then replaces it with the `sync` snapshot after `ready`. A parse failure deletes the key.
  - `LinkStatus` gains `'standby'` (BoardLink type).
  - `BoardLink` gains optional `onReplaced?(cb: () => void): void`, `onEnded?(cb: () => void): void`, `onForgotten?(cb: () => void): void` and `reconnect(): void` (DemoLink leaves them empty). Close code **4401** is the only permanent stop: call `onForgotten`, never reconnect (state `offline`); 1.8d returns the phone to the pairing screens.
  - New strings (`strings.connection`): `noAck: 'Tahta yanıt vermedi. Bağlantıyı kontrol edip tekrar dene.'`, `replaced: 'Kontrol başka bir cihaza geçti.'`.
- **Don't:** run the reducer (only `applyPatch`); make the key extractable; write the key to `localStorage`; optimistic updates (only those allowed in PROTOCOL §6, none in this card).
- **Acceptance (`cloudLink.test.ts`, vitest; fake `WebSocket` class and fake `deviceKey`):** `auth sends key and signature`, `resends unacked intents with the same id after reconnect`, `applies consecutive patches and asks for sync on a gap`, `maps board online/offline to link status`, `waits in standby after replaced and reconnects on the next wake trigger`, `waits in standby after 4410 and reconnects on the next send`, `reconnects at once on visibilitychange visible and online`, `calls onForgotten on 4401 and never reconnects`, `starts with the last known state from localStorage and drops an invalid one`, `drops pending intents older than 30 s`, `rejects with noAck after 10 s but keeps the intent pending` (fake timers).
- **Kanıt:** 2026-10-30: the phone tests were red against the CloudLink stub, then all twelve passed including queued intent and heartbeat. WebCrypto/IndexedDB requirements verified with Context7; TypeScript, production Kumanda build and full gate (`Hepsi geçti.`) passed. Real phone connection and visual checks remain [~] after 1.8d.

### Step 1.8d — Phone: pairing screens
- **Why:** On first use the teacher scans the QR on the board, enters a name and, once the board approves, lands on the Live tab (SECURITY §2, UX §3). Daily use needs no approval.
- **Read:** UX §3, ASSETS.md (illustrations `eslestirme-qr`, `eslestirme-onay`, `hosgeldin`; icons `tahta`, `telefon`, `uyari`; animations `tp-scene-enter`, `tp-spin`), the 1.8b endpoints, 1.10b `deviceKey.ts`.
- **Files:** `apps/kumanda/src/pairing/Pairing.tsx` (new), `apps/kumanda/src/pairing/pairingApi.ts` (new), `apps/kumanda/src/pairing/pairingApi.test.ts` (new), `apps/kumanda/src/pairing/entry.ts` (new), `apps/kumanda/src/pairing/entry.test.ts` (new), `apps/kumanda/src/main.tsx`, `apps/kumanda/src/app.css`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  - Paired flag: `localStorage['tp.paired'] = '1'` only after `approved`. Without it `main.tsx` renders `Pairing` instead of `App`; with it `App` + `CloudLink`.
  - Entry: a path `/e/<invite>` (22 characters) carries an invite. Otherwise screen **A** (information only).
  - **Known phone (daily door):** when `tp.paired === '1'` and the path is `/e/<invite>`, the invite is **not used** (no redeem): `history.replaceState(null, '', '/')`, then `App` + `CloudLink` directly. The decision is a pure function: `apps/kumanda/src/pairing/entry.ts` → `export function entryRoute(paired: boolean, path: string): 'app' | 'redeem' | 'scan'` (`paired` → `'app'`; otherwise a valid `/e/<22>` → `'redeem'`; anything else → `'scan'`).
  - **Forgotten phone:** if `CloudLink` closes with 4401 (1.10b `onForgotten`), delete `tp.paired`; `Pairing` opens screen A and shows `pairing.forgotten` "Bu telefon artık tanınmıyor. Tahtada “Telefonla bağlan”a dokun ve kodu yeniden okut." above it.
  - **Logo and credit (1.15):** `SchoolMark` 64 px at the top of every screen; `Credit width={200}` at the bottom of A and D.
  - Screens (each with `tp-scene-enter`, a 160 × 160 illustration in the middle, title and text below it, the primary button in the bottom 40%):
    - **A — no invite:** `eslestirme-qr`; `pairing.scanTitle` "Tahtadaki kodu okut"; `pairing.scanHint` "Tahtanın kenarındaki menüden “Telefonla bağlan”a dokun, çıkan kodu telefonun kamerasıyla okut."
    - **B — name:** `eslestirme-qr`; `pairing.nameTitle` "Bu telefona bir ad ver"; a text field (label `pairing.nameLabel` "Tahtada görünecek ad", at most 40 characters, empty by default); button `pairing.connect` "Bağlan" (disabled while the name is empty). Submitting calls `redeem`.
    - **C — waiting for approval:** `eslestirme-onay`; `pairing.waitTitle` "Tahtada “Onayla”ya dokun"; `pairing.waitHint` "Onay 5 dakika içinde verilmezse yeniden başla."; `yukleniyor` icon with `tp-spin`. `GET /v1/pair/status/{id}` every 2 s.
    - **D — done:** `hosgeldin`; `pairing.doneTitle` "Hazır!"; `pairing.doneHint` "Bir dahaki sefere tahtadaki kodu okutman ya da bu sayfayı açman yeterli; onay gerekmez."; under it, smaller, `pairing.homeHint` "İstersen bu sayfayı telefonunun ana ekranına ekle, tek dokunuşla açılır." (information only, no install prompt); button `pairing.start` "Başla" → write `tp.paired`, change the path to `/` (`history.replaceState`), open `App`.
    - **Error:** `uyari` icon and one line: 410 → `pairing.inviteGone` "Bu kodun süresi dolmuş. Tahtadaki yeni kodu okut."; `rejected` → `pairing.rejected` "Tahtada reddedildi. Tekrar denemek için yeni kodu okut."; `expired` → `pairing.expired` "Onay süresi doldu. Tahtadaki yeni kodu okut."; 429 → `pairing.rateLimited` "Çok fazla deneme. Bir dakika sonra tekrar dene."; network error → `connection.offline`. The error screen returns to A (the invite counts as used).
  - `pairingApi.ts`: `redeem(invite, name, keys)` → `POST /v1/pair/redeem` with body `{invite, devicePublicKey, deviceName}`; `pairingStatus(id)`. Return type `{ kind: 'ok', pairingId, status } | { kind: 'gone' | 'rate' | 'bad' | 'network' }`.
- **Don't:** approve on the phone; store the invite token; pairing by typed code (out of scope); new visuals.
- **Acceptance:** `pairingApi.test.ts` (fake `fetch`): `redeem maps 200/410/429/400/network`, `status maps pending/approved/rejected/expired`; `entry.test.ts`: `paired phone ignores invite`, `unpaired phone with invite redeems`, `bad invite path scans`. Visual: A–D and one error screen at 320 and 390 px wide → `[~] visual check pending (Claude)`.
- **Kanıt:** 2026-10-30: route and API acceptance tests were red until their modules existed, then all fourteen passed; prior CloudLink tests also passed. TypeScript, phone build and the full quality gate (`Hepsi geçti.`) passed. Phone visual QA at 320/390 px and live board approval remain [~] pending Claude/user.

### Step 1.7b — Daemon ↔ stage: invite request and ownership
- **Why:** The QR card (1.7c) gets the invite address from the daemon; while the board has no owner the QR appears by itself (UX §2 `idle`).
- **Read:** the 1.7a endpoint contract, `internal/board/pairing.go`, `link.go`, `ipc.go`, `apps/sahne/src/ipcLink.ts`.
- **Files:** `internal/board/invite.go` (new), `internal/board/invite_test.go` (new), `internal/board/ipc.go`, `internal/board/ipc_snapshot_test.go` or a new `ipc_paired_test.go`, `internal/board/link.go`, `internal/board/link_test.go`, `apps/sahne/src/ipcLink.ts`, `apps/sahne/src/ipcLink.test.ts`, `docs/PROTOCOL.md` (§8).
- **Decisions (literal):**
  - `type Invite struct { URL string; ExpiresAt int64 }`; `func (l *LongPoll) Invite(ctx context.Context) (Invite, error)`: signed bodiless `POST /v1/board/invite`; only a signed 200 counts; body without unknown fields `{"invite","url","expiresAt"}`; `invite` matches the 22-character pattern; `url` starts with `https://` and ends with `"/e/" + invite`; otherwise `ErrPollStatus`. Body limit 1024 bytes.
  - `Frame` fields: `URL string `json:"url,omitempty"`` (invite), `ExpiresAt int64 `json:"expiresAt,omitempty"`` (invite), `Paired *bool `json:"paired,omitempty"`` (welcome).
  - Shell → daemon `{"t":"invite-request"}` → `link` calls `Invite` in its own goroutine (one attempt) → daemon → shell `{"t":"invite","url":…,"expiresAt":…}`; on error `{"t":"invite-error"}`; before enrollment also `invite-error`.
  - Ownership: `IPCServer.MarkPaired() error` — `<StateDir>/owner.json` with exactly `{"paired":true}\n`, `identity.WriteFileAtomic`, 0600; then a new `welcome` to the connected shell. `welcome` always carries `paired` (`true` if `owner.json` exists, else `false`; no field when `StateDir` is empty). `link.decide` calls `MarkPaired` after receiving `"approved"` (added to the `shell` interface).
  - Stage `ipcLink.ts`: `inviteRequestFrame()` → exactly `{"t":"invite-request"}`; `Inbound` gains `{ t: 'invite'; url: string; expiresAt: number }` and `{ t: 'invite-error' }`; `welcome` gains `paired: boolean | null` (`null` when the field is missing).
- **Don't:** log the invite address; write the invite to disk; draw the QR (1.7c).
- **Acceptance:** `invite_test.go` `TestInvite` (table: valid signed → URL; unsigned → `ErrServerSignature`; `url` `http://` → `ErrPollStatus`; `url` with another token → `ErrPollStatus`; 401 → `ErrPollStatus`); `TestMarkPairedWelcome` (file content, mode 0600 on Linux, the following `welcome.paired == true`, also `true` on a new connection); `link_test.go` `TestLinkInviteFrames` (success → `invite`, error → `invite-error`, approved decision → `MarkPaired` once); `ipcLink.test.ts` for the new frames.
- **Kanıt:** 2026-10-30: red/green tests for signed invite, persistent owner, link delivery and stage frames passed. Go race test, Linux vet, stage TypeScript/Vitest, fast and full quality gates passed (`Hepsi geçti.`). StageWindow received one required type-only guard after `Inbound` expansion. Real ETAP field validation remains [~] after 1.7c and 1.8e.

### Step 1.21 — Design system: "Sınıf Defteri" tokens, fonts, motion and primitives [x]
- **Why:** The user chose the "Sınıf Defteri" design on 2026-10-30 (primary school, white boards): the phone is the teacher's squared notebook, the board is the class white board. Every visual card after this one builds on these shared pieces, so they must exist first and exactly once.
- **Read:** `docs/DESIGN.md` §2–§6 and §8, `packages/theme/src/tokens.css`, `packages/theme/src/theme.ts`, `packages/assets/animations/index.css`, `packages/assets/src/assets.test.ts`, `packages/scenes/src/index.ts`, `packages/scenes/src/scenes.css` (`tp-school-mark`), `apps/kumanda/src/main.tsx`, `apps/sahne/src/main.tsx`.
- **Files (only these):** `packages/theme/src/tokens.css`, `packages/theme/src/theme.ts`, `packages/theme/src/theme.test.ts`, `packages/theme/src/contrast.test.ts` (new), `packages/assets/animations/index.css`, `packages/assets/ASSETS.md` (motion table), `packages/assets/src/assets.test.ts`, `packages/scenes/src/school/school.css` (new), `packages/scenes/src/school/Paper.tsx`, `NameLabel.tsx`, `MarkerLine.tsx`, `Highlight.tsx`, `Stamp.tsx`, `StarSticker.tsx`, `Doodle.tsx`, `Bell.tsx`, `Magnet.tsx`, `Ruler.tsx`, `Whiteboard.tsx`, `index.ts` (all new, in `packages/scenes/src/school/`), `packages/scenes/src/school/school.test.tsx` (new), `packages/scenes/src/index.ts`, `packages/scenes/src/scenes.css`, `apps/kumanda/package.json`, `apps/sahne/package.json`, `pnpm-lock.yaml`, `apps/kumanda/src/main.tsx`, `apps/sahne/src/main.tsx`.
- **Decisions (literal):**
  1. **Tokens:** `tokens.css` holds exactly the DESIGN §2 colour tokens, the compatibility aliases, the three font tokens of §3, `--tp-u: calc(100vh / 900)`, `--tp-radius: 10px`, `--tp-radius-label: 16px`, and the unchanged `--tp-touch`, `--tp-touch-phone`, `--tp-motion`. Remove the old dark values.
  2. **Theme colours:** `applyTheme(el, theme)` sets only `--tp-school-accent` to `theme.colors.accent` (nothing else). `parseTheme` and the theme JSON format stay unchanged. In `scenes.css` the text fallback of `tp-school-mark--text` uses `background: var(--tp-school-accent, var(--tp-blue)); color: #FFFFFF`.
  3. **Fonts:** remove `@fontsource-variable/inter` from both apps; add `@fontsource-variable/atkinson-hyperlegible-next`, `@fontsource-variable/atkinson-hyperlegible-mono` and `@fontsource-variable/playpen-sans`, each exactly `5.3.0`, to `apps/kumanda` and `apps/sahne`. Each `main.tsx` starts with these three imports (in this order) instead of the Inter import. Nothing is fetched from a network at run time.
  4. **Motion:** append the DESIGN §6 CSS block to `animations/index.css` verbatim. In its existing `prefers-reduced-motion` block add: `.tp-marker-draw, .tp-circle-wait { animation: none !important; stroke-dashoffset: 0 !important; opacity: 1 !important; }`, `.tp-highlight-in, .tp-tear-off, .tp-magnet-in, .tp-magnet-snap, .tp-stamp-in, .tp-sticker, .tp-rewrite, .tp-bell { animation: none !important; }`, `.tp-ruler-scan { animation: none !important; top: 50% !important; }`. Change the header comment's loop rule to "No infinite loops except .tp-spin, .tp-laser, .tp-ruler-scan and .tp-circle-wait (waiting screens only)." Add one row per new class to the motion table in ASSETS.md (class, duration, meaning from DESIGN §6).
  5. **`school.css`:** the DESIGN §5 CSS block verbatim, plus `.tp-name-label__value:empty::before { content: none; }` is **not** added (empty values are handled by the caller). Imported once by `packages/scenes/src/school/index.ts`.
  6. **Components** (no state, no effects; decorative SVG and spans `aria-hidden="true"`; exported from `packages/scenes/src/index.ts`):
     - `Paper({ children })` → `<div className="tp-paper" style={{ position: 'relative', minHeight: '100%' }}>` + margin span + spiral with 14 `<span>`s + children.
     - `NameLabel({ rows }: { rows: { key: string; value: string }[] })` → `tp-name-label` with one `tp-name-label__row` per row (`__key`, `__value`), in order; text as React text (never HTML).
     - `MarkerLine({ d, color, width, viewBox, w, h, delayMs = 0, loop = false })` → `<svg width={w} height={h} viewBox={viewBox}>` with one `<path pathLength="1" d={d} fill="none" stroke={color} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round">`; class `tp-marker-draw` (or `tp-circle-wait` when `loop`), style `--tp-delay: ${delayMs}ms`.
     - `Highlight({ children, animate = true })` → `<span className={animate ? 'tp-highlight tp-highlight-in' : 'tp-highlight'}>`.
     - `Stamp({ text, date })` → `tp-stamp tp-stamp-in` with three lines (`★ ★ ★`, `text`, `date` in `--tp-font-mono`).
     - `StarSticker({ size = 76 })` → the DESIGN §5 star, class `tp-sticker`, inline `transform: rotate(12deg)` (end state).
     - `Doodle({ kind, color, size = 60 })` → `kind` `'star' | 'sun' | 'wave'` with these paths: star `M30 4 L37 22 L56 23 L41 35 L46 54 L30 43 L14 54 L19 35 L4 23 L23 22 Z`; sun `M30 18 a12 12 0 1 0 0.1 0 M30 2 V10 M30 50 V58 M2 30 H10 M50 30 H58 M10 10 L16 16 M44 44 L50 50 M50 10 L44 16 M16 44 L10 50`; wave `M6 40 C 16 20, 26 20, 30 34 C 34 48, 46 48, 54 26`; stroke 4, opacity .75, `tp-marker-draw`.
     - `Bell({ ringing })` → the DESIGN §5 bell; `ringing` adds `tp-bell`.
     - `Magnet({ color, delayMs = 0, style })` → `<span className="tp-magnet tp-magnet-snap">` with `background: color` and `animationDelay: ${500 + delayMs}ms`.
     - `Ruler({ fraction, marks })` → `tp-ruler` (`role="img"`, `aria-label` given by the caller) with, for `k` in `1..marks` a `<span>` at `left: ${k * 100 / (marks + 1)}%` (mono 800 26u, `#5A4210`, `translateX(-50%)`, `top: 34u`), and the marker (26u × 84u, `background: #F2F3F4`, `box-shadow: inset 0 -26u 0 #1D3F9E, 0 3px 0 rgba(0,0,0,.2)`, radius 6px, `top: -44u`, `transform: translateX(-50%) rotate(14deg)`, `transition: left 1s linear`) at `left: ${clamp(fraction, 0, 1) * 100}%`.
     - `Whiteboard({ children })` → `<div className="tp-board" style={{ position: 'relative', width: '100%', height: '100%', overflow: 'hidden', '--tp-u': 'calc(100vh / 900)' }}>` + two `tp-board__smudge`s (left 180u top 120u 520u × 120u; left 900u top 600u 460u × 110u) + one scribble (SVG 300u × 80u at left 1200u top 60u, path `M6 50 C 40 10, 70 70, 100 30 S 160 60, 190 24 S 250 66, 294 30`, stroke `#1E2328` 8, opacity .07) + children + `tp-board__tray` with the three markers and the eraser exactly as the DESIGN §5 comment.
- **Don't:** restyle any screen (1.7c, 1.8e, 1.8f, 1.11, 1.12, 2.4, 2.5 do that); add other packages; load a font or image from the network; use the handwriting font outside DESIGN §3; animate layout properties other than the ruler marker's `left` and the scan strip's `top`.
- **Acceptance:** `contrast.test.ts` (pure WCAG 2.1 formula on the token hex values): `--tp-ink` and `--tp-ink-muted` ≥ 7:1 on `--tp-paper`, `--tp-board`, `--tp-sheet`; `--tp-blue`, `--tp-green`, `--tp-red`, `--tp-amber` ≥ 4.5:1 on the same three; `--tp-ink` ≥ 4.5:1 on `--tp-yellow`; white ≥ 4.5:1 on `--tp-red`. `theme.test.ts`: `applyTheme sets only the school accent`. `assets.test.ts`: every DESIGN §6 class exists in `animations/index.css` and each appears inside the reduced-motion block. `school.test.tsx` (`react-dom/server` `renderToStaticMarkup`, node environment): `MarkerLine has pathLength 1 and tp-marker-draw`, `MarkerLine loop uses tp-circle-wait`, `NameLabel renders rows in order as text`, `Ruler clamps fraction`, `Whiteboard sets --tp-u`, `decorative svgs are aria-hidden`. Both production builds (`pnpm --filter @tahtapilot/kumanda build`, `pnpm --filter @tahtapilot/sahne build`) contain the three woff2 families and no `fonts.googleapis.com`; full gate. Visual: nothing to check in this card (no screen changes).
- **Kanıt:** 2026-10-30 (Claude, AGENTS.md point 8): contrast, applyTheme, animation and primitive render tests pass (theme 17, assets 65, scenes 14); both production builds bundle the three font families and no CDN URL; full gate passed.

### Step 1.7c — Stage: QR card [x]
- **Why:** On a board without an owner, or after "Telefonla bağlan", the teacher sees the code to scan (UX §2). A known phone also connects with this code every day (1.8d), so the card carries the school logo and the developer credit.
- **Read:** UX §2, ASSETS.md (icons `qr`, `kapat`; animation `tp-fade-in`), the 1.7b frames.
- **Files:** `apps/sahne/package.json` + `pnpm-lock.yaml` (`uqr` **0.1.2**, allowed by §3, only in `apps/sahne`), `apps/sahne/src/QrCard.tsx` (new), `apps/sahne/src/qrModel.ts` (new), `apps/sahne/src/qrModel.test.ts` (new), `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/bridge.ts`, `apps/sahne/src/app.css`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  - When: (a) the last `welcome.paired === false` **and** the scene is `idle` and no approval card is shown; or (b) the handle menu event `tp://pairing-qr` (1.12 "Telefonla bağlan") — then the card stays 3 min or until its close button. In (a) there is no close button.
  - Request: `inviteRequestFrame()` as soon as the card is visible and every **55 s** while it stays visible; the latest `invite` URL is shown. `invite-error` or no answer within 10 s → inside the card `pairing.qrError` "Kod alınamadı. İnternet bağlantısını kontrol et." (requests continue every 55 s).
  - Drawing: `import { encode } from 'uqr'`; draw the matrix of `encode(url, { ecc: 'M', border: 2 })` as black `<rect>`s in one `<svg viewBox="0 0 size size">` (`shape-rendering="crispEdges"`) on white. No `dangerouslySetInnerHTML`. QR side **min(36vh, 420px)**.
  - Card: centred, background `--tp-surface`, `--tp-radius`, padding 32 px; `SchoolMark` 96 px at the top (1.15); below it the `qr` icon 48 px + title `pairing.qrTitle` "Telefonla bağlan" (≥ 40 px), the QR, then `pairing.qrHint` "Telefon kamerasıyla okut. Kod her dakika yenilenir." (≥ 32 px); at the bottom `Credit width={320}` (1.15) with a 24 px label. In (b) a 64 × 64 close button with the `kapat` icon at the top right.
  - `StageWindow`: while the card is visible the window is visible and takes touch (`isVisible`/`needsInput` accordingly). `qrModel.ts` pure function: `qrVisible({ paired, sceneKind, approval, manualUntil, now })`.
- **Don't:** show the QR in the phone preview; write the invite URL anywhere else; new visuals.
- **Acceptance:** `qrModel.test.ts`: `paired false + idle → visible`, `paired true → hidden unless manual`, `approval shown → hidden`, `manual expires after 3 min`, `attention scene → hidden even if unpaired`; the number of drawn `rect`s equals the number of dark modules in the `uqr` `encode` matrix. Visual → `[~] visual check pending (Claude)`.
- **Design (2026-10-30):** the card's look is replaced by `docs/DESIGN.md` §7.4–§7.5 (needs 1.21): the QR view fills the stage window inside `Whiteboard`; the `qr` icon is not shown; `SchoolMark` 84u bottom left with the school name, `Credit` 220u bottom right; the QR (340u) sits on a white magnet sheet. Strings: new `pairing.qrKicker` "Sınıf tahtası", `pairing.qrNext` "Yeni kod", `pairing.qrCaption` "Telefonla okut"; `pairing.qrHint` becomes "Telefonunun kamerasını bu koda tut."; `pairing.qrTitle` is rendered as "Telefonla " + `Highlight`("bağlan") (split it into `qrTitle: ['Telefonla', 'bağlan']`). `pairing.qrError` replaces the hint line in `--tp-red`. The countdown shows the time to the next 55 s request as `m:ss` from a pure helper `nextRefreshLabel(lastRequestAt, now)` in `qrModel.ts` (55 s → "0:55", never negative). Extra acceptance: `nextRefreshLabel counts down from 0:55 and stops at 0:00`.
- **Kanıt:** 2026-10-30 (Claude): `qrModel.test.ts` 7 tests (visibility, countdown, one rect per dark module), sahne tsc and full gate passed; screenshots at 1920×1080 (manual) and 1600×900 (error) match DESIGN.md §7.5. Real ETAP flow pending with 1.8e.

### Step 1.8e — Stage: approval card [x]
- **Why:** While `BoardState.approval` is set the teacher touches "Onayla" or "Reddet" on the board (1.8a intent, 1.8c delivery).
- **Read:** ASSETS.md (`eslestirme-onay`, `onay`, `kapat`, `tp-check-draw`, `tp-fade-in`), UX §2.
- **Files:** `apps/sahne/src/ApprovalCard.tsx` (new), `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/app.css`, `packages/theme/src/strings.ts`.
- **Decisions (literal):** only on the board (`StageWindow`), **not** in `ScenePresenter` (never in the phone preview). A centred card (`--tp-surface`, `--tp-radius`, padding 32 px), `eslestirme-onay` 220 px, title `approval.title(name)` → `` `“${name}” bağlanmak istiyor` `` (≥ 40 px), text `approval.hint` "Bu telefonu tahtanın sahibi olarak tanımak için “Onayla”ya dokun." (≥ 32 px), two 64 px tall buttons: primary `onay` icon + `approval.accept` "Onayla", secondary `kapat` icon + `approval.reject` "Reddet". A touch → `dispatch('approval.decide', { pairingId, accept })`. On accept `tp-check-draw` plays once on the button. The approval card comes **before** (above) the QR card and every scene.
- **Don't:** show a countdown; change the phone name beyond shortening it (one line in CSS, `text-overflow: ellipsis`); new visuals.
- **Acceptance:** no unit test needed (no pure logic); tsc + full gate; visual → `[~] visual check pending (Claude)`.
- **Design (2026-10-30):** the card's look is replaced by `docs/DESIGN.md` §7.6 "Yoklama" (needs 1.21): the approval view fills the stage window inside `Whiteboard`; the illustration is not shown; the phone name stands alone (80u, one line, ellipsis) and `approval.title(name)` is no longer used on the board. Strings: new `approval.heading` "Yoklama", `approval.kicker` "YENİ TELEFON"; `approval.hint` becomes "Bu telefon tahtayı yönetmek istiyor. Senin telefonunsa onayla."; `approval.accept` and `approval.reject` unchanged. Button sizes 132u high (≥ `--tp-touch`). Still no countdown.
- **Kanıt:** 2026-10-30 (Claude): sahne tsc and full gate passed; screenshots at 1920×1080 and 1600×900 (long name) match DESIGN.md §7.6. Real ETAP approval pending (User queue 1.7b).

### Step 1.8f — Phone: pairing screens in the "Sınıf Defteri" design [x]
- **Why:** 1.8d works, but its screens use the old look. The user chose the classroom-notebook design (DESIGN.md); pairing is the first thing every teacher sees.
- **Read:** `docs/DESIGN.md` §7.1, §7.2, §8; 1.8d; 1.21 components; `apps/kumanda/src/pairing/Pairing.tsx`.
- **Files (only these):** `apps/kumanda/src/pairing/Pairing.tsx`, `apps/kumanda/src/pairing/pairingView.ts` (new), `apps/kumanda/src/pairing/pairingView.test.ts` (new), `apps/kumanda/src/app.css`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. Layout, sizes and motion of screens A–E exactly as DESIGN §7.1–§7.2, built with `Paper`, `NameLabel`, `MarkerLine`, `Highlight`, `Stamp`, `StarSticker`, `Ruler` (1.21). Logic, routing, API calls, polling and storage of 1.8d stay unchanged. The illustrations `eslestirme-qr`, `eslestirme-onay`, `hosgeldin` and the `tp-spin` spinner are no longer used here (the assets stay). `SchoolMark` 42 px top right, `Credit width={140}` in the bottom row of A and D.
  2. **Headings with a highlighted part** are `[lead, mark]` tuples rendered as `{lead} <Highlight>{mark}</Highlight>`.
  3. **Strings** (`strings.pairing`, exact; others unchanged): `scanTitle: ['Tahtadaki', 'kodu okut']`; `step1` "Tahtada “Telefonla bağlan”a dokun."; `step2` "Kamerayı tahtadaki koda tut."; `step3` "Açılan sayfada telefonuna ad ver."; `nameTitle: ['Telefonuna', 'ad ver']`; `nameHint` "Tahtada bu etiketle görüneceksin."; `connect` "Tahtaya bağlan"; `labelName` "ADI"; `labelSchool` "OKULU"; `labelEmpty` "…"; `waitHeading: ['Şimdi', 'tahtaya bak']`; `waitBody` "Tahtada yoklama kartın açıldı."; `waitAction` "“Onayla”ya dokun"; `stamp` "ONAYLANDI"; `doneTitle` "Hazırsın"; `start` "Derse başla"; `errorTitle` "Yeni bir kod gerekiyor"; `rateTitle` "Biraz bekle"; `networkTitle` "İnternet yok"; `bannerGone` "Kodun süresi doldu"; `bannerExpired` "Onay süresi doldu"; `bannerRejected` "Tahtada reddedildi"; `bannerRate` "Çok fazla deneme"; `bannerNetwork` "Bağlantı kurulamadı"; `noteExpired` "süresi doldu!"; `noteRejected` "reddedildi"; `retry` "Yeni kodla tekrar dene". Remove `waitTitle`.
  4. **Name label:** rows `[{ key: labelName, value: name.trim() || labelEmpty }, { key: labelSchool, value: theme.schoolName }]`; on B it follows the input live. The input keeps 1.8d's 40-character limit; counter `${name.length}/40`.
  5. **Stamp date:** `dd.MM` of the phone's local date (`30.10`).
  6. **`pairingView.ts` (pure):** `errorView(kind: 'gone' | 'expired' | 'rejected' | 'rate' | 'network')` → `{ banner, heading, body, note }`: gone → `bannerGone`, `errorTitle`, `inviteGone`, `noteExpired`; expired → `bannerExpired`, `errorTitle`, `expired`, `noteExpired`; rejected → `bannerRejected`, `errorTitle`, `rejected`, `noteRejected`; rate → `bannerRate`, `rateTitle`, `rateLimited`, `null`; network → `bannerNetwork`, `networkTitle`, `connection.offline`, `null`. Screen E renders exactly these; "Yeni kodla tekrar dene" returns to A.
  7. **Forgotten phone (1.8d):** `pairing.forgotten` appears in the red banner style at the top of screen A.
- **Don't:** change pairing logic or the API; show a countdown or a cancel link; use the handwriting font on buttons or headings; new visuals beyond DESIGN.
- **Acceptance:** `pairingView.test.ts`: `maps every error kind` (all five, exact strings), `note only for gone, expired, rejected`; existing `pairingApi.test.ts` and `entry.test.ts` unchanged and green; TypeScript, phone build, full gate. Visual: A, B (empty and long name), C, D, E (gone and network) at 320 and 390 px, reduced motion on and off → `[~] visual check pending (Claude)`.
- **Kanıt:** 2026-10-30 (Claude): `pairingView.test.ts` 4 tests, existing pairing tests green, kumanda tsc and full gate passed; screenshots of A–E at 390 and 320 px with reduced motion on and off match DESIGN.md §7.2. Real phone pending.

### Step 1.11 — Phone interface (Faz 1 scope)
- **Why:** In daily use the phone opens straight on the Live tab; state, errors and connection are always clear (UX §3). Today's `App.tsx` skeleton has no assets and no feedback, and at 390 px the header badge and the third tab overflow the screen (audit 2026-10-29-12).
- **Read:** UX §3, `docs/VISUAL.md`, ASSETS.md, `apps/kumanda/src/App.tsx`, `app.css`, 1.10b `CloudLink`.
- **Files:** `apps/kumanda/src/App.tsx`, `apps/kumanda/src/app.css`, `apps/kumanda/src/main.tsx`, `apps/kumanda/src/feedback.ts` (new), `apps/kumanda/src/feedback.test.ts` (new), `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **Header:** left `SchoolMark` 28 px (1.15) + `boardName` (from CloudLink `ready`; otherwise `strings.app.name`); right the connection indicator: `board-online` → `bulut` icon + `connection.boardOnline`, `--tp-good`; `board-waiting` → `bulut` + `connection.boardWaiting`, `--tp-warn`; `offline` → `cevrimdisi` + `connection.offline`, `--tp-ink-muted`; `connecting` → `yukleniyor` (`tp-spin`) + `connection.connecting` "Bağlanıyor…". `standby` → `telefon` + `connection.standby` "Beklemede", `--tp-ink-muted`. The board name is cut with an ellipsis; the indicator never wraps.
  2. **No horizontal overflow:** at 320 and 390 px no element is wider than the viewport (`document.documentElement.scrollWidth === innerWidth`); the tab bar shares the width equally between its tabs.
  3. **Live tab:** preview on top; controls in the **bottom 40%**, every button `var(--tp-touch-phone)` tall with `tp-press`. With a timer running, a `tp-ring` (`--progress` = remaining/total) under the preview with the remaining time `mm:ss` inside. Buttons with icons: pause `duraklat`, resume `devam`, +1 min `arti-dakika`, close `kapat`, back to lesson `dikkat`.
  4. **State screens (Live):** a disconnection shorter than **5 s** shows nothing new (the last known state stays, only the header indicator changes) — resuming from sleep never flashes a full-screen error. `standby` after `onEnded` → one line under the preview: `connection.endedByBoard` "Bağlantı tahtadan kesildi. Bir düğmeye dokunduğunda yeniden bağlanır." (no extra button); `standby` after `onReplaced` → `connection.replaced`; `offline` for more than 5 s → illustration `internet-yok` 160 px + `connection.offline` + `connection.offlineHint` "Telefonun internetini kontrol et; bağlanınca kendiliğinden devam eder."; `board-waiting` → `tahta-kapali` + `connection.shellOffline`; timer `done` → `sure-doldu` 96 px next to the preview + `timer.done`.
  5. **Feedback (`feedback.ts`, pure):** `ack.ok` → the `onay` icon with `tp-check-draw` on that button for 900 ms; error → `uyari` icon + one text line at the bottom for 4 s. Error text mapping `ackMessage(code)`: `shell_offline` → `connection.shellOffline`, `lease_invalid` → `connection.replaced`, `forbidden` → `errors.forbidden` "Bu işlem buradan yapılamaz.", `rate_limited` → `errors.rateLimited` "Biraz yavaşla, bir saniye sonra tekrar dene.", anything else → `errors.generic` "İşlem tamamlanamadı. Tekrar dene."; the `noAck` error → `connection.noAck`. Server or code text is **never** shown to the user (remove the current `ack.message ?? ack.code`).
  6. **Tools tab:** keep the current grid; icons `dikkat`, `sayac`; timer options 1, 3, 5, 10 min (`tools.timerQuick(m)`). `Credit width={200}` at the bottom of the tab (1.15).
  7. **Bag tab:** stays disabled (2.5 enables it).
  8. **main.tsx:** when paired `new CloudLink(<1.10b url>)`; `DemoLink` only with `import.meta.env.DEV && ?demo`.
- **Don't:** new icons/illustrations/animations; a UI library; a reducer on the phone; optimistic state changes.
- **Acceptance:** `feedback.test.ts`: `ackMessage maps every code`, `offline screen only after 5 s` (pure helper `showOfflineScreen(since, now)`), `noAck maps to connection.noAck`, `never returns server text`. Visual: Live (idle, attention, timer running/paused/done), Tools, offline, board-waiting — at 320 and 390 px, with no horizontal overflow → `[~] visual check pending (Claude)`.
- **Design (2026-10-30):** visuals follow `docs/DESIGN.md` §7.1 and §7.3 (needs 1.21): `Paper` background; the header is the phone frame's top row — the board name in a `tp-chip` with the connection dot and text inside the chip, `SchoolMark` 42 px on the right (instead of 28 px on the left); tab bar and buttons as §7.3; `ack.ok` feedback is a red `MarkerLine` tick on the button for 900 ms (instead of `tp-check-draw`); `Credit width={140}` in the Tools tab's bottom row. Colours come only from the new tokens; the state illustrations stay.
- **Split (2026-10-30, AGENTS.md point 8):** the agent implements this card without its `Design (2026-10-30)` line — behaviour, strings, structure and tests, with plain markup and existing styles; no new colours, fonts, shadows or motion. Claude adds the look afterwards in `[C] 1.11v`.
- **Kanıt:** 2026-10-30: four red/green feedback acceptance tests and CloudLink board-name assertion; 34 phone tests, production phone build and full gate (`Hepsi geçti.`) passed. 320/390 px visual and overflow checks [~] pending Claude; 1.11v design remains Claude-owned.
- **Kanıt (1.11v, Claude, 2026-10-31):** look per the Design line built on top of the agent's logic; phone tsc/tests and full gate passed; screenshots at 390 and 320 px checked.

### Step 1.12 — Stage interface (Faz 1 scope)
- **Why:** On the board the teacher's tool is only the edge handle and its arc menu; scenes are read from 4 m (UX §1–2).
- **Read:** UX §2, `docs/VISUAL.md`, ASSETS.md, `apps/sahne/src/HandleWindow.tsx`, `StageWindow.tsx`, `packages/scenes/src/ScenePresenter.tsx`, `scenes.css`.
- **Files:** `apps/sahne/src/HandleWindow.tsx`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/bridge.ts`, `apps/sahne/src/app.css`, `packages/scenes/src/ScenePresenter.tsx`, `packages/scenes/src/scenes.css`, `packages/theme/src/strings.ts`, `docs/UX.md` (§2 badge row).
- **Decisions (literal):**
  1. **Handle (closed, 48 × 160):** `tutamac` icon 32 px centred; `tp-handle-hint` once when the shell starts. While a lease is open, a dot with `tp-badge-connect` at the lower end (existing `h-handle__dot`).
  2. **Arc menu (open, 320 × 420):** at most 6 items, each `tp-arc-item` with its `--i` order, height `var(--tp-touch)`, icon 32 px + text ≥ 24 px, in this order: `dikkat` + `tools.attention`; `sayac` + `tools.timerQuick(5)`; (when attention is shown) `dikkat` + `tools.backToLesson`; (when a timer exists) `kapat` + `tools.timerClear`; `qr` + `edge.connectPhone` "Telefonla bağlan" → `emitTo('stage', 'tp://pairing-qr')` (new constant `EVT_PAIRING_QR` in `bridge.ts`); last `kapat` + `edge.close` "Kapat". Closes after 5 s without touch (existing).
  3. **Badge:** the UX decision "lower left corner" changes: the badge sits **at the top of the handle menu** (the idle stage window is click-through, so a corner badge could not receive touch). `telefon` icon + `badge.connected(name)`; touching it shows a confirmation row inside the menu, `badge.disconnectConfirm`, with two buttons `badge.disconnect` "Bağlantıyı kes" / `badge.keep` "Vazgeç"; confirming dispatches `lease.end`. Update the UX.md §2 "Kontrol rozeti" row with this text (in Turkish).
  4. **Scenes (`ScenePresenter`, board + preview):** Attention → root `tp-scene-enter`, mark `tp-attention-mark`, message `tp-attention-message`, message ≥ 8% of the screen height (with `cqmin`). Timer → `tp-ring`, digits ≥ 25% of the height (UX §2), `tp-timer-done` once on the digits when it reaches zero. Transitions ≤ 200 ms (`--tp-motion`).
  5. School name/logo only from the theme pack (`SchoolMark`, 1.15); no hard-coded text. Logo and credit are **not** on the handle or in scenes (the class does not see the tool); only on the QR card (1.7c).
- **Don't:** a full-screen admin window; blinking elements; new visuals; keeping scene state outside `StageWindow`.
- **Acceptance:** existing tests + full gate; visual → `[~] visual check pending (Claude)`; field: readability from 4 m → `[~]` + User queue line (with the 1.13 package).
- **Design (2026-10-30):** visuals follow `docs/DESIGN.md` §7.4, §7.7 and §7.9 (needs 1.21): aluminium handle; arc menu items are white rows with a 2 px `--tp-ink` border, radius 12 px and a `3px 3px 0` ink shadow, icon 32 px in `--tp-ink`; the timer scene uses the marker digits, `Ruler` and `Bell` instead of `tp-ring` and `tp-timer-done` (board and phone preview); the attention message is highlighted with `Highlight` and underlined with a red `MarkerLine`. The timer digits switch to `--tp-red` for the last 10 s.
- **D35 entry (2026-10-30):** add the arc menu item `telefon` + `edge.forgetPhones` "Telefonları unut" directly before "Kapat" (the menu may hold 7 items; its height becomes 500 px). Touching it shows a confirmation row inside the menu: `edge.forgetConfirm` "Bu tahtaya bağlı bütün telefonlar unutulsun mu? Telefonları yeniden eşleştirmen gerekir." with `edge.forgetYes` "Unut" (`tp-btn--danger` look, red text) and `badge.keep` "Vazgeç". "Unut" sends `forgetDevicesFrame()` (D35); `forget-error` shows `edge.forgetError` "Telefonlar unutulamadı. İnternet bağlantısını kontrol et." for 5 s in the menu; success needs no text (the next `welcome` has `paired:false`, so the QR view of 1.7c appears). Add `apps/sahne/src/ipcLink.ts` to the files only for the import.
- **Split (2026-10-30, AGENTS.md point 8):** the agent implements this card without its `Design (2026-10-30)` line — behaviour, strings, structure and tests, with plain markup and existing styles; no new colours, fonts, shadows or motion. Claude adds the look afterwards in `[C] 1.12v`.

- **Evidence:** 2026-10-30: Four red/green scene/handle acceptance tests, Stage production build and full gate (`Hepsi geçti.`) passed. Visual review [~] Claude, physical 4 m readability [~] real ETAP 23; 1.12v design remains Claude-owned.
- **Kanıt (1.12v, Claude, 2026-10-31):** look per the Design line on top of the agent's logic; scenes/sahne tests updated, tsc and full gate passed; screenshots of timer, attention, menu and preview checked. Readability from 4 m pending on a real board.

### Step 1.14 — End-to-end and load test
- **Why:** Kapı 1 item 3: the chain phone → server → board → shell → server → phone must neither lose nor duplicate intents, and the ack latency must be measured.
- **Read:** `internal/e2e/longpoll_test.go`, `internal/e2e/daemon_link_test.go` (1.9b), the 1.10a contract.
- **Files:** `internal/e2e/load_test.go` (new), `internal/e2e/phone_test.go` (new; test helpers: a fake phone WebSocket client with `coder/websocket`, a P-256 key, `auth`).
- **Decisions (literal):** real `server.New` (temporary DB, `PollHold` 200 ms) + real `board.Daemon` (`Dev: true`) + a fake shell on the socket (answers every `intent` at once with an `out` `ack` `ok:true` and an increasing `rev`) + a fake phone paired through the 1.8b endpoints. The phone sends **1000** `scene.idle` intents in order; ~10% connection cuts between board and server with the 1.4 proxy pattern and a fixed seed. Send → ack time is measured per intent; the phone side reconnects and resends with the same id following the 1.10b rules (the fake client applies the same rule).
- **Acceptance:** `TestEndToEndThousandIntents`: **exactly one** ack for each of the 1000 intents (the shell sees every `id` once; if 1.4 resends deliver a duplicate, the shell counter still counts one — keep an `id` set like the shell's 256 ledger), < 90 s; p50 and p95 written with `t.Logf` and to `var/e2e/latency.json` (`{"p50Ms":…,"p95Ms":…,"count":1000}`); locally **p95 < 1000 ms**. `go test -race -count=1 ./internal/e2e/` clean.
- **Amendment (Claude, 2026-11-01, P-25):** runs after D76. The phone keeps **at most 8 intents outstanding** (sends the next only when one is acked; a teacher never has more in flight). Two runs in `TestEndToEndThousandIntents`, each 1000 intents with fresh ids, written as `{"healthy":{"p50Ms":…,"p95Ms":…,"count":1000},"faulty":{…}}` to `var/e2e/latency.json`: **healthy** (no cuts): exactly-once, locally **p95 < 300 ms**; **faulty** (the ~10% cut pattern, fixed seed 14): exactly-once, < 90 s, locally **p95 < 2000 ms** and no single ack slower than 10 s (one board poll retry ≈ 0.8–1.2 s plus the round trip). The old single "p95 < 1000 ms" line is replaced by these two targets. If the healthy target still fails after D76, stop with a proposal that names the measured split (poll wait, events batch, shell), not a new limit.

- **Evidence (2026-11-03, 1.14):** Red-first missing runner, then green end-to-end test with real server and board daemon, fake phone/shell, authenticated pairing and deterministic board poll cuts. The full gate race run measured healthy p50 76.28 ms / p95 112.52 ms and faulty p50 67.73 ms / p95 1188.40 ms (1000 unique acks in each run, maximum under 10 s). All e2e race tests and the full gate passed (Hepsi geçti.; EXIT:0). The startup replay barrier was respected by waiting for the first accepted signed poll. No real ETAP 23 or physical phone was used.

### Adım 1.15 — Okul logosu ve geliştirici imzası (tema derleme anında)
- **Neden:** Kullanıcı isteği (2026-10-29): programda okulun logosu ve projeyi kullanıcının geliştirdiği görünür (Ürün hedefi madde 4). Ürün yalnız bu okulda kullanılır; tema derleme anında seçilir ve çalışma anında tema aktarımı gerekmez (1.13 sadeleşir).
- **Oku:** ASSETS.md "Marka", UX §1 ve §5, `packages/theme/src/theme.ts`, `packages/theme/src/index.ts`, `apps/sahne/src/main.tsx`, `apps/kumanda/src/main.tsx`, `packages/scenes/src/index.ts`.
- **Hazır bağlantı (D10, Claude):** `packages/scenes/package.json` zaten `@tahtapilot/assets`'e bağlı ve kilit dosyası güncel; bu iki dosyaya dokunma.
- **Hazır varlıklar (Claude yerleştirdi, değiştirme):** `packages/theme/themes/sahin-sevin-logo.png` (okul logosu, saydam dış zemin) ve `packages/assets/brand/developer-mark.gif` (kullanıcının hareketli imza GIF'i, 640 × 360; **kırpılmaz, yeniden kodlanmaz, olduğu gibi** kullanılır).
- **Dosyalar:** `packages/theme/src/theme.ts`, `packages/theme/src/index.ts`, `packages/theme/src/theme.test.ts`, `packages/theme/src/env.d.ts` (yeni), `packages/theme/themes/sahin-sevin.json`, `packages/theme/src/strings.ts`, `packages/scenes/src/SchoolMark.tsx` (yeni), `packages/scenes/src/Credit.tsx` (yeni), `packages/scenes/src/env.d.ts` (yeni), `packages/scenes/src/index.ts`, `packages/scenes/src/scenes.css`, `apps/sahne/src/main.tsx`, `apps/kumanda/src/main.tsx`, `apps/sahne/.env.production` (yeni), `apps/kumanda/.env.production` (yeni).
- **Kararlar (birebir):**
  1. **Tema tipi:** `ThemePack`'e `logo?: string` (tema JSON'unda; `packages/theme/themes/` içindeki dosya adı) ve `logoUrl?: string` (yalnız çalışma anında `themeById` doldurur) eklenir. `parseTheme`: `logo` varsa `^[a-z0-9-]+\.png$` olmalı, yoksa `{ ok:false, error:'logo invalid' }`. `parseTheme` artık `raw`'ı değil, **yalnız bilinen alanlardan yeni bir nesne** döndürür (`id`, `schoolName`, `shortMark`, `attentionMessage`, `colors`, `logo`); JSON'daki `logoUrl` ve bilinmeyen alanlar düşer.
  2. **Seçim (`index.ts`):**
     ```ts
     const packs = import.meta.glob('../themes/*.json', { eager: true, import: 'default' }) as Record<string, unknown>
     const logos = import.meta.glob('../themes/*.png', { eager: true, query: '?url', import: 'default' }) as Record<string, string>
     export function themeById(id: string | undefined): ThemePack
     ```
     `id` boş/bilinmiyor ya da `parseTheme` başarısız → `defaultTheme`. Geçerliyse `logo` varsa `logoUrl = logos['../themes/' + logo]` (dosya yoksa `logoUrl` yok, `shortMark` kalır). `env.d.ts` içeriği tam: `/// <reference types="vite/client" />`. `defaultTheme` değişmez.
  3. **Okul teması:** `sahin-sevin.json`'a `"logo": "sahin-sevin-logo.png"`. `apps/sahne/.env.production` ve `apps/kumanda/.env.production` içeriği tam `VITE_TP_THEME=sahin-sevin` + satır sonu. İki `main.tsx`: `const theme = themeById(import.meta.env.VITE_TP_THEME)`; `defaultTheme` yerine bu kullanılır (`applyTheme` dahil). Sahne'deki `TODO(faz-1): theme comes from the daemon's IPC "welcome" frame.` satırı silinir. Geliştirmede (`.env.production` okunmaz) varsayılan tema görünür.
  4. **`SchoolMark` (`packages/scenes`):** `export function SchoolMark({ theme, size }: { theme: ThemePack; size: number })`. `theme.logoUrl` varsa `<img className="tp-school-mark" src={theme.logoUrl} alt={theme.schoolName} style={{ height: size, width: 'auto' }} />`. Yoksa `<span className="tp-school-mark tp-school-mark--text" aria-label={theme.schoolName} style={{ width: size, height: size, fontSize: size * 0.4 }}>{theme.shortMark}</span>`. CSS: `--text` daire (`border-radius: 50%`), zemin `var(--tp-accent)`, yazı `var(--tp-accent-ink)`, `display: inline-grid; place-items: center; font-weight: 700`. `img`'de `object-fit: contain`.
  5. **`Credit` (`packages/scenes`):** `import developerGifUrl from '@tahtapilot/assets/brand/developer-mark.gif'`; `export function Credit({ width }: { width: number })` → `<figure className="tp-credit"><figcaption className="tp-credit__label">{strings.credit.label}</figcaption><img className="tp-credit__gif" src={developerGifUrl} alt={strings.credit.developer} width={width} height={Math.round(width * 9 / 16)} loading="lazy" decoding="async" /></figure>`. GIF kendi döngüsüyle oynar (kullanıcı kararı; UX §2 "yanıp sönen öğe yok" kuralının **tek istisnası**, yalnız QR kartı ve telefon). CSS: `.tp-credit { margin: 0; display: inline-flex; flex-direction: column; align-items: center; gap: 8px; }`, `.tp-credit__label { color: var(--tp-ink-muted); font-size: 0.8em; }`, `.tp-credit__gif { border-radius: var(--tp-radius); display: block; }`. `scenes/src/env.d.ts` tema ile aynı.
  6. **Metin:** `strings.credit = { label: 'Geliştiren', developer: 'Geliştiren: Taylan Soylu' }` (`developer` GIF'in `alt` metnidir).
  7. **Boyutlar:** tahta QR kartında `Credit width={320}`; telefonda `Credit width={200}`.
  8. **Nerede görünür:** bu kart yalnız bileşenleri ve temayı kurar. Yerleşim 1.7c (QR kartı), 1.8d (eşleştirme ekranları) ve 1.11 (başlık, Araçlar) kartlarında yazılıdır. Tutamaçta ve ders sahnelerinde **yoktur** (UX §1.1).
- **Yapma:** logoyu koda veya CSS'e gömmek (yalnız tema paketi, §6.4); logoyu uygulama ikonuna koymak (VISUAL.md); görsel dosyalarını kırpmak, yeniden kodlamak, küçültmek ya da GIF'i durağan resme çevirmek; imzayı ders içeriğinin üstünde göstermek; çalışma anında tema dosyası okumak.
- **Kabul:** `theme.test.ts`: `parseTheme accepts optional png logo`, `parseTheme rejects logo with a path or another extension`, `parseTheme drops unknown fields and logoUrl`, `themeById returns sahin-sevin with a logo url`, `themeById falls back to default for unknown id`. Tam kapı. Görsel → `[~] görsel kontrol bekliyor (Claude)` (bileşenler 1.7c/1.8d/1.11 ekranlarında birlikte bakılır).
- **Kanıt:** 2026-10-29: önce 4 başarısız/4 başarılı; ardından tema 8/8 ve Sahne paketleme 1/1 başarılı; tam kapı `Hepsi geçti.`. Görsel kontrol `[~]` Claude denetimini bekliyor.

### Adım 1.16 — Saha ölçümü: içerik iniyor mu, tahta açabiliyor mu? (içerik gönderimi ön ölçümü)
- **Neden:** Ana hedef içerik göndermek. Saha raporu, MEB ara katmanının bazı yollara cf-ray'siz `503 "MEB Erişim Engeli"` döndüğünü ve yeni bağlantının ≈ 4 sn sürdüğünü gösterdi. Dosya indirmesi ise hiç ölçülmedi; tahtanın Office dosyalarını PDF'e çevirip çeviremediği ve video/ses çözüp çözemediği de gerçek tahtada bilinmiyor. Bu kart **erken ve ayrı küçük bir saha paketidir**: mevcut saha uygulaması (`tools/etap-spike/build-sahne.sh`) bu kontrollerle yeniden üretilir, kullanıcı okulda tek düğmeyle çalıştırır (§6.19). Sonuç, içerik kartlarının (2.x) indirme ve açma yolunu belirler. Bu bir ölçümdür, özellik değildir.
- **Oku:** `internal/server/probe.go`, `internal/server/server.go` (probe rotaları), `internal/server/enrollment.go` (IP hız sınırlayıcı deseni), `cmd/tp-netprobe/main.go` (`probeEndpoint`, kontrol JSON'u, ara katman yanıt tespiti), saha raporu (`network.endpoints[].checks`).
- **Dosyalar:** `internal/server/probe.go`, `internal/server/probe_blob_test.go` (yeni), `internal/server/server.go`, `cmd/tp-netprobe/main.go`, `cmd/tp-netprobe/content.go` (yeni), `cmd/tp-netprobe/content_test.go` (yeni), `cmd/tp-netprobe/office.go` (yeni), `cmd/tp-netprobe/office_test.go` (yeni), `apps/sahne/src-tauri/src/field_tests.rs` (yalnız `system` görevine bir argüman), `tools/etap-spike/build-sahne.sh` (örnek dosyaları kopyalama ve sürüm 0.0.3), `tools/etap-spike/saha/prepare.mjs` ve `package.test.ts` (sürüm 0.0.3), `tools/etap-spike/README.md`, `apps/sahne/src/dev/FieldCenter.tsx` + `fieldModel.ts` + test (WebKit `canPlayType`), `docs/PROTOCOL.md` (probe bölümü).
- **Kararlar (birebir):**
  1. **Sunucu:** `GET /v1/probe/blob/{name}`; `name` ∈ `1m.pdf` (1 MiB), `10m.pdf` (10 MiB), `50m.pdf` (50 MiB), `3m.jpg` (3 MiB); diğerleri 404 `{"error":"not_found"}`. İçerik belirlenimlidir: 32 baytlık blok `i` = `sha256(name + "\n" + uint64be(i))`, toplam boyuta kesilir; ilk baytlar gerçek imzadır (`.pdf` → `%PDF-1.7\n`, `.jpg` → `FF D8 FF E0`), üzerine yazılır. `io.ReadSeeker` uygulayan bir okuyucu ile `http.ServeContent` (Range, `Content-Length`, `Accept-Ranges` ondan gelir). Başlıklar: `Content-Type` `application/pdf` ya da `image/jpeg` (gerçek tür), `Cache-Control: no-store`, `X-TP-SHA256` (tam gövdenin hex SHA-256'sı, ad başına `sync.Once` ile bir kez hesaplanır). Hız sınırı: enrollment'taki IP sınırlayıcının **ayrı bir örneği**, `CF-Connecting-IP` başına dakikada 12 istek (D12 ile **30**), aşımda 429 `{"error":"rate_limited"}` + `Retry-After: 60`.
  2. **tp-netprobe (`content.go`):** her uç için mevcut kontrollerden sonra sırayla `blob1m`, `jpg3m`, `blob10m`, `blob50m`, `range` kontrolleri. Uç başına **tek** `http.Client` (keep-alive; yeni bağlantı ≈ 4 sn). Her indirme: tüm gövde okunur, SHA-256 `X-TP-SHA256` ile karşılaştırılır; kontrol alanları mevcut biçimdedir (`name`, `state`, `code`, `elapsedMs`, `httpStatus`) ve `detail` `"<MB/s, iki ondalık> MB/s"`. 503'te 2 sn arayla en çok 3 deneme (`attempt` alanı); ara katman sayfası mevcut tespitle `response` alanına yazılır. Kodlar: başarı `ok`; SHA uyuşmazlığı `sha_mismatch`; diğer HTTP `http_failed`; zaman aşımı (indirme başına 180 sn) `timeout`. `range`: `10m.pdf` için `Range: bytes=5242880-` → yalnız 206 ve tam 5 MiB gövde (`Content-Range` doğru) `ok`.
  3. Yeni kontroller `diagnosis`'i **değiştirmez** (Kapı 0 ölçütleri aynı kalır); sonuçlar rapor JSON'unda uç kontrollerinin arasında görünür. Saha merkezinde yeni düğme ya da metin yoktur (§6.19: aynı tek düğme, aynı tek rapor).
  4. **Tahtada açılabilirlik (ağsız):** örnek dosyalar hazırdır: `tools/etap-spike/fixtures/content/` (`ornek.docx`, `ornek.pptx`, `ornek-h264.mp4`, `ornek-vp9.webm`, `ornek.mp3`; Claude üretti, değiştirme). `build-sahne.sh` bunları `field-resources/content/`'e kopyalar ve saha paketine kaynak olarak ekler. `run_field_probe` `system` görevinde `-content <resources>/content` argümanını da verir. `tp-netprobe -system -content <dir>` (`office.go`), `system` çıktısına `content` nesnesi ekler:
     - `libreoffice` — `soffice --version` ilk satırı ya da `null`;
     - her Office dosyası için `{file, state, ms, pages}`: geçici profil ve dizinle `soffice -env:UserInstallation=file://<geçici>/lo --headless --norestore --nolockcheck --convert-to pdf --outdir <geçici> <dosya>`, 120 sn sınır; çıktı `%PDF-` ile başlarsa `ok`, `pages` = `/Type /Page` sayısı;
     - her medya dosyası için `{file, state}`: `gst-launch-1.0 -q filesrc location=<dosya> ! decodebin ! fakesink sync=false`, 60 sn sınır.
     Aynı ölçüm `tools/etap-docker/check.sh` ile Docker ETAP 23'te yapılır ve beklenen sonuçlar `tools/etap-docker/RESULTS.md`'dedir; testler bu sonuçlarla karşılaştırılmaz (tahta farklı olabilir), yalnız rapora yazılır.
  5. **WebKit medya:** saha merkezi `system` testinde `document.createElement('video').canPlayType` sonuçlarını rapora ekler: `video/mp4; codecs="avc1.42E01E, mp4a.40.2"`, `video/webm; codecs="vp9"`, `audio/mpeg`.
  6. **Dağıtım:** sunucu güncellemesi altyapıdır (§6.18).
  7. **Saha paketi (P-7 kararı):** `tools/etap-spike/saha/targets.json` **değişmez** (yalnız iki uç ve üç karşılaştırma adresi; `ParseTargets` sınırları bilinçli güvenlik kuralıdır, gevşetilmez; `TestShippedTargetsParse` bunu korur). GitHub/Pardus erişimi saha uygulamasıyla ölçülmez (kullanıcı doğruladı; 1.17 sahada kanıtlar). Saha paketi sürümü **0.0.3**: `tools/etap-spike/saha/prepare.mjs` (`version`), `tools/etap-spike/build-sahne.sh` (`tp_bundle_version`), `tools/etap-spike/saha/package.test.ts` (dosya adı), `tools/etap-spike/README.md`. Paketi `tahtapilot-releases`'e Claude yayımlar; ajan yayımlamaz. STATUS "Kullanıcı kuyruğu"na tek satır: `1.16 sunucu dağıtımı` (Claude ya da kullanıcı yapar).
- **Yapma:** içerik türünü gizlemek, yanlış `Content-Type`, şifreleme ya da başka bir yolla filtre atlatmak (yasak; engel varsa yalnız raporlanır, karar kullanıcıyla verilir); sonuca göre otomatik yol seçimi; probe ucunu kimliksiz başka işe açmak.
- **Kabul:** `probe_blob_test.go`: `TestProbeBlobFullBody` (`1m.pdf` tam 1 MiB, `%PDF-` ile başlar, `X-TP-SHA256` gövdeyle eşleşir, `Content-Type` `application/pdf`), `TestProbeBlobRange` (`bytes=100-199` → 206 ve tam gövdenin aynı dilimi), `TestProbeBlobUnknown` (404), `TestProbeBlobRateLimited` (13. istek 429). `content_test.go` (`httptest`): `TestContentChecksPass`, `TestContentChecksRetry503` (iki 503 + 200 → `ok`, `attempt` 3), `TestContentChecksShaMismatch`. `office_test.go`: `TestOfficeChecksWithoutSoffice` (`PATH` boş → `libreoffice: null`, her dosya `state: unavailable`), `TestOfficeCheckCountsPages` (sahte `soffice` = test ikilisinin kendisi, Go yardımcı süreç deseni `GO_WANT_HELPER_PROCESS=1`; bilinen 2 sayfalık PDF yazar → `pages: 2`; her platformda çalışır, `t.Skip` yok). Komut adı paket değişkenidir: `var sofficeCmd = "soffice"`, `var gstCmd = "gst-launch-1.0"`. `fieldModel.test.ts`: `system` sonucu `media` alanını taşır. `go test -race` server ve netprobe, Linux vet, tam kapı. Saha → `[~]` + Kullanıcı kuyruğu (`1.16 saha`: yeniden üretilen saha uygulaması tahtada çalıştırılır, rapor Claude'a verilir).

- **Kanıt:** 2026-10-29: önce kırmızı, ardından sunucu 4/4, netprobe içerik/Office 5/5, saha raporu 4/4; Go race, Linux vet, Rust field-tests ve tam kapı `Hepsi geçti.`. `0.0.3` Debian paketi ve izole X11/WebKit tek rapor testi 1/1 geçti; ETAP 23 Docker'da Word/PPTX ve H.264/VP9/MP3 başarılı. Gerçek tahta `[~]`; dağıtım/yayın Claude veya kullanıcı kuyruğunda.

### Kapı 1 (gate)
0. Items 1–3 of Kapı 2 (content sending) are also criteria of this gate.
1. [~] Real board + school network + mobile data: a 40-minute lesson ends without a break (or every break heals by itself within 5 s).
2. [~] In the field, ack p95 < 1 s.
3. Acceptance of Step 1.14.
4. Acceptance of Step 1.5 (a student uid is rejected).
5. [~] Owner phone: from scanning the QR or opening the saved tab to control < 3 s; first pairing < 15 s; no login, password or installation at any step.

### Not in this phase
Picker, teams, laser, bell schedule, board WSS.

---

## Faz 2 — Content sending (main goal; merged into the Faz 1 queue)

**Merge (user decision, 2026-10-29):** these cards do not wait for a separate phase; in STATUS they sit in the Faz 1 queue. The Faz 1 general acceptance rules apply. The Kapı 2 criteria below are also Kapı 1 criteria.

**Goal:** On the phone the teacher touches "Dosya gönder" and sends any lesson material (PDF, Word, PowerPoint, Excel, image, video, audio) or a web address; within seconds the content opens on the board by itself and is controlled from the phone. No installation, no login, no school network on the phone (product goal, content types table).
**Prerequisite:** the Step 1.16 field measurement and 1.10a/1.10b (phone connection). If the field invalidates a decision (e.g. content downloads only through the fallback endpoint), Claude updates the card with a D-card.

### Step 2.1 — Contract: content scene, incoming file state and content intents
- **Why:** Every content type (product goal table) opens on the board in one `content` scene. The phone sees the file's progress (downloading, converting, failed) and the scene only through `BoardState` (D3).
- **Read:** `docs/CONVENTIONS.md` "Sözleşme değişikliği sırası", `contracts/schema/state.schema.json`, `intents.schema.json`, `packages/protocol/src/{state,intents}.ts`, `packages/core/src/reduce.ts` (the `approval.decide` and `system.approval` pattern), `contracts/fixtures/valid/*`.
- **Files:** `contracts/schema/state.schema.json`, `contracts/schema/intents.schema.json`, `contracts/fixtures/valid/state-content-snapshot.json` (new), `contracts/fixtures/valid/intent-content-open.json` (new), `contracts/fixtures/valid/intent-system-material-ready.json` (new), `contracts/fixtures/valid/intent-system-incoming.json` (new), `packages/protocol/src/state.ts`, `packages/protocol/src/intents.ts`, `packages/core/src/reduce.ts`, `packages/core/src/content.test.ts` (new), `apps/sahne/src/ipcLink.ts` + `apps/sahne/src/ipcLink.test.ts` (`parseBoardState` accepts the `content` scene and `incoming`, otherwise a restarted stage loses open content), `contracts/README.md` (extension list), `docs/PROTOCOL.md` (intent table and §2 state).
- **Decisions (literal):**
  1. **Shared values (`intents.ts` `LIMITS` and exported constants):** `MATERIAL_ID_PATTERN = /^[A-Za-z0-9_-]{22}$/` (16 bytes base64url). `MEDIA = ['pdf', 'image', 'video', 'audio'] as const`. `ZOOM_LEVELS = [1, 1.5, 2, 3] as const`. `LIMITS.pageCountMax = 2000`, `LIMITS.urlMax = 2048`. File extensions (server and board use the same list; also written to `contracts/README.md`): `pdf` → pdf; `docx doc odt rtf txt pptx ppt ppsx odp xlsx xls ods` → office (pdf after conversion); `jpg png webp gif` → image; `mp4 webm` → video; `mp3 m4a wav ogg` → audio.
  2. **Two changes to `BoardState`:**
     - the `scene` union gains `{ kind: 'content', materialId, media: 'pdf'|'image'|'video'|'audio', page: int ≥ 1, pageCount: int 0…2000 (0 = not known yet), zoom: 1|1.5|2|3, playing: boolean }`;
     - a new top-level field `incoming: null | { materialId, status: 'downloading'|'converting'|'failed', reason?: 'download'|'checksum'|'convert'|'unsupported' }` (`reason` only and always with `failed`). `initialState().incoming = null`.
  3. **New intents and reducer rules:**
     - `content.open {materialId, media}` (phone/board): scene → `{kind:'content', materialId, media, page:1, pageCount:0, zoom:1, playing:false}`.
     - `content.page {delta: -1|1}` or `{to: int}` (never both): only for `media:'pdf'`; a result outside `1 ≤ page ≤ pageCount` → `invalid_state`; `pageCount === 0` → `invalid_state`.
     - `content.zoom {level}`: only `pdf` and `image`; a `level` outside `ZOOM_LEVELS` → `bad_args`.
     - `content.play {}` / `content.pause {}`: only `video` and `audio`; set `playing` true/false. Repeating the same value is still `ok` (idempotent).
     - `content.close {}`: scene not `content` → `invalid_state`; otherwise `idle`.
     - `content.pages {count}` (**board only**, added to `BOARD_ONLY`): scene not `content` with the same `materialId` → `invalid_state`; `count` 1…2000; `pageCount = count`, `page = min(page, count)`.
     - `content.link {url}`: `url` 1…2048 characters, `new URL(url)` succeeds and `protocol` is `http:` or `https:`; otherwise `bad_args`. Scene → `idle` (so the browser is visible). Opening the browser is a side effect, 2.7.
     - `system.material` (**system only**, `SYSTEM_ONLY`): `{materialId, status:'downloading'|'converting'}` → `incoming = {materialId, status}`; `{materialId, status:'failed', reason}` → `incoming = {materialId, status:'failed', reason}`; `{materialId, status:'ready', media}` → `incoming = null` and the scene gets the same initial values as `content.open` (the file **opens by itself**).
     - `system.incoming {materialId, ext, size, sha256}` (**system only**): server → daemon notice; the daemon consumes it and **never forwards** it to the shell (2.3). If it reaches the reducer from any origin → `forbidden` "daemon only". Schema: `ext` from the list above, `size` 1…94371840 (90 MiB), `sha256` `^[0-9a-f]{64}$`.
  4. Existing intents do not change. The `timer` overlay keeps working over the content scene.
- **Don't:** put a file name, file content or path into `BoardState` (names may contain student names; state travels through the cloud); add `seek` or volume intents (deliberate simplicity); add invalid fixtures (`contracts/fixtures/invalid/*` is protected, §6.15).
- **Acceptance:** `content.test.ts` — at least one success and one rejection per new intent: `opens content with defaults`, `page delta and to stay inside pageCount`, `page rejected while pageCount is 0`, `zoom only for pdf and image`, `play and pause only for video and audio`, `close requires content scene`, `pages is board-only and clamps page`, `link accepts http and https only and goes idle`, `system.material walks downloading converting ready`, `system.material failed requires reason`, `system.incoming is always forbidden`, `controller cannot send system.material`; `ipcLink.test.ts`: `parseBoardState accepts content scene and incoming`, `parseBoardState rejects content with a bad materialId`. The four new valid fixtures pass the TS and Go fixture tests. `validate-contracts` and full gate.

- **Evidence:** 2026-10-30: Twelve red/green core content intent tests, two stage IPC tests, one phone snapshot test; four new valid fixtures pass JSON Schema, TypeScript and Go; full gate `Hepsi geçti.`. A count-only `content.pages` cannot independently check material identity; noted for Claude in STATUS.

### Step 2.2 — Server: upload ticket, spool, type check, de-duplication
- **Why:** The phone uploads a file once over mobile data; the board downloads it from there (D9). The same file sent again the same day costs the phone no data (product goal item 3).
- **Read:** 1.10a `controller.go` and PROTOCOL §7.3, `internal/server/queue.go` (`Enqueue`), `internal/server/lease.go` (`enqueueController` pattern), `internal/server/store/migrations/`, `internal/config/config.go`, ADR 0011.
- **Files:** `internal/server/spool.go` (new), `internal/server/spool_test.go` (new), `internal/server/sniff.go` (new), `internal/server/sniff_test.go` (new), `internal/server/controller.go`, `internal/server/controller_test.go`, `internal/server/server.go`, `internal/config/config.go` + test (`TP_SPOOL_DIR`), `cmd/tahtapilot-server/main.go`, `docs/PROTOCOL.md` (§7.3 and a new §10 "Dosya aktarımı").
- **Decisions (literal):**
  1. **Spool:** directory `TP_SPOOL_DIR` (default `<TP_DB directory>/spool`, 0700). Files `<first 16 hex of boardID>/<materialId>.<ext>` with an in-memory index (`map`) — **no** DB table; on restart the directory is scanned (`<materialId>.<ext>` + file mtime). `materialId` = 16 random bytes base64url. Limits: **90 MiB** per file (`94371840`), **300 MiB** per board (above it 507 `{"error":"spool_full"}`, ADR 0011), **1 GiB** in total; when space is needed, expired files go first, then the oldest; if still not enough, 507 `{"error":"spool_full"}`. Retention **8 hours** (one school day); sweeper every 5 minutes.
  2. **Ticket (WebSocket, on the 1.10a connection):** phone → `{"t":"upload","ext":"<extension>","size":<bytes>,"sha256":"<64 hex>"}`. Lease not open → `{"t":"upload-error","code":"lease_invalid"}`; `ext` not in the list or `size` outside 1…90 MiB → `{"t":"upload-error","code":"bad_request"}`. If the same board's spool holds the same `sha256` + `ext` → `{"t":"upload-dedup","materialId":"…"}` and at once a `system.incoming` into the board queue (below). Otherwise `{"t":"upload-ticket","url":"/v1/transfer/<ticket>","materialId":"…"}`; the ticket is 16 bytes base64url, valid **5 min**, single use, kept in memory as `{board, device, materialId, ext, size, sha256, expires}`.
  3. **Upload:** `PUT /v1/transfer/{ticket}` (the ticket is the credential). Missing/expired/used ticket → 410 `{"error":"ticket_gone"}`. `Content-Length` different from the ticket `size` → 400. The body streams through `http.MaxBytesReader(size)` into a temporary file (`<spool>/<…>.part`) while SHA-256 is computed. The first 512 bytes go through `sniff.go` (below); a mismatch → 415 `{"error":"unsupported_type"}`. A byte count or sha mismatch → 422 `{"error":"checksum"}`. In all these cases `.part` is deleted. On success `.part` → `<materialId>.<ext>` (rename), 201 `{"materialId":"…"}`, then `system.incoming` into the board queue. Rate: one upload at a time per device (a second one → 429 `{"error":"busy"}`).
  4. **`sniff.go` (pure):** `func sniffOK(ext string, head []byte) bool`. Signatures: pdf `%PDF-`; jpg `FF D8 FF`; png `89 50 4E 47 0D 0A 1A 0A`; webp `RIFF`+4 bytes+`WEBP`; gif `GIF87a`/`GIF89a`; docx/pptx/ppsx/xlsx/odt/odp/ods `50 4B 03 04`; doc/ppt/xls `D0 CF 11 E0 A1 B1 1A E1`; rtf `{\rtf`; txt: the first 512 bytes are valid UTF-8 without NUL; mp4/m4a: bytes 4–7 are `ftyp`; webm `1A 45 DF A3`; mp3 `ID3` or first byte `FF` with the top 3 bits of the second byte `111`; wav `RIFF`+4+`WAVE`; ogg `OggS`.
  5. **`system.incoming`:** with the `enqueueController` pattern (outside any transaction) `{v:1, kind:'intent', id:<new>, baseRev:0, type:'system.incoming', args:{materialId, ext, size, sha256}}`.
  6. **Download endpoint:** `GET /v1/board/material/{materialId}` — `withBoardAuth` (signed; the signed path has no query); a file not in **that board's** spool → 404 `{"error":"not_found"}`. `http.ServeContent` (Range, `Content-Length`, `Accept-Ranges`), `Content-Type` `application/octet-stream`, `Cache-Control: no-store`. The response body is not D6-signed; integrity is checked on the board against `system.incoming.sha256`, which arrived through the signed poll (write this in PROTOCOL §10).
  7. File names are never stored or logged; logs show only the first 6 characters of `materialId`, `ext` and `size`.
- **Don't:** permanent storage, file conversion, opening or reading content (only the 512-byte signature check); serving another board's file; accepting a ticket anywhere but the URL; storing the spool in the DB.
- **Acceptance:** `sniff_test.go`: `TestSniffAcceptsEverySignature` (real header bytes per extension), `TestSniffRejectsMismatch` (a PNG named `.pdf`, a NUL inside `.txt`). `spool_test.go`: `TestUploadTicketAndPut` (ticket → PUT → 201 → `system.incoming` with the right fields), `TestUploadRejects` (410 for a reused ticket, 400 size, 415 signature, 422 sha, no `.part` left), `TestUploadDedup` (same sha on the second request → `upload-dedup` and a new `system.incoming`), `TestSpoolLimitsAndSweep` (gone after 8 h; above 1 GiB the oldest is removed; per-board 300 MiB → 507; 507 when space cannot be freed), `TestBoardMaterialDownload` (signed GET full body and `Range: bytes=10-19` → 206; another board 404; unsigned 401). `controller_test.go`: `TestControllerUploadRequiresLease`. `go test -race` server, Linux vet, full gate.

- **Evidence:** 2026-10-30: Red/green signature, upload-ticket, dedup, quota, 507, lease, reload and signed byte-range tests passed; `go test -race -count=1 ./internal/server/` and Linux Go vet passed; full gate ended `Hepsi geçti.`.

### Step 2.3 — Board: download, vault and Office → PDF conversion
- **Why:** The board downloads the file so that a cut does not hurt, verifies it, converts Office files to PDF with its own LibreOffice and tells the shell "ready"; the content opens by itself (product goal; Docker ETAP 23: Word 1.2 s, PowerPoint 0.9 s).
- **Read:** `internal/board/link.go` (`deliver`), `transport.go` (one `http.Client`, `endpoint`, `PollRetryDelay`), `internal/identity` (`WriteFileAtomic`), `internal/board/convert.go` (1.19), `packaging/debian/tahtapilotd.service`, `packaging/debian/postinst`, `tools/etap-docker/RESULTS.md`, the 2.1 contract.
- **Files:** `internal/board/material.go` (new), `internal/board/material_test.go` (new), `internal/board/link.go`, `internal/board/link_test.go`, `internal/board/daemon.go`, `packaging/debian/tahtapilotd.service`, `packaging/debian/postinst`, `docs/ARCHITECTURE.md` (the tahtapilotd running line), `docs/SECURITY.md` (vault permissions). `internal/board/convert.go` was written in 1.19; reuse it unchanged.
- **Decisions (literal):**
  1. **Service user (so the stage can read the vault):** remove `DynamicUser=yes`; `User=tahtapilot`, `Group=tahtapilot`, `StateDirectoryMode=0755`. `postinst`: `getent passwd tahtapilot >/dev/null || adduser --system --group --no-create-home --home /var/lib/tahtapilot tahtapilot`. (With DynamicUser the state directory lives under `/var/lib/private` and the session user cannot read the vault. No daemon is installed in the field yet; nothing needs migrating.) All other hardening stays. `identity.json` and the enrollment files stay 0600 (current writes).
  2. **Vault:** `/var/lib/tahtapilot/vault/` (0755). Files `<materialId>.<final extension>` (`.pdf` for Office), 0644 (`os.Chmod`, independent of the umask). Cleanup: after every new file, files older than 7 days and everything above 2 GiB in total (oldest first) are deleted.
  3. **Flow (`link.deliver`, only `type == "system.incoming"`):** the envelope is **not** forwarded to the shell; in a separate goroutine, one file at a time (an ordered queue of at most 8 waiting; beyond that `failed/download`):
     a. If the vault already holds `<materialId>.*` with a fitting extension → go to step e.
     b. To the shell: `system.material {materialId, status:'downloading'}`.
     c. Download: signed `GET /v1/board/material/{id}` with `LongPoll`'s own `http.Client` and endpoint selector, into `<vault>/.part/<materialId>`; after a cut continue with `Range: bytes=<current size>-` (206 expected; on 200 start over). Transient errors (network, 5xx, 503 from the school network) → at most 6 attempts with `PollRetryDelay`; 404 → `failed/download` at once. No time limit while bytes keep arriving.
     d. Size or SHA-256 different from `system.incoming` → delete the file → `failed/checksum`.
     e. Office → `system.material {status:'converting'}` → `convert.go` → on success `<id>.pdf` and the original is deleted; on failure `failed/convert`. An unknown extension → `failed/unsupported`.
     f. `system.material {materialId, status:'ready', media}`.
     The shell's acks for these envelopes are routed to nobody on the server (no sending connection, 1.10a item 7). Every `system.material` envelope the daemon creates gets a new id from `newIntentID`, `baseRev:0`, origin `system`, and goes through `ForwardIntent`; if the shell is offline (`ErrShellOffline`) retry every 2 s at most 30 times, then give up (the file stays in the vault; the phone can reopen it).
  4. **Conversion:** exactly as defined in 1.19 (`convert.go`, 120 s, one at a time). If `soffice` is missing or fails → `failed/convert`. The macro security setting is never touched.
  5. **Package:** the `.deb` `Depends` list from 1.13 already contains LibreOffice and `gstreamer1.0-libav`; nothing to add.
- **Don't:** move the file to the shell over IPC; `xdg-open`; know or log the file name; convert in the shell; a second `http.Client` for downloads; change macro security.
- **Acceptance:** `material_test.go` (`httptest` + fake shell): `TestMaterialDownloadsVerifiesAndReady` (order downloading → ready; a 0644 file in the vault), `TestMaterialResumesAfterCut` (the connection breaks at 50% → continues with `Range`, one file, correct sha), `TestMaterialChecksumMismatch` (`failed/checksum`, no file), `TestMaterialAlreadyInVault` (no download request, straight to ready), `TestMaterialNotForwardedToShell` (`system.incoming` never reaches the shell as an `intent`), `TestVaultSweep` (7 days and 2 GiB). The 1.19 `convert_test.go` keeps passing. Claude runs the `internal/board` tests once against the real `soffice` in Docker ETAP 23 (not the agent). `go test -race` board, Linux vet, full gate.
- **Evidence:** 2026-10-30: Red/green material and download-edge tests, local-ack isolation, bounded queue and offline retry passed; existing conversion tests green, board Go race and Linux vet passed, full gate ended `Hepsi geçti.`. Real soffice Docker verification remains pending Claude.

### Step 2.4 — Stage: content scene (PDF, image, video, audio)
- **Why:** The `content` scene opens full screen on the board and is readable from 4 m; a teacher standing at the board can also turn pages there.
- **Read:** `apps/sahne/src/StageWindow.tsx` (`dispatch`, the IPC `intent` flow), `apps/sahne/src/dev/pdfBackend.ts` and `PdfSpike.tsx` (pdf.js setup, worker, cmaps), `packages/scenes/src/ScenePresenter.tsx`, ASSETS.md, `tools/etap-docker/RESULTS.md`, 2.1 and 2.3.
- **Files:** `apps/sahne/src/content/ContentStage.tsx` (new), `apps/sahne/src/content/pdfDoc.ts` (new; a production copy of `dev/pdfBackend.ts` with the same settings), `apps/sahne/src/content/contentModel.ts` (new), `apps/sahne/src/content/contentModel.test.ts` (new), `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/app.css`, `apps/sahne/src-tauri/src/vault.rs` (new), `apps/sahne/src-tauri/src/main.rs`, `apps/sahne/src-tauri/Cargo.toml` (`tauri` feature `protocol-asset`), `apps/sahne/src-tauri/tauri.conf.json` (`assetProtocol`, CSP), `apps/sahne/vite.config.ts` (pdf.js resources in the production build), `packages/scenes/src/ScenePresenter.tsx` + `scenes.css` (phone preview), `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **File access:** Rust command `vault_lookup(material_id: String) -> Option<VaultEntry { path: String, media: String }>`: `material_id` not matching `^[A-Za-z0-9_-]{22}$` → `None`; the first existing `/var/lib/tahtapilot/vault/<id>.<ext>` in the 2.1 extension order; `media` from the extension. No other directory. `tauri.conf.json`: `app.security.assetProtocol = { "enable": true, "scope": ["/var/lib/tahtapilot/vault/*"] }`; the CSP gains `img-src … asset: http://asset.localhost`, `media-src asset: http://asset.localhost`, `connect-src … asset: http://asset.localhost` (existing values stay). File URL: `convertFileSrc(path)`.
  2. **`content.open` check:** before handing a phone `content.open` to the engine, `StageWindow` calls `vault_lookup`; if the file is missing or `media` differs, the engine never sees it and the shell sends `out` with `ack {ok:false, code:'invalid_state', message:'material missing'}` (the phone uploads again, 2.5). `system.material` and board touches go to the engine directly.
  3. **`ContentStage`** (only when `scene.kind === 'content'`, full window, background `--tp-surface`):
     - **pdf:** `pdfDoc.ts` with `fetch(convertFileSrc(path))` → `ArrayBuffer` → pdf.js; once opened, `dispatch('content.pages', { materialId, count: pdf.numPages })` once (D37). The page fits the screen; with `zoom > 1` it is scaled by `zoom` and panned with one finger (`pointer` events, CSS `transform` only). `tp-page-turn` once on every page change. If it cannot open: `uyari` icon 96 px + `content.openFailed` "Bu dosya açılamadı. Telefondan yeniden gönder." in the middle.
     - **image:** `<img>` fitted to the screen (`object-fit: contain`), same zoom/pan.
     - **video:** `<video src=… playsInline>` fitted to the screen; `playing` true → `play()`, false → `pause()`; when the video ends the board dispatches `content.pause`. No control bar.
     - **audio:** `ses` icon 160 px in the middle + a large `devam`/`duraklat` button; the `<audio>` element is invisible.
     - **Buttons on the board (64 × 64, `--tp-touch`):** top right `kapat` → `content.close`; for pdf, bottom left `onceki` → `content.page {delta:-1}`, bottom right `sonraki` → `{delta:1}`; for video/audio, bottom centre `devam`/`duraklat` → `content.play`/`content.pause`. The window takes touch while content is open (add `content` to the existing `needsInput` logic).
  4. **`incoming` indicator (on the board):** while `incoming.status` is `downloading`/`converting`, a small card at the top right: `yukleniyor` icon with `tp-spin` + `content.downloading` "Dosya geliyor…" / `content.converting` "Dosya hazırlanıyor…"; `failed` → `uyari` + `content.failedOnBoard` "Dosya açılamadı." It hides itself after 5 s (view only; the state is not cleared from the phone).
  5. **Phone preview (`ScenePresenter`, `content`):** the file is not shown; a type icon (`pdf`/`gorsel`/`video`/`ses`) 96 px + `content.pageOf(page, pageCount)` "Sayfa 3 / 12" (pdf, `pageCount > 0`), for video/audio `content.playing` "Oynatılıyor" / `content.paused` "Duraklatıldı".
  6. **Assets:** icons `kapat`, `onceki`, `sonraki`, `devam`, `duraklat`, `uyari`, `yukleniyor`, `pdf`, `gorsel`, `video`, `ses`; animations `tp-page-turn`, `tp-spin`, `tp-fade-in`. If one is missing from ASSETS.md, write a proposal (never invent).
- **Don't:** `xdg-open`; content from an external URL; read files outside the vault; a video control bar, volume or seeking; show logo or credit over content; show the file name.
- **Acceptance:** `contentModel.test.ts` (pure helpers): `fit scales page into the stage`, `zoom keeps pan inside bounds`, `buttons per media` (pdf → close/previous/next; video → close/play), `needsInput true for content`. Rust: `vault.rs` tests `rejects bad id`, `finds by extension order`, `maps media`. `cargo check` + full gate. Visual: Claude takes screenshots for PDF/image/video/audio in Docker ETAP 23 → `[~] visual check pending (Claude)`; field → `[~]`.
- **Evidence:** 2026-10-31: Four content-model tests and three Rust vault tests passed; production Vite build, Cargo check, stage test suite (33), and full gate passed (`Hepsi geçti.`). `[~]` Claude's four-media Docker screenshots, 2.4v design and real ETAP field verification remain pending.
- **Design (2026-10-30):** `docs/DESIGN.md` §7.8 (needs 1.21): the content scene background is `Whiteboard` (content fills the area inside the frame); the first page/image enters once with `tp-magnet-in` and two magnets at its top corners; on arrival a note at the top right for 4 s: `content.arrived` "Tahtaya geldi" (highlighted) and `content.arrivedFrom(name)` → `` `${name} gönderdi` `` from the board state's controller name (omitted when unknown); the `incoming` card is a white sheet with one magnet; board buttons are white with a 3u ink border.
- **Split (2026-10-30, AGENTS.md point 8):** the agent implements this card without its `Design (2026-10-30)` line — behaviour, strings, structure and tests, with plain markup and existing styles; no new colours, fonts, shadows or motion. Claude adds the look afterwards in `[C] 2.4v`.
- **Note for 2.4v (Claude, audit 2026-10-31-11):** the board's incoming card uses `tp-spin`, which DESIGN.md §6 allows only on the phone — 2.4v replaces it; while content is open the timer overlay is not drawn at all — 2.4v draws the corner timer note over `ContentStage`.

### Step 2.5 — Phone: Send (file, web address, photo) [x]
- **Why:** The product's main button. The teacher picks any lesson file on the phone and sends it; no installation, no login, little data (product goal).
- **Read:** 1.10b `CloudLink`, 1.11 Live tab, the 2.1 contract, the 2.2 ticket flow, UX §3, ASSETS.md.
- **Files:** `apps/kumanda/src/send/Send.tsx` (new), `apps/kumanda/src/send/prepare.ts` (new), `apps/kumanda/src/send/prepare.test.ts` (new), `apps/kumanda/src/send/upload.ts` (new), `apps/kumanda/src/send/upload.test.ts` (new), `apps/kumanda/src/send/bag.ts` (new), `apps/kumanda/src/send/bag.test.ts` (new), `apps/kumanda/src/link/BoardLink.ts`, `apps/kumanda/src/link/CloudLink.ts`, `apps/kumanda/src/link/DemoLink.ts`, `apps/kumanda/src/App.tsx`, `apps/kumanda/src/app.css`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **Buttons** (Live tab, bottom 40%, height `var(--tp-touch-phone)`, in this order): `gonder` icon + `send.file` "Dosya gönder" (primary, full width); side by side `baglanti` + `send.link` "Web adresi gönder" and `kamera` + `send.photo` "Fotoğraf çek". While content is open, the content controls (item 6) appear above these buttons.
  2. **Pickers:** "Dosya gönder" → `<input type="file">` **without** `capture` and without `multiple`, with `accept` = every 2.1 extension (`.pdf,.docx,…`) + `application/pdf,image/*,video/mp4,video/webm,video/quicktime,audio/*` (`.mov` is in the 2.1 list since D69). Without `capture`, iPhone offers "Fotoğraf Arşivi", "Fotoğraf veya Video Çek" and "Dosya Seç" (Files, iCloud Drive, downloads), and Android opens its file picker with the gallery, downloads and Drive. "Fotoğraf çek" → `accept="image/*" capture="environment"` (camera directly). Field check (Kapı 2 item 2): on both an iPhone and an Android phone, "Dosya gönder" reaches a photo in the gallery and a PDF in the downloads folder.
  3. **`prepare.ts` (pure + browser API):** the extension comes from the file name in lower case; `jpeg` → `jpg`; not in the list → `send.unsupported` "Bu dosya türü gönderilemiyor. PDF, Word, PowerPoint, Excel, resim, video ya da ses gönder." Images (`jpg png webp`, plus iPhone `heic`/`heif`): `createImageBitmap(file, { imageOrientation: 'from-image' })`; when the long edge > 2560 or the size > 1.5 MiB or the type is `heic/heif`, draw it on a canvas with the long edge 2560 and `toBlob('image/jpeg', 0.85)` → `jpg` (EXIF/GPS dropped). A `heic` that cannot be decoded → `send.unsupported`. `gif` unchanged. Other types unchanged. Size > 90 MiB → `send.tooLarge` "Dosya 90 MB'tan büyük. Daha küçük bir dosya seç." Size > 20 MiB → confirmation `send.dataConfirm(mb)` "Bu dosya yaklaşık {mb} MB mobil veri kullanacak. Gönderilsin mi?" (`send.confirm` "Gönder" / `send.cancel` "Vazgeç"). SHA-256: `crypto.subtle.digest('SHA-256', await blob.arrayBuffer())` → lower-case hex.
  4. **`upload.ts`:** `BoardLink` gains `requestUpload(meta: {ext, size, sha256}): Promise<{kind:'ticket', url, materialId} | {kind:'dedup', materialId} | {kind:'error', code}>` (CloudLink: the 2.2 WebSocket messages, no answer within 15 s → `{kind:'error', code:'timeout'}`; DemoLink: always `dedup`). With a ticket, `PUT url` through `XMLHttpRequest` (body = the prepared blob), `upload.onprogress` → percent. 201 → done; 410/415/422/507 and network errors → `send.failedType` "Bu dosya türü tahtada açılamaz.", `send.failedNetwork` "Gönderilemedi. İnterneti kontrol edip tekrar dene.", `send.serverFull` "Sunucu şu an dolu. Biraz sonra tekrar dene.". With `dedup` nothing is uploaded.
  5. **Status line** (one line above the buttons): while uploading `send.uploading(pct)` "Gönderiliyor… %{pct}" with a progress bar (`--tp-accent`); then, when `state.incoming.materialId` is this file: `downloading` → `send.boardDownloading` "Tahtaya iniyor…", `converting` → `send.boardConverting` "Tahtada hazırlanıyor…", `failed` → `send.boardFailed` "Tahta bu dosyayı açamadı." (for `convert` an extra line `send.convertHint` "PDF olarak kaydedip tekrar gönder."); once the scene is `content` with this `materialId` → `send.opened` "Tahtada açıldı" + `onay` icon with `tp-check-draw` for 3 s.
  6. **Content controls** (while the scene is `content`): pdf → `onceki` / `content.pageOf` / `sonraki` and `yakinlastir`/`uzaklastir` (one step up/down in `ZOOM_LEVELS`); image → `yakinlastir`/`uzaklastir`; video/audio → `devam`/`duraklat`; always `kapat` → `content.close`. Every button with `tp-press`; the result comes with the `ack` (no optimistic update).
  7. **Bag (`bag.ts`, this tab session only, in memory):** the last 10 sends `{materialId, ext, media, displayName, blob}`; `displayName` = the file name (phone only, never sent anywhere; for a photo `send.photoName(time)` "Fotoğraf 10:42"). The Bag tab is enabled: a list with a type icon + name + `bag.reopen` "Tekrar aç" per row → `content.open {materialId, media}`; on an `invalid_state` ack the step 4 flow runs again with the same blob (ticket/dedup) — no extra question to the user. Empty: illustration `bos-canta` + `bag.empty` "Bu derste gönderdiğin dosyalar burada görünür."
- **Don't:** send the file name to the server or the board; write files to `localStorage`/IndexedDB; depend on Share Target (2.6 optional); optimistic state; new visuals.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Telefona «Dosya gönder», «Web adresi gönder» ve «Fotoğraf çek» düğmeleri geldi.`
- **Acceptance:** `prepare.test.ts`: `maps extensions and jpeg alias`, `rejects unknown extension`, `rejects over 90 MiB`, `asks confirmation over 20 MiB`, `downscales large images to 2560 jpeg` (fake `createImageBitmap`/canvas), `keeps small png and gif`, `sha256 hex`. `upload.test.ts` (fake XHR and link): `ticket uploads with progress`, `dedup skips upload`, `maps 410/415/422/507/network`. `bag.test.ts`: `keeps last 10`, `reopen invalid_state reuploads`. Visual: buttons, upload, converting, opened, pdf/video controls, Bag at 320 and 390 px → `[~] visual check pending (Claude)`.
- **Design (2026-10-30):** `docs/DESIGN.md` §7.3 (needs 1.21): "Dosya gönder" is the yellow `tp-btn`, the other two `tp-btn--quiet`; the status line is the handwritten status sentence of §7.3 (`send.opened` in `--tp-green`); the progress bar is 6 px `--tp-blue`; Bag rows are ruled rows with a red hand-drawn tick, the name and `send.photoName`-style time; the empty Bag keeps `bos-canta`.
- **Split (2026-10-30, AGENTS.md point 8):** the agent implements this card without its `Design (2026-10-30)` line — behaviour, strings, structure and tests, with plain markup and existing styles; no new colours, fonts, shadows or motion. Claude adds the look afterwards in `[C] 2.5v`.
- **Evidence:** 2026-11-01 2.5: red missing prepare/upload/Bag modules, then green 18 acceptance tests (including CloudLink ticket and timeout), 54 phone tests, TypeScript, production phone build and full gate `Hepsi geçti.`. Plain UI and exact card strings; 320/390 px visual and real iPhone/Android/ETAP checks remain [~]. The web-address button awaits the separately scoped 2.7 LinkSheet.

### Step 2.6 — "Paylaş" menu on Android (Share Target) [x]
- **Why:** A teacher reading a PDF in another app (WhatsApp, Drive, a PDF viewer, the gallery) should find TahtaPilot in that app's **Paylaş** menu and send the file to the board in one touch (user request 2026-10-30). Android Chrome lists a web app in the share menu once it is added to the home screen (Web Share Target). iPhone does not let any web page into its share menu; iPhone users keep using "Dosya gönder" (2.5), which already opens the photo library and the Files app. Adding to the home screen stays **optional**: nothing else depends on it (product goal item 2).
- **Read:** `apps/kumanda/public/manifest.webmanifest`, `apps/kumanda/vite.config.ts`, `apps/kumanda/src/main.tsx`, 2.5 (`prepare.ts`, `upload.ts`, `LinkSheet`), `internal/server/server.go` (SPA serving, D18 cache headers).
- **Files:** `apps/kumanda/public/manifest.webmanifest`, `apps/kumanda/src/sw.ts` (new), `apps/kumanda/vite.config.ts` (a second entry that emits `sw.js` at the site root), `apps/kumanda/src/main.tsx`, `apps/kumanda/src/send/shareInbox.ts` (new), `apps/kumanda/src/send/shareInbox.test.ts` (new), `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/InstallHint.tsx` (new), `apps/kumanda/src/app.css`, `internal/server/server.go`, `internal/server/server_test.go`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **Manifest:** remove the `_comment` field and add
     ```json
     "share_target": {
       "action": "/paylas",
       "method": "POST",
       "enctype": "multipart/form-data",
       "params": {
         "title": "title",
         "text": "text",
         "url": "url",
         "files": [{ "name": "dosya", "accept": ["application/pdf", "image/*", "video/mp4", "video/webm", "video/quicktime", "audio/*", "application/msword", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "application/vnd.ms-powerpoint", "application/vnd.openxmlformats-officedocument.presentationml.presentation", "application/vnd.ms-excel", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "application/vnd.oasis.opendocument.text", "application/vnd.oasis.opendocument.presentation", "application/vnd.oasis.opendocument.spreadsheet", "application/rtf", "text/plain", ".pdf", ".docx", ".doc", ".odt", ".rtf", ".txt", ".pptx", ".ppt", ".ppsx", ".odp", ".xlsx", ".xls", ".ods", ".jpg", ".jpeg", ".png", ".webp", ".gif", ".heic", ".mp4", ".webm", ".mp3", ".m4a", ".wav", ".ogg"] }]
       }
     }
     ```
  2. **Service worker (`sw.ts` → `/sw.js`, scope `/`):** no caching, no offline mode. It handles only `fetch` events with `method === 'POST'` and pathname `/paylas`: reads `request.formData()`, takes the first `dosya` file (if any) and the `title`/`text`/`url` strings, stores them in IndexedDB database `tahtapilot-share`, store `inbox`, key `last` as `{ file?: Blob, name?: string, text?: string, url?: string, at: <Date.now()> }`, then responds with `Response.redirect('/?paylas=1', 303)`. Every other request goes to the network untouched (`return` without `respondWith`). `main.tsx` registers it once with `navigator.serviceWorker?.register('/sw.js')` after the app renders; registration errors are ignored.
  3. **`shareInbox.ts`:** `export async function takeShared(): Promise<Shared | null>` reads and **deletes** `inbox/last`; an entry older than 10 min is ignored. `Shared` = `{ kind: 'file', file: File } | { kind: 'link', url: string } | null` — a file wins; otherwise the first `http(s)` URL found in `url`, then in `text` (2.7 `normalizeUrl`); nothing usable → `null`.
  4. **App flow:** when the page loads with `?paylas=1`, `history.replaceState(null, '', '/')` and call `takeShared()`. A file → the Live tab shows a confirmation sheet: file type icon + file name (phone only) + `share.confirmTitle` "Tahtaya gönderilsin mi?" + primary `send.confirm` "Gönder" / `send.cancel` "Vazgeç"; "Gönder" runs exactly the 2.5 flow (`prepare` → `upload`), including the 20 MiB data question. A link → the 2.7 `LinkSheet` opens with the address filled in. `null` → one line `share.noFile` "Paylaşılan dosya bulunamadı. Tekrar dene." for 4 s. If the phone is not paired, the shared entry stays in the inbox and the pairing screens run first; after `approved` the flow continues.
  5. **Optional install hint (`InstallHint.tsx`):** only when the browser fires `beforeinstallprompt` (Android Chrome) and the app is not already standalone (`matchMedia('(display-mode: standalone)')`): at the bottom of the Tools tab a small card `share.installTitle` "Paylaş menüsünde görünsün" + `share.installHint` "TahtaPilot'u ana ekrana eklersen, telefondaki uygulamaların Paylaş menüsünde çıkar." + button `share.installButton` "Ana ekrana ekle" → `prompt()`. Dismissing it hides it for 30 days (`localStorage['tp.installHintHiddenUntil']`). Never shown on iPhone, never a blocking dialog.
  6. **Server:** `POST /paylas` (when the service worker is not active yet) → 303 to `/`. `/sw.js` and `/manifest.webmanifest` get `Cache-Control: no-cache` (overrides the D18 one-hour rule for these two files).
- **Don't:** cache pages or offline mode in the service worker; send the file name to the server or the board; ask the user to install anything; show the install hint more than once per 30 days; any change for iPhone beyond the normal "Dosya gönder".
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Android telefonlarda başka bir uygulamadaki dosyayı «Paylaş» menüsünden doğrudan tahtaya gönderebiliyorsun.`
- **Acceptance:** `shareInbox.test.ts` (fake IndexedDB): `takes and deletes the shared file`, `ignores entries older than 10 minutes`, `prefers file over url over text`, `extracts the first http url from text`. `server_test.go`: `TestSharePostRedirects` (303 to `/`), `TestServiceWorkerNoCache`. Full gate. Visual: confirmation sheet and install card at 390 px → `[~] visual check pending (Claude)`. Field (User queue, `2.6 field`): on an Android phone with Chrome, add TahtaPilot to the home screen, open a PDF in WhatsApp or Drive, Share → TahtaPilot → Gönder → the PDF opens on the board.
- **Evidence:** 2026-11-01: Four share-inbox acceptance tests failed before the module then passed; the 303 server test failed (404) before the route then passed with the service-worker cache check. Phone production build emitted `/sw.js`; TypeScript, Go race, contracts, Vitest, Cargo and the full gate passed (`Hepsi geçti.`). `[~]` 390 px phone visual review (Claude) and physical Android/ETAP 23 share flow remain pending.

### Step 2.7 — Web address in the board's browser [x]
- **Why:** YouTube, EBA or any page opens on the board; the teacher does not walk to the board (the user approval of AGENTS.md §6.5 is given on the phone).
- **Read:** 2.1 `content.link`, `StageWindow.tsx` (the `approval.decide`/`lease.end` side-effect pattern), `apps/sahne/src-tauri/src/main.rs`.
- **Files:** `apps/sahne/src-tauri/src/link.rs` (new), `apps/sahne/src-tauri/src/main.rs`, `apps/sahne/src/StageWindow.tsx`, `apps/sahne/src/linkToast.tsx` (new), `apps/sahne/src/app.css`, `apps/kumanda/src/send/LinkSheet.tsx` (new), `apps/kumanda/src/send/linkInput.ts` (new), `apps/kumanda/src/send/linkInput.test.ts` (new), `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`.
- **Needs D75** (guard exception, P-24 decided 2026-11-01).
- **Decisions (literal):**
  0. **Phone button (amended 2026-11-01):** 2.5v removed the disabled "Web adresi gönder" button. Re-add it in `Send.tsx` inside `.k-send-actions`, between the file and the photo button: `<button className="tp-btn tp-btn--quiet tp-press" disabled={working.current || pending !== null} onClick={…opens LinkSheet…}><Icon name="baglanti" size={24} />{strings.send.link}</button>`. No CSS: the 2.5v styles turn the two quiet buttons into tiles.
  1. **Phone (`LinkSheet`):** "Web adresi gönder" opens a bottom sheet: a text field (label `link.label` "Web adresi", `inputmode="url"`), `link.paste` "Yapıştır" (`navigator.clipboard.readText()`; without permission it silently does nothing), primary `link.send` "Tahtada aç". `linkInput.ts` `normalizeUrl(text)`: trimmed; without a scheme `https://` is prefixed; failed `URL` parsing or a protocol other than `http:`/`https:` → `link.invalid` "Geçerli bir web adresi yaz.". Before sending, a confirmation line `link.confirm` "Bu adres tahtada tarayıcıda açılsın mı?" + the host name (`URL.hostname`) + `send.confirm`/`send.cancel`. On confirm `content.link {url}`.
  2. **Board:** for `content.link`, once `out.ack.ok`, `StageWindow` calls `invoke('open_link', { url })`. Rust `open_link(url: String) -> Result<(), String>`: length ≤ 2048, no `url` crate — manual check: starts with `https://` or `http://`, no whitespace or control characters; then `std::process::Command::new("xdg-open").arg(&url).spawn()` (only this line; the AGENTS.md §6.5 exception). On error the shell shows `link.failed` "Adres açılamadı." for 5 s.
  3. **Notice:** a 3 s `linkToast` at the bottom centre of the board: `baglanti` icon + `link.opening` "Tarayıcıda açılıyor…".
  4. If the school network blocks a page, the browser shows its own block page; TahtaPilot does nothing about it.
- **Don't:** schemes other than `http`/`https`; file paths; log the address or write it into `BoardState`; choose a browser (system default); try to get around a block.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Telefondan gönderilen web adresi tahtanın tarayıcısında açılıyor.`
- **Acceptance:** `linkInput.test.ts`: `adds https when missing`, `rejects javascript and file schemes`, `rejects over 2048`, `hostname for confirm`. Rust `link.rs` tests: `accepts http and https`, `rejects other schemes and control chars`. `cargo check` + full gate. Visual → `[~] visual check pending (Claude)`; field → `[~]`.
- **Evidence:** 2026-11-01 2.7: four URL acceptance tests were red before implementation then passed, two Rust URL validation tests passed, 60 phone tests, phone production build, both TypeScript checks and both Tauri configurations passed. The full gate ended `Hepsi geçti.`; physical ETAP/browser and phone visual checks remain [~].

### Kapı 2 (gate; merged into Kapı 1)
1. [~] Real ETAP + school network + **mobile data** on the phone: a 5 MB PDF, a Word file (`.docx`), a PowerPoint file (`.pptx`), a photo and a 20 MB MP4 are sent from the phone; each opens on the board (PDF/image ≤ 10 s, Office ≤ 30 s, in at least 9 of 10 attempts). A web address opens in the board's browser.
   - Board leg measured 2026-12-14 (D113 `kapi2.json` through the lab, board 063a03a2 on 0.230, school network; files sent by the lab, not by a phone): PDF 10/10 p50 2.4 s p95 3.1 s; photo 10/10 0.6 s / 1.2 s; Word 10/10 1.2 s / 1.2 s; PowerPoint 10/10 1.2 s / 1.3 s; video 10/10 8.6 s / 8.7 s. Every limit met. Open: the phone's mobile-data leg and the web address (field observation).
2. [~] Without installation: photos and PDFs are sent from a normal tab in Android Chrome and iPhone Safari; no step asks for a login, password or installation.
3. A 90 MiB PDF continues after a cut; on a SHA mismatch it is not opened (test).
3b. [~] Android: a PDF opened in WhatsApp or Drive is sent with Paylaş → TahtaPilot → Gönder (after the optional home-screen shortcut).
4. [~] The user uses it in every lesson for two weeks and runs presentations without walking to the board.

---

### Step 2.8 — Sending never asks the teacher to try again [x]
- **Why:** User decision 2026-11-01: sending from the phone must be as effortless as posting on a social app, with nothing to set up ("öğretmenden şu ayarı yap, şurayı aç gibi bir şey istemek yasak"). The user chose to stay in the browser (no WhatsApp line, no native app). Today one dropped mobile connection, a screen that locks during upload, or a tab the teacher leaves for WhatsApp ends in `send.failedNetwork`, and the teacher has to pick the file again. Social apps keep trying by themselves; so do we. The 20 MiB mobile-data question also interrupts ordinary videos; it moves to 50 MiB.
- **Read:** Step 2.5 (decisions 3–5), `apps/kumanda/src/send/{Send.tsx,upload.ts,upload.test.ts,prepare.ts,prepare.test.ts}`, `packages/theme/src/strings.ts` (`send`).
- **Files:** `apps/kumanda/src/send/upload.ts`, `apps/kumanda/src/send/upload.test.ts`, `apps/kumanda/src/send/retry.ts` (new), `apps/kumanda/src/send/retry.test.ts` (new), `apps/kumanda/src/send/wakeLock.ts` (new), `apps/kumanda/src/send/prepare.ts`, `apps/kumanda/src/send/prepare.test.ts`, `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **Retryable failures:** only `failedNetwork` (XHR `error`/`timeout`/`abort` not caused by our own cancel, an HTTP status 0, 5xx except 507, and `requestUpload` `{kind:'error', code:'timeout'}`). `failedType` (410/415/422) and `serverFull` (507) are never retried.
  2. **`retry.ts`:** `export async function withRetry<T>(run: () => Promise<T>, env: RetryEnv, onWaiting: (waiting: boolean) => void): Promise<T>` where `RetryEnv = { sleep(ms: number): Promise<void>; online(): boolean; waitOnline(maxMs: number): Promise<boolean>; waitVisible(): Promise<void> }`. Attempts: 1 + up to 4 retries (5 in total). Before retry `n` (1-based) wait `[2000, 5000, 10000, 20000][n-1]` ms, but the wait ends early when the page becomes visible again (`Promise.race` of `sleep` and `waitVisible`). If `online()` is false before a retry, wait `waitOnline(120000)`; if it returns false, stop and throw the last error. `onWaiting(true)` when a wait starts, `onWaiting(false)` when the next attempt starts. Non-retryable errors are rethrown at once. The browser `RetryEnv` uses `setTimeout`, `navigator.onLine`, the `online` event and `document.visibilityState`/`visibilitychange`; every listener and timer is removed when its promise settles.
  3. **What is retried:** the whole `uploadFile(link, prepared, onProgress)` call (new `requestUpload`, then a new PUT with the same in-memory blob; a `dedup` answer on the retry is a success). The prepared blob is never re-read from the picker. Progress restarts from 0 on each attempt.
  4. **Status line:** while waiting `send.retrying` "Bağlantı koptu, yeniden deneniyor…"; during an attempt the existing `send.uploading(pct)`. After the last attempt fails, the existing `send.failedNetwork` text plus one button `send.retry` "Tekrar dene" under it (`tp-btn tp-btn--quiet`, height `var(--tp-touch-phone)`), which starts `withRetry` again with the same blob. The button disappears when another file is chosen or a send succeeds. Nothing else in the layout changes.
  5. **Screen stays awake while sending:** `wakeLock.ts` exports `keepAwake(): Promise<() => void>`: if `'wakeLock' in navigator`, `navigator.wakeLock.request('screen')`, and on `visibilitychange` to visible re-request it while the send is still running; return a release function. Any rejection or missing API resolves to a no-op release (never an error message, never a question). `Send.tsx` calls it when preparing starts and releases it when the phase becomes `opened`, an error is shown, or the component unmounts.
  6. **Data question threshold:** `needsDataConfirmation(size)` becomes `size > 50 * 1024 * 1024`. Strings unchanged.
- **Don't:** retry `failedType`/`serverFull`; store the blob in IndexedDB or `localStorage`; ask anything before a retry; show attempt counts; add a toast, dialog or new colours; change the server, the ticket protocol or the 90 MiB limit; use `navigator.permissions`.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: İnternet bir an kopsa da telefon dosyayı kendiliğinden yeniden gönderiyor; gönderim sürerken ekran kapanmıyor.`
- **Acceptance:** `retry.test.ts` (fake env, no real timers): `retries network failure with 2s 5s 10s 20s waits`, `stops after five attempts and throws last error`, `does not retry failedType or serverFull`, `visible page cuts the wait short`, `waits for online before retrying`, `gives up when offline for two minutes`, `reports waiting on and off`. `upload.test.ts`: `maps status 0 and 503 to failedNetwork`, `maps 507 to serverFull`. `prepare.test.ts`: `asks confirmation over 50 MiB only` (49 MiB false, 51 MiB true). Phone tests, typecheck, phone production build and full gate `Hepsi geçti.`. `[~] visual check pending (Claude)` for the retrying line and the "Tekrar dene" button at 320/390 px.
- **Evidence:** 2026-11-03: retry tests failed first with missing module, the 50 MiB boundary test failed on the old limit, then 27 targeted and 101 phone tests passed. Phone typecheck and production build passed. Full gate finished with `Hepsi geçti.` and `EXIT:0`. Only `failedNetwork` retries; prepared blob stays in memory. [~] 320/390 px visual review and physical phone/ETAP 23 field verification pending.

### Step 2.9 — Several files in one go [x]
- **Why:** User decision 2026-11-01 (same as 2.8): on social apps a teacher selects five photos at once. Today "Dosya gönder" and the Android Paylaş menu take one file only.
- **Read:** Step 2.5 (decisions 2, 5–7), Step 2.6, Step 2.8, `apps/kumanda/src/send/{Send.tsx,bag.ts,bag.test.ts,shareInbox.ts,shareInbox.test.ts}`, `apps/kumanda/src/sw.ts`, `apps/kumanda/public/manifest.webmanifest`, `internal/server/server.go` (the `/paylas` fallback route).
- **Files:** `apps/kumanda/src/send/Send.tsx`, `apps/kumanda/src/send/batch.ts` (new), `apps/kumanda/src/send/batch.test.ts` (new), `apps/kumanda/src/send/bag.ts`, `apps/kumanda/src/send/bag.test.ts`, `apps/kumanda/src/send/shareInbox.ts`, `apps/kumanda/src/send/shareInbox.test.ts`, `apps/kumanda/src/sw.ts`, `packages/theme/src/strings.ts`. The manifest does not change (`files` already accepts several).
- **Decisions (literal):**
  1. **Picker:** the "Dosya gönder" `<input>` gets `multiple`. "Fotoğraf çek" stays single. At most **10** files per pick, in the order the browser returns them; more than 10 → the first 10 are sent and the status line shows `send.batchLimit` "En fazla 10 dosya birlikte gönderilebilir; ilk 10 dosya gönderiliyor." for 4 s before the batch line takes over.
  2. **`batch.ts`:** a pure queue `{ items: {file, displayName, state: 'waiting'|'sending'|'sent'|'failed', materialId?, error?}[] }` with `next()`, `markSent(index, materialId)`, `markFailed(index, message)`, `firstSentId()`. Files are prepared **and** sent one at a time in order (never in parallel), each through the 2.8 `withRetry` flow. A file that fails `prepare` (`unsupported`, `tooLarge`) or ends in a non-retryable upload error is marked `failed` and the batch continues with the next file. The data question is asked **at most once per batch**: first prepare every file in order (status `send.preparing`), then, before any upload, if the sum of prepared sizes > 50 MiB ask `send.dataConfirm(mb)` with `mb` = `dataMegabytes(sum)`; "Vazgeç" cancels the whole batch. A single file keeps the 2.8 rule (the same 50 MiB check on its own size).
  3. **Status line during a batch (n ≥ 2):** `send.batchUploading(i, n, pct)` "{i}/{n} gönderiliyor… %{pct}"; while waiting for a retry `send.retrying`. A single file keeps the 2.5/2.8 texts unchanged.
  4. **Board order:** each upload opens on the board when it arrives (existing behaviour, no contract change). When every item is `sent` or `failed` and at least two were sent, the phone sends `content.open {materialId: firstSentId(), media}` once, so the board ends on the **first** file. Then the status line shows `send.batchDone(sent, n)` "{sent}/{n} dosya tahtaya gönderildi" (all sent: `send.opened` behaviour with the tick for 3 s instead). If any failed, one extra line `send.batchFailed(names)` "Gönderilemeyenler: {names}" (names joined with ", ", phone-only file names) stays until the next send.
  5. **Moving through the batch:** while the board shows a material of the latest batch with ≥ 2 sent items, the content controls get a row above the existing controls: `onceki` button (`content.prevFile` "Önceki dosya"), the text `content.fileOf(i, n)` "{i}/{n}", `sonraki` button (`content.nextFile` "Sonraki dosya"). They send `content.open` for the neighbouring sent item (no wrap-around; disabled at the ends) with the 2.5 Bag `invalid_state` → re-upload behaviour. The row disappears when the board shows something outside the batch.
  6. **Bag:** every sent item of a batch is added (Bag limit 10 unchanged; oldest drop out first).
  7. **Android Paylaş with several files:** `sw.ts` reads `form.getAll('dosya')` (keep the first 10 non-empty `File`s) and stores them in the inbox record as `files: {blob, name}[]`; `takeShared()` returns `{ kind: 'files', files: File[] }` (one file → array of one; the old single `file` field is still read for records written before this release). The 2.6 confirmation sheet shows the first file's icon and name plus `share.moreFiles(k)` "ve {k} dosya daha" when k ≥ 1, and "Gönder" starts the batch flow. The server `/paylas` fallback route is unchanged.
- **Don't:** upload in parallel; add a contract field, a board change or a new intent; send file names anywhere; open a per-file confirmation; add colours, fonts, shadows or motion (Claude styles it in `[C] 2.9v`).
- **Split (AGENTS.md point 8):** the agent builds behaviour, strings, plain markup with existing classes and tests; Claude adds the look in `[C] 2.9v`.
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Telefondan aynı anda 10 dosyaya kadar seçip tahtaya gönderebiliyor, tahtada dosyalar arasında telefonla geçebiliyorsun.`
- **Acceptance:** `batch.test.ts`: `sends files one by one in order`, `skips a failed file and continues`, `asks the data question once for the summed size`, `cancel stops the whole batch`, `ends on the first sent file`, `limits to ten files`. `shareInbox.test.ts`: `returns several shared files`, `reads a legacy single-file record`. `bag.test.ts`: `adds every batch item`. Phone tests, typecheck, phone production build, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.
- **Evidence:** 2026-11-03 2.9: red before the missing queue and new Share/Bag behavior, then 20 targeted and 110 phone tests passed. Phone typecheck and production build passed; full gate ended `Hepsi geçti.` and `EXIT:0`. Batch state is kept across tabs by minimal App wiring; the existing Share Worker and SendPanel fixture assertions were updated. [~] 320/390 px look review and physical Android/iPhone/ETAP 23 checks pending (Claude).

### Step 2.10 — Send what you copied [x]
- **Why:** User decision 2026-11-01: the iPhone lets no web page into its Paylaş menu, and the user wants an iPhone path with nothing to set up. Every iPhone app (WhatsApp, Mail, Notes, Safari) can **Kopyala** a photo or a link, and Android apps can copy links. One touch on the phone page then sends it. Reading the clipboard after a tap needs no setting: Safari shows its own small "Yapıştır" bubble; Chrome may ask once, which is the browser's own question.
- **Read:** Step 2.5, 2.7 (`LinkSheet`), 2.8, 2.9, `apps/kumanda/src/send/{Send.tsx,LinkSheet.tsx,linkInput.ts,shareInbox.ts}`.
- **Files:** `apps/kumanda/src/send/clipboard.ts` (new), `apps/kumanda/src/send/clipboard.test.ts` (new), `apps/kumanda/src/send/PasteSheet.tsx` (new), `apps/kumanda/src/send/Send.tsx`, `packages/theme/src/strings.ts`.
- **Decisions (literal):**
  1. **Button:** a third quiet button in the Live tab row with "Web adresi gönder" and "Fotoğraf çek": icon `gonder`, `send.paste` "Kopyaladığını gönder". Shown only when `navigator.clipboard` exists **or** the page can receive a `paste` event (always true in browsers) — i.e. always shown; no feature is shown disabled.
  2. **`clipboard.ts`:** `export async function readCopied(): Promise<Copied>` with `Copied = { kind: 'files'; files: File[] } | { kind: 'link'; url: string } | { kind: 'empty' } | { kind: 'blocked' }`. Called directly inside the button's click handler (user gesture). Order: if `navigator.clipboard?.read` exists, call it; for each item take the first type in `['image/png','image/jpeg','image/webp','image/gif']` it offers → `File` named `send.photoName(time)` + extension; collect up to 10. No image → read `text/plain` from the same items (or `navigator.clipboard.readText()` when `read` is missing) and run the 2.6 `firstHttpUrl` (move it from `shareInbox.ts` to `linkInput.ts` and export it; `shareInbox.ts` imports it). A `NotAllowedError`/`SecurityError` or any other rejection → `{kind:'blocked'}`. Nothing usable → `{kind:'empty'}`.
  3. **Results:** `files` → the 2.9 batch flow (one file = the 2.5/2.8 single flow). `link` → the 2.7 `LinkSheet` opens with the address filled in. `empty` → status line `send.pasteEmpty` "Kopyalanmış bir resim ya da bağlantı bulunamadı." for 4 s. `blocked` → open `PasteSheet`.
  4. **`PasteSheet.tsx` (fallback, no instruction text about settings):** the existing bottom-sheet pattern of `LinkSheet` with title `send.pasteTitle` "Kopyaladığını buraya yapıştır" and one large focused paste field (`contenteditable` div, `aria-label` = the title, min height 120 px). Its `paste` event reads `event.clipboardData.files` (images, up to 10) and `getData('text/plain')` with the same rules as decision 2 and closes the sheet; anything typed is ignored; `send.cancel` "Vazgeç" closes it.
  5. **Privacy:** the clipboard is read only on that button's tap or a paste into the sheet; never on load, focus or visibility change; never stored.
- **Don't:** read the clipboard without a tap; call `navigator.permissions`; show any text that tells the teacher to change a setting, allow something or install something; add colours, fonts, shadows or motion (Claude styles it in `[C] 2.9v`).
- **Release note (Turkish, copy literally into the commit, AGENTS.md §8):** `Sürüm notu: Başka bir uygulamada kopyaladığın fotoğrafı ya da bağlantıyı «Kopyaladığını gönder» ile tek dokunuşta tahtaya gönderebiliyorsun; iPhone'da da çalışıyor.`
- **Acceptance:** `clipboard.test.ts` (fake `navigator.clipboard`): `reads copied images as files`, `prefers images over text`, `finds a link in copied text`, `falls back to readText`, `empty clipboard`, `permission rejection is blocked`, `limits to ten images`. `linkInput.test.ts`: `firstHttpUrl finds the first valid address`. Existing `shareInbox.test.ts` still green. Phone tests, typecheck, phone production build, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.
- **Evidence:** 2026-11-03: missing clipboard and URL helpers failed red before implementation; 23 focused and 120 phone tests passed green. Phone typecheck, production build and full gate finished `Hepsi geçti.` / `EXIT:0`; [~] visual and real iPhone/Android/ETAP 23 verification remains pending.

### Step 2.9v — (Claude) Look of batch, retry and paste
- **Why:** the look of 2.8–2.10 belongs to Claude (AGENTS.md point 8). Claude styles the "Tekrar dene" button, the batch status lines, the file navigator row, the "ve {k} dosya daha" line, the third quiet button and `PasteSheet` within `docs/DESIGN.md` §7.3, and checks them at 320/390 px and with reduced motion.

## Remote board lab (ADR 0014, user decision 2026-11-01)

**Goal:** while developing, test on any board that is switched on right now — from home, through the MEB network — and get screenshots and feedback, so nobody has to drive to the school to try something. The lab rides the board's existing signed long-poll; the board opens no port and runs no free-form command. User decisions (2026-11-01): **nothing is shown on the board**; screen-changing tests may run **at any time**, also while a teacher's phone controls the board; screenshots on demand plus **live view** (a frame every 3 s, off after at most 10 minutes); screenshots kept **24 h**, results and logs **30 days**.

**Order:** 1.31 server → 1.32 daemon → 1.33 shell (screen capture) → 1.34 `tp-lab` CLI and scenarios → 1.35 lab page (plain) → `[C] 1.35v` look (Claude). Each card is shippable on its own; a command a board does not understand yet ends as `expired`.

**Shared contract (all cards use exactly this):**
- **Lab command ids** match `^[A-Za-z0-9_-]{22}$` (16 random bytes, base64url, like `materialId`).
- **Kinds and args** (anything else → 400 `{"error":"bad_request"}`):
  | kind | args | runs in | result `data` |
  |---|---|---|---|
  | `shot` | `{}` | shell | `{"width","height","bytes"}` + full JPEG |
  | `live` | `{"seconds": 0…600}` (0 stops) | daemon schedules, shell captures | `{"until": <unix s>}` |
  | `info` | `{}` | daemon (+ shell fields) | see 1.32 |
  | `logs` | `{"lines": 1…500}` | daemon | `{"lines":[{"t","src","level","msg"}]}` |
  | `selftest` | `{}` | daemon | `{"started": true}` (the report itself arrives through 1.19) |
  | `press` | `{"target": <LAB_TARGETS>}` | shell (webview) | `{}` |
  | `reload` | `{}` | shell | `{}` |
  | `intent` | `{"type", "args"}` | normal queued-intent path (runs as a controller intent) | the board's `ack` (`ok`, `code`) |
- **`LAB_TARGETS`** (the only elements `press` may click; each carries `data-lab="<target>"` in the stage or handle webview): `handle.open`, `handle.attention`, `handle.timer`, `handle.qr`, `handle.forget`, `handle.close`, `approval.accept`, `approval.reject`, `qr.close`, `content.close`, `confirm.yes`, `confirm.no`.
- **`intent` types allowed from the lab:** exactly the controller intents in `packages/protocol/src/intents.ts` (`INTENT_TYPES` minus the board-only, system-only and daemon-only types the reducer already rejects for origin `controller`); never `approval.decide`, `system.*` or board-only intents.
- **Sizes:** full shot JPEG quality 85, width capped at 1920 (aspect kept), ≤ 4 MiB; live frame quality 60, width 960, ≤ 200 KiB; result body ≤ 64 KiB; a log message ≤ 500 characters.

### Step 1.31 — Lab server: admin API, command queue on the poll, results and shots [x]
- **Why:** ADR 0014 items 1, 3, 4, 6. The server is the only place both sides reach.
- **Read:** ADR 0014, the shared contract above, `internal/server/{server.go,poll.go,queue.go,hub.go,report.go,spool.go,boardauth.go,controller.go}`, `internal/protocol/board.go`, `internal/config/config.go`, `internal/server/store/migrations/`, 2.2 (upload spool and `system.incoming`), D54 (poll fields only with `clock=1`).
- **Files:** `internal/server/lab.go` (new), `internal/server/lab_api.go` (new), `internal/server/lab_store.go` (new), `internal/server/lab_test.go` (new), `internal/server/lab_api_test.go` (new), `internal/server/store/migrations/0004_lab.sql` (new), `internal/server/server.go`, `internal/server/poll.go`, `internal/server/queue.go`, `internal/server/hub.go`, `internal/server/controller.go`, `internal/server/boardauth.go`, `internal/server/boardauth_test.go`, `internal/protocol/board.go`, `internal/config/config.go`, `internal/config/config_test.go`, `docs/PROTOCOL.md`, `docs/SECURITY.md`, `infra/vps/README.md`, `infra/vps/server.env.example`.
- **Decisions (literal):**
  1. **Config:** `TP_LAB_TOKEN` (`LabToken`). Empty → every `/v1/lab/*` route answers 404 and the poll never carries `lab`. Non-empty but shorter than 43 characters → the server refuses to start with `lab token too short`. The token is never logged.
  2. **Auth (`lab_api.go`):** header `Authorization: Bearer <token>`, compared with `crypto/subtle.ConstantTimeCompare` on the SHA-256 of both sides. Wrong/missing → 401 `{"error":"unauthorized"}`; more than 10 failures from one client IP (the existing Cloudflare IP helper) within 60 s → 429 for the rest of that minute. Every authorised call logs `s.log.Info("field lab", "op", <route name>, "board", <8 chars or "">, "kind", <kind or "">)`.
  3. **Migration `0004_lab.sql`:** `lab_commands(id TEXT PRIMARY KEY, board_id TEXT NOT NULL REFERENCES boards(id), kind TEXT NOT NULL, args TEXT NOT NULL, created_at INTEGER NOT NULL, delivered_at INTEGER, attempts INTEGER NOT NULL DEFAULT 0, done_at INTEGER, ok INTEGER, error TEXT, data TEXT)` + index `(board_id, done_at)`.
  4. **Admin routes:**
     - `GET /v1/lab/boards` → `[{"board","short","name","version","lastSeenAt","online","controlled","selftest":{"version","at","failed":[…]}|null}]`, newest `lastSeenAt` first. `online` uses the existing controller rule (`controllerBoardOnline`), `controlled` = an open lease, `selftest` from the newest `board_reports` row.
     - `POST /v1/lab/boards/{board}/commands` body `{"kind","args"}` (≤ 8 KiB) → validates per the shared contract → 202 `{"id"}`. `intent`: builds exactly the envelope a phone intent produces (`kind:"intent"`, `id` = the command id, `baseRev` = the board's last published `rev` or 0, `type`, `args`), enqueues it with `s.Enqueue` (the board derives the origin from the type as for every queued intent, so it runs as a controller intent; the server enforces the lease only for phones, never for the lab) and stores the command row as delivered. All other kinds: stored, then `s.hub.notify(board)`.
     - `GET /v1/lab/commands/{id}?wait=<0…30>` → `{"id","board","kind","status","ok","error","data","shot"}`; `status` ∈ `queued|delivered|done|failed|expired`; with `wait > 0` the call blocks until the command is done/failed/expired or the wait ends. `shot` = `/v1/lab/shots/<id>` when a full shot exists.
     - `GET /v1/lab/shots/{id}` → `image/jpeg`, `Cache-Control: no-store`; 404 after deletion.
     - `GET /v1/lab/boards/{board}/live` → newest live frame, header `X-TP-Shot-At: <unix ms>`; 404 when none in the last 30 s.
     - `GET /v1/lab/boards/{board}/state` → the newest `state` the board published (keep the last state envelope per board in memory where `eventSink` receives board envelopes; 404 if none since start).
     - `POST /v1/lab/boards/{board}/material?ext=<2.1 extension>` raw body ≤ 90 MiB → exactly the 2.2 phone path after the upload (sniff, de-duplication, spool, `system.incoming` enqueue) → 201 `{"materialId"}`. The board opens it on arrival like a phone upload.
  5. **Delivery on the poll:** when the poll query has `lab=1` (sent only by daemons of 1.32 and later), `PollResponse` gains `` Lab []json.RawMessage `json:"lab,omitempty"` `` with the board's undelivered or due-for-resend commands (non-`intent`), each `{"id","kind","args","at"}`, oldest first, at most 8. A command is resent if it has no result 120 s after delivery, at most 3 deliveries; then `expired`. A queued command older than 10 minutes that was never delivered → `expired`. A new command wakes a held poll through `s.hub.notify`.
  6a. **Body limit for signed routes (P-27, decided 2026-11-01):** `withBoardAuth(next)` becomes `withBoardAuthLimit(64*1024, next)`; add `func (s *Server) withBoardAuthLimit(limit int64, next http.Handler) http.Handler` whose only difference is `requestBody(w, r, limit)`. Every existing route keeps 64 KiB. Only `POST /v1/board/lab/shot` uses `withBoardAuthLimit(4<<20, …)`; the handler then enforces 200 KiB for `part=live`. The board-id lookup still happens **before** the body is read (unknown board → 401 without reading), and signature, skew and replay checks are unchanged.
  6. **Board → server (both signed, D6-signed responses; `lab/result` with `withBoardAuth`):** `POST /v1/board/lab/result` body `{"id","ok","error","data"}` (≤ 64 KiB; `error` `^[a-z_]{1,32}$`; unknown id or another board's id → 404) → 204; stores `done_at`, `ok`, `error`, `data`. `POST /v1/board/lab/shot?id=<id>&part=full|live` body JPEG (must start with `FF D8 FF`; full ≤ 4 MiB, live ≤ 200 KiB; else 413/415) → 204. Full → `<dir(DBPath)>/lab/<board>/<id>.jpg` (0600, atomic). Live → overwrites `<dir(DBPath)>/lab/<board>/live.jpg` and remembers its time.
  7. **Acks of lab intents:** when a board `ack` arrives whose id is a lab command id, mark that command done with `ok` and `code` (as `error` when not ok) and do not route it to a phone.
  8. **Retention:** an hourly loop (and once at start) deletes shot files older than 24 h and `lab_commands` rows older than 30 days.
  9. `infra/vps/README.md` section "Uzaktan laboratuvar": the variable, how to rotate it (write a new value, restart the service), and that the same value lives only in `%USERPROFILE%\.tahtapilot\lab-token.txt` on the developer's PC. `server.env.example` gets `TP_LAB_TOKEN=` (empty).
- **Don't:** run shell commands or arbitrary code for a lab request; accept lab routes without the token; log the token, shot contents or materials; keep shots longer than 24 h; send lab data to GitHub or anywhere else; touch the phone lease or kick a phone.
- **Release note:** none (`Küçük düzeltmeler ve iyileştirmeler.`).
- **Acceptance:** `lab_api_test.go`: `TestLabDisabledWithoutToken` (404), `TestLabRejectsWrongToken` (401, then 429 after 10), `TestLabBoardsList`, `TestLabCommandValidation` (each bad kind/arg → 400; unknown target → 400), `TestLabIntentEnqueuedLikePhoneIntent`, `TestLabMaterialUsesSpool`, `TestLabWaitReturnsWhenDone`. `lab_test.go`: `TestPollCarriesLabOnlyWithLabParam`, `TestLabCommandWakesHeldPoll`, `TestLabResendAndExpire` (fake clock), `TestLabResultFromOtherBoardIs404`, `TestLabShotLimitsAndMagic` (3 MiB full accepted, 4 MiB + 1 → 413, 201 KiB live → 413), `TestShotRouteUnknownBoardNotRead` (unknown board id → 401 before the body is read), `TestOtherSignedRoutesKeep64KiB`, `TestLabLiveKeepsNewest`, `TestLabAckOfLabIntentNotRoutedToPhone`, `TestLabRetentionDeletesOldShots`. `go test -race ./internal/server/`, Linux vet, full gate `Hepsi geçti.`.

- **Evidence:** 2026-11-01 1.31 (Claude, P-29): 20 new tests, server/config race, Linux vet, full gate `Hepsi geçti.`.

### Step 1.32 — Lab on the board daemon: commands, info, logs, live schedule, upload
- **Why:** ADR 0014 items 1–3. The daemon receives lab commands on the poll, answers the ones it can itself and hands screen work to the shell.
- **Read:** ADR 0014, shared contract, 1.31, `internal/board/{transport.go,daemon.go,ipc.go,selftest.go,report.go,status.go}`, D54 (`OnSelftest`).
- **Files:** `internal/board/lab.go` (new), `internal/board/lab_test.go` (new), `internal/board/logring.go` (new), `internal/board/logring_test.go` (new), `internal/board/transport.go`, `internal/board/daemon.go`, `internal/board/ipc.go`, `internal/board/ipc_test.go`, `cmd/tahtapilotd/main.go`, `docs/PROTOCOL.md` (IPC frames), `internal/board/lab_linux.go` (new), `internal/board/lab_other.go` (new) (P-31).
- **Disk space (P-31, literal):** `lab_linux.go` starts with `//go:build linux`, then `package board` and `import "syscall"`, and holds only
  ```go
  // diskFreeMB reports the space an unprivileged user can still write under path, in MiB.
  func diskFreeMB(path string) (int64, bool) {
  	var st syscall.Statfs_t
  	if err := syscall.Statfs(path, &st); err != nil {
  		return 0, false
  	}
  	return int64(st.Bavail) * int64(st.Bsize) / (1 << 20), true
  }
  ```
  `lab_other.go` starts with `//go:build !linux`, then `package board`, and holds `func diskFreeMB(string) (int64, bool) { return 0, false }`. `lab.go` calls `diskFreeMB("/")` and sets `diskFreeMB` only when the second value is true (otherwise the field is left empty like every other unsupported field). No other platform-specific file is added.
- **Decisions (literal):**
  1. **Poll:** the daemon adds `&lab=1` to its poll query. `LongPoll.OnLab func([]json.RawMessage)` is called after a verified 200 with a non-empty `lab`. Unknown kinds are answered `ok:false, error:"unknown_kind"`.
  2. **`logring.go`:** an `slog.Handler` wrapper that tees every daemon record into a ring of the last 1000 entries `{t (unix ms), src:"daemon", level, msg + key=value pairs}` truncated to 500 characters; shell console lines (item 5) go into the same ring with `src:"shell"`. `logs` returns the newest `lines` entries, oldest first.
  3. **`info`:** `{"version","commit","uptimeS","os"}` (`commit` from `selftestBuildPath` = `/usr/share/tahtapilot/build.json`, P-32: read once at the first `info` request with at most 4 KiB, parse only the `commit` field, cache it for the daemon's life; missing, larger than 4 KiB or invalid JSON → `""`, no retry; `PRETTY_NAME` from `/etc/os-release`), `"memTotalMB","memAvailableMB"` (`/proc/meminfo`), `"diskFreeMB"` (statfs `/`), `"load1"` (`/proc/loadavg`), `"endpoint"` (`"main"` or `"fallback"`, the endpoint of the last good poll), `"lastPollMs"` (duration of the last good poll round trip), `"shellConnected"`, `"shellVersion"`, `"screen"` (`"<w>x<h>"` from the shell's last `hello` if it reports one, else `""`), `"office"` (first line of `soffice --version` with a 10 s limit, cached for the daemon's life, `""` on error), `"controlled"` (owner flag). Non-Linux builds fill what they can and leave the rest empty (tests run on Windows).
  4. **`selftest`:** triggers the D54 "run again ignoring the version marker" path; answers `{"started":true}` at once.
  5. **Shell work (`shot`, `press`, `reload`, live frames):** IPC frame to the shell `{"t":"lab","id","kind","args"}` (`kind` ∈ `shot|frame|press|reload`; `frame` is a live frame). The shell answers with chunks `{"t":"lab-shot","id","seq","last","b64"}` (each `b64` ≤ 48 KiB, `seq` from 0) and/or `{"t":"lab-result","id","ok","error","data"}`, and at any time `{"t":"lab-console","level","msg"}` (1.33). The daemon reassembles chunks per id (≤ 4 MiB for `shot`, ≤ 200 KiB for `frame`; anything larger or a gap in `seq` → `ok:false,error:"bad_shot"`), uploads with `POST /v1/board/lab/shot` (`part=full` or `live`) and then posts the result (for `shot`: `{"width","height","bytes"}` from the shell's result). No shell connected → `ok:false, error:"shell_offline"`. No answer within 20 s → `ok:false, error:"shell_timeout"`.
  6. **`live`:** `seconds > 0` sets `until = now + min(seconds, 600)` and answers `{"until"}`; while `now < until` the daemon asks the shell for a `frame` every 3 s (never two outstanding) and uploads each as `part=live`; `seconds = 0` clears `until`. A failed frame is skipped, not retried.
  7. **Results:** `POST /v1/board/lab/result` with the shared signed-request helper; up to 3 attempts with `PollRetryDelay`; results never block the poll loop (own goroutine, one at a time per id). The daemon remembers the last 64 handled ids and answers a resent id again without running it twice.
  8. **IPC limits unchanged:** frames stay ≤ `MaxFrameBytes` (64 KiB); `lab-console` frames over 20 per second are dropped.
- **Don't:** execute anything outside the fixed kinds; read files other than the ones named in item 3 (including `build.json`, P-32); keep shots on disk; change the self-test, the update path or the transport retry logic.
- **Release note:** none.
- **Acceptance:** `lab_test.go` (fake shell over the real IPC, fake server): `TestLabInfoFields` (the lab gets the build path as a field set from `selftestBuildPath` in `daemon.go`, tests point it at a temp file: `{"version":"0.176","commit":"abc123"}` → `commit` `"abc123"`; missing file → `""`; a 5 KiB file → `""`), `TestLabLogsReturnsNewest`, `TestLabShotReassemblesAndUploads`, `TestLabShotRejectsGapAndOversize`, `TestLabShellOfflineAndTimeout`, `TestLabLiveSchedulesEveryThreeSeconds` (fake clock), `TestLabLiveStopsAtZeroAndAtUntil`, `TestLabResentIdRunsOnce`, `TestLabUnknownKind`, `TestLabSelftestStarts`. `logring_test.go`: `keeps 1000`, `truncates 500`. `go test -race ./internal/board/`, Linux vet, full gate `Hepsi geçti.`.
- **Kanıt:** Required log-ring and lab tests were red before implementation and green afterward. Real IPC fake-shell and signed fake-server tests covered uploads, rejection, live cadence, deduplication and poll authentication. Board race tests, Linux vet, and the full gate passed (`Hepsi geçti.`, `EXIT:0`); physical ETAP 23 verification remains `[~]` for Claude.

### Step 1.33 — Lab in the shell: full-screen capture, press, reload, console
- **Why:** ADR 0014 item 2. Only the shell runs in the teacher's X11 session, so only it can see the whole screen (TahtaPilot, the browser a link opened, any other window).
- **Read:** ADR 0014, shared contract, 1.32 item 5, `apps/sahne/src-tauri/src/{main.rs,ipc.rs}`, `apps/sahne/src/{bridge.ts,ipcLink.ts,StageWindow.tsx,HandleWindow.tsx,ApprovalCard.tsx,QrCard.tsx}`, `apps/sahne/src/content/ContentStage.tsx`.
- **Files:** `apps/sahne/src-tauri/Cargo.toml`, `apps/sahne/src-tauri/Cargo.lock`, `apps/sahne/src-tauri/src/lab.rs` (new), `apps/sahne/src-tauri/src/ipc.rs`, `apps/sahne/src-tauri/src/main.rs`, `apps/sahne/src/lab.ts` (new), `apps/sahne/src/lab.test.ts` (new), `apps/sahne/src/main.tsx`, `apps/sahne/src/HandleWindow.tsx`, `apps/sahne/src/ApprovalCard.tsx`, `apps/sahne/src/QrCard.tsx`, `apps/sahne/src/content/ContentStage.tsx`. (Claude already added the two crates to AGENTS.md §3; do not edit AGENTS.md.)
- **Decisions (literal):**
  1. **Crates (ADR 0014, AGENTS.md §3):** `x11rb` and `jpeg-encoder`, each the newest stable release on crates.io at implementation time, pinned exactly (`= "x.y.z"`), default features off except what GetImage and encoding need; record both versions and their docs.rs pages in the evidence file. No other crate.
  2. **Capture (`lab.rs`):** connect with `x11rb::connect(None)` (the session's `DISPLAY`), take the first screen's root window, `get_image(ImageFormat::Z_PIXMAP, root, 0, 0, width, height, !0)`, require 24/32-bit TrueColor (else error `unsupported_visual`), convert BGRX to RGB, scale down by box filter to the target width (full: ≤ 1920; frame: 960), encode JPEG (full quality 85, frame 60). Run on a blocking thread; at most one capture at a time (a second request while busy → `busy`). Errors map to `capture_failed` with no more detail than the X error name.
  3. **IPC:** on `{"t":"lab","kind":"shot"|"frame"}` capture, send `lab-shot` chunks (48 KiB of base64 each, standard alphabet, `seq` from 0, `last` on the final one), then `lab-result` `{"ok":true,"data":{"width","height","bytes"}}`. `press` and `reload` are forwarded to the stage webview as the Tauri event `lab-press` `{id,target}` / `lab-reload` `{id}`; the webview answers through a Tauri command `lab_result(id, ok, error)` that the shell turns into `lab-result`. A `reload` result is sent before reloading.
  4. **`lab.ts` (stage and handle windows):** listens to `lab-press`: finds the first element `[data-lab="<target>"]` that is connected and visible (`offsetParent !== null` or `position: fixed`), calls `.click()` → `ok`; none → `ok:false, error:"not_found"`; target not in `LAB_TARGETS` → `ok:false, error:"bad_target"`. `lab-reload` → result, then `location.reload()`. Console forwarding: `window.addEventListener('error')`, `unhandledrejection` and a wrapper around `console.error`/`console.warn` (call the original first) send `lab-console` `{level:"error"|"warn", msg}` (message + first stack line, ≤ 500 characters) through a Tauri command; at most 20 per second per window.
  5. **`data-lab` attributes:** add exactly these, nothing else changes in those components: handle button → `handle.open`; arc items Dikkat/Sayaç/Telefonla bağlan/Telefonları unut/Kapat → `handle.attention`, `handle.timer`, `handle.qr`, `handle.forget`, `handle.close`; confirmation yes/no buttons → `confirm.yes`, `confirm.no`; approval buttons → `approval.accept`, `approval.reject`; QR close button → `qr.close`; content close button (if the board shows one) → `content.close`.
  6. Nothing is shown on the board for any lab action (user decision 2026-11-01).
- **Don't:** show a badge or any visible change; capture from the daemon; save shots to disk; add crates beyond the two; let `press` reach elements outside TahtaPilot's own webviews; change component looks.
- **Release note:** none.
- **Acceptance:** Rust unit tests in `lab.rs`: `bgrx_to_rgb`, `box_scale_keeps_aspect`, `chunks_are_48k_and_ordered` (pure functions; X11 itself is not unit-tested). `lab.test.ts`: `press clicks visible target`, `press not_found`, `press bad_target`, `console forwarding rate limit`. `cargo check` both configurations, sahne tests, typecheck, full gate `Hepsi geçti.`. `[~]` real ETAP 23 capture → User queue line (Claude verifies with `tp-lab shot` after release).
- **Evidence:** 2026-11-02 1.33 — Rust acceptance 3/3, all Rust unit tests 9/9, four lab.ts acceptance tests passed; normal and field-tests Cargo checks, TypeScript, Vitest and the full Go-race quality gate passed with `Hepsi geçti.`. X11 root capture needs field verification on a physical ETAP 23 after release `[~]`.

### Step 1.34 — `tp-lab`: the developer's command-line lab and ready scenarios
- **Why:** ADR 0014 item 5b. One command on the developer's PC (also used by Claude while developing) gives a screenshot, info, logs or a full scenario with a report.
- **Read:** ADR 0014, shared contract, 1.31 routes.
- **Files:** `cmd/tp-lab/main.go` (new), `cmd/tp-lab/run.go` (new), `cmd/tp-lab/main_test.go` (new), `cmd/tp-lab/run_test.go` (new), `tools/lab/scenarios/smoke.json` (new), `tools/lab/scenarios/handle.json` (new), `tools/lab/scenarios/content.json` (new), `tools/lab/README.md` (new).
- **Decisions (literal):**
  1. **Config:** base URL `TP_LAB_URL` or `https://tahtapilot.taylansoylu.tech`; token `TP_LAB_TOKEN` or the trimmed content of `%USERPROFILE%\.tahtapilot\lab-token.txt` (`os.UserHomeDir()`/.tahtapilot/lab-token.txt on every OS). Missing token → exit 2 with `lab token not found`. The token is never printed.
  2. **Board choice:** `--board <full id or 8-char prefix>`; without it the newest online board; none online → exit 3 `no board online`.
  3. **Commands** (stdout is plain text, one result per line; `--json` prints the raw JSON): `boards`, `info`, `logs [--lines 200]`, `state`, `selftest`, `reload`, `press <target>`, `intent <type> [<args json>]`, `send <file>` (uses `/material`, extension from the file name), `shot [-o <file>]` (default `shots/<board8>-<yyyyMMdd-HHmmss>.jpg`), `live [--seconds 60] [-o <dir>]` (starts live, saves each new frame every 3 s as `NNN.jpg` until the time ends, then sends `seconds:0`). Commands that create a lab command wait with `?wait=30` up to 90 s in total; `expired`/`failed` → exit 1 with the error code.
  4. **Scenarios (`run <file.json> [-o <dir>]`):** JSON `{"name","steps":[…]}`; step kinds: `{"do":"info"}`, `{"do":"shot","name"}`, `{"do":"press","target"}`, `{"do":"intent","type","args"}`, `{"do":"send","file"}` (path relative to the repository root), `{"do":"wait","ms"}` (≤ 60000), `{"do":"until","path","equals","timeoutMs"}` (polls `/state` every 500 ms; `path` is a dot path like `scene.kind` into the returned board state document (D87); a 404 `no_state` counts as "not yet" until the timeout), `{"do":"expect","path","equals"}` (a 404 `no_state` fails the step with `no_state`), `{"do":"selftest"}`, `{"do":"logs","lines"}`. Default output dir `var/lab/<yyyyMMdd-HHmmss>-<name>/`. Each shot is saved as `NN-<name>.jpg`. At the end write `report.md` in Turkish: title `# Laboratuvar: <name>`, board short id, version from `info`, start time (TRT), a table `| # | Adım | Sonuç | Süre |` (`geçti`/`kaldı` + error), the shot file names, and on failure the last 50 log lines. Exit 0 only when every step passed; the run stops at the first failed step but still writes the report.
  5. **Scenario files:** `smoke.json`: info → shot `bos` → intent `attention.show` `{}` → until `scene.kind` = `attention` → shot `dikkat` → intent `attention.hide` → intent `timer.start` `{"durationMs":60000}` → wait 2500 → shot `sayac` → intent `timer.clear` → logs 100. `handle.json`: press `handle.open` → wait 800 → shot `menu` → press `handle.qr` → wait 1500 → shot `qr` → press `qr.close` → wait 800 → shot `kapali`. `content.json`: send `tools/etap-spike/fixtures/content/ornek.docx` → until `scene.kind` = `content` (timeout 90000) → shot `word` → intent `content.page` `{"delta":1}` → wait 1500 → shot `sayfa-2` → send `tools/etap-spike/fixtures/content/ornek-h264.mp4` → until `scene.kind` = `content` (60000) → wait 2000 → shot `video` → intent `content.close`.
  6. `tools/lab/README.md` (Turkish, for the developer): what the lab is, where the token file lives, the commands with one example each, how to read `report.md`.
- **Don't:** add Go dependencies; print or log the token; write outside the output directory; retry a failed scenario step.
- **Release note:** none (tool only; makes no release, D64).
- **Acceptance:** `main_test.go` (fake lab server with `httptest`): `TestTokenFromFile`, `TestTokenMissingExit2`, `TestPicksNewestOnlineBoard`, `TestShotSavesJpeg`, `TestExpiredExit1`. `run_test.go`: `TestScenarioPassWritesReport`, `TestScenarioStopsAtFirstFailure`, `TestUntilTimesOut`, `TestReportTableTurkish`. `go test ./cmd/tp-lab/`, Linux vet, full gate `Hepsi geçti.`.
- **Evidence:** 2026-11-02 1.34 — The nine named acceptance tests and one extra no-online-board check passed (10/10). The new CLI supports the token file, board selection, all lab commands and Turkish scenario reports; three prescribed scenarios and developer README are included. `go test -race ./cmd/tp-lab/`, Linux `go vet ./cmd/tp-lab/`, and the full gate passed with `Hepsi geçti.`.

### Step 1.35 — Lab page in the browser (plain) [x]
- **Why:** ADR 0014 item 5a. A page the developer opens on any computer or phone to see boards, watch the screen and press the same buttons as `tp-lab`.
- **Read:** ADR 0014, shared contract, 1.31 routes, `apps/kumanda/vite.config.ts`, `internal/server/server.go` (web assets), the CI web tarball step.
- **Files:** `apps/kumanda/lab.html` (new), `apps/kumanda/src/lab/main.tsx` (new), `apps/kumanda/src/lab/LabApp.tsx` (new), `apps/kumanda/src/lab/labApi.ts` (new), `apps/kumanda/src/lab/labApi.test.ts` (new), `apps/kumanda/src/lab/lab.css` (new, empty except a comment: Claude styles it in 1.35v), `apps/kumanda/vite.config.ts` (third input `lab`), `internal/server/server.go` (`GET /lab` and `GET /lab/` serve `lab.html` with `Cache-Control: no-cache`; never through the phone SPA fallback), `internal/server/server_test.go`, `packages/theme/src/strings.ts` (`lab` group).
- **Decisions (literal):**
  1. **Token:** first visit shows one field `lab.tokenLabel` "Laboratuvar anahtarı" + button `lab.tokenSave` "Kaydet"; the token is kept in `localStorage['tp.labToken']` on that device only and sent as the Bearer header. 401 → the token is cleared and the field returns with `lab.tokenWrong` "Anahtar geçersiz.". Button `lab.signOut` "Bu cihazdan çıkar" clears it.
  2. **Layout (plain markup, class names fixed for Claude):** `.lab` root; left `.lab-boards` list (from `/v1/lab/boards`, refreshed every 10 s): per board `.lab-board` with name, short id, version, `lab.online` "Çevrimiçi" / `lab.offline` "Çevrimdışı", `lab.controlled` "Telefon bağlı" when controlled, self-test summary `lab.selftestOk(v)` "{v} · öz test geçti" or `lab.selftestFailed(v, names)` "{v} · başarısız: {names}". Right `.lab-detail` for the selected board: `.lab-screen` image (latest full shot or live frame) with its time `lab.shotAt(time)` "{saat} itibarıyla"; buttons `.lab-actions`: `lab.shot` "Ekran görüntüsü", `lab.liveStart` "Canlı izle" / `lab.liveStop` "Canlıyı durdur" (live = 600 s; the page fetches `/live` every 3 s while on), `lab.info` "Bilgi", `lab.logs` "Kayıtlar", `lab.selftest` "Öz test", `lab.reload` "Sahneyi yenile"; a select of `LAB_TARGETS` + `lab.press` "Bas"; a select of controller intents + JSON args field + `lab.intent` "Niyeti gönder"; file input + `lab.send` "Dosya gönder"; `.lab-output` shows the last result as formatted JSON or log lines (newest at the bottom), and `.lab-state` the current `/state` JSON refreshed every 2 s (the board state document, D87; on 404 `no_state` it keeps the previous content).
  3. **Feedback:** every action shows `lab.waiting` "Bekleniyor…" until the command is done, then `lab.done` "Tamam" or `lab.failed(code)` "Olmadı: {code}".
  4. The page lives only at `/lab`; the phone app never links to it; it registers no service worker and is not in the manifest.
- **Don't:** store the token anywhere but that device's localStorage; add libraries; style it (Claude, 1.35v); show it to teachers.
- **Release note:** none.
- **Acceptance:** `labApi.test.ts`: `adds bearer header`, `401 clears token`, `waits for command result`, `live polling stops when off`. `server_test.go`: `TestLabPageServedWithoutSpaFallback`. Phone tests, typecheck, production build, full gate `Hepsi geçti.`. `[~] visual check pending (Claude)`.
- **Evidence:** 2026-11-02 1.35 — Four lab API acceptance cases and the Go route test passed after failing first. Phone 91/91, typecheck, Vite production build, Linux vet and full gate passed with `Hepsi geçti.`. Visual review pending Claude after 1.35v.

### Step 1.35v — (Claude) Look of the lab page
- **Why:** AGENTS.md point 8. Claude designs the lab page after 1.35: a developer's tool, its own look (a technician's "servis defteri" on a dark workbench so screenshots stand out), clearly separate from the teacher's notebook; built with the project fonts and tokens plus lab-only tokens in `lab.css`; checked at 1440 × 900 and 390 px.

## Modern toolchain and code (user decisions 2026-11-22)

The user's rule (2026-11-22): modern means the newest stable release of each language and runtime; new code uses the newest construct, and older code is modernised folder by folder. The scan tool `modern-tara` (public: `bingoweb/modern-tara`) finds old constructs on changed lines; Go stays the server and board stack (ADR 0001; user, 2026-11-22: "Go kalsın, Go taraması ekle"), and Go cleanup cards follow once the tool scans Go. Order: M1, M2, M10 (newest CI actions), M3, then the cleanup cards.

### Step M1 — Newest stable Go, Node, pnpm and an ES2024 TypeScript target
- **Why:** the pins lag the newest stable releases: `go.mod` says Go 1.26.0 (newest 1.27.4, 2026-11-10), the release image is `node:26.11.1-bookworm-slim` (newest 26.13.1), pnpm is 12.10.1 (newest 12.21.0), `tsconfig.base.json` targets ES2022. ES2024 is safe for both clients: the boards' WebKitGTK is 2.50.6 (Debian 12 `libwebkit2gtk-4.1-0`, a Safari 18-level engine: `Object.groupBy`, `Promise.withResolvers` and the `Set` methods are there), and the phone page targets Baseline-widely browsers, where ES2024 is widely available since autumn 2026. No `engines` field exists, so tools cannot tell which Node the project needs.
- **Needs:** Go 1.27.4 at `C:\Program Files\Go\bin\go.exe` (Makine-Bakimi card G9). If `go version` there prints anything older or the file is missing, mark `[?] M1 bekleniyor (Makine-Bakimi G9)` and stop.
- **Read:** `go.mod`, `tsconfig.base.json`, `infra/edge-forwarder/tsconfig.json`, `package.json`, `.github/workflows/ci.yml`, `packaging/debian/build.sh`.
- **Files:** `go.mod`, `go.sum` (only if `go mod tidy` changes it), `package.json`, `tsconfig.base.json`, `infra/edge-forwarder/tsconfig.json`, `.github/workflows/ci.yml`, `packaging/debian/build.sh`, `packaging/debian/README.md`, `README.md`, `docs/ARCHITECTURE.md`, `docs/CONTEXT7.md`, `AGENTS.md` (only the `Package manager` row of CONTINUE PROTOCOL's "Repository facts" table; Claude's decision, the one exception to EXECUTION MANDATE rule 11 and §6.15 for this card), `docs/STATUS.md`.
- **Decisions (literal):**
  1. `go.mod:3` → `go 1.27.4`; then `go mod tidy` with Go 1.27.4. `packaging/debian/build.sh:45-49` reads the version from `go.mod` and downloads that Go: no change there.
  2. Root `package.json`: add `"engines": { "node": ">=26.13.1" }` and `"packageManager": "pnpm@12.21.0"` after `"type"`.
  3. `.github/workflows/ci.yml`: pnpm `version: 12.21.0` in both `pnpm/action-setup` steps (lines 30-32, 174-177); the release image `node:26.13.1-bookworm-slim` (line 171); `packaging/debian/build.sh:2` and `packaging/debian/README.md:7` the same image; `packaging/debian/build.sh:60` and `:62` pnpm `12.21.0`. `node-version: 26` stays. `tools/etap-spike/build-sahne.sh` and `build-sahne.test.ts` belong to the finished spike: leave their pins.
  4. `tsconfig.base.json`: `"target": "ES2024"`, `"lib": ["ES2024", "DOM", "DOM.Iterable"]`; `infra/edge-forwarder/tsconfig.json`: `"lib": ["ES2024", "WebWorker"]`.
  5. Text: `README.md:27` "Go 1.27+ (SQLite sürücüsü gereksinimi)", `docs/ARCHITECTURE.md:46` "Bu sürüm Go 1.27+ ister.", `docs/CONTEXT7.md:9` "go 1.27.4 (`go.mod`)", `AGENTS.md` row `Package manager`, the text after `**pnpm only** (§3).` "Go 1.27.4 (`go.mod`), Rust 1.100.0, Node 26.13.1+, pnpm 12.21.0."
- **Don't:** change code to use new language features (the cleanup cards do that); add a `toolchain` line to `go.mod`; change `node-version: 26` in CI; touch Rust (M2).
- **Release note:** none (no change a teacher sees); write no `Sürüm notu` line.
- **Context7:** gerekmiyor (verified by Claude: go.dev/dl lists go1.27.4 as the newest stable; Docker Hub has `node:26.13.1-bookworm-slim` since 2026-11-11; npm `pnpm` 12.21.0; Debian bookworm `libwebkit2gtk-4.1-0` 2.50.6; MDN browser-compat-data for the ES2024 features named above).
- **Acceptance:** `go version` (the agent's Go) prints `go1.27.4`; `go vet ./...` with `GOOS=linux`, `GOARCH=amd64`, `CGO_ENABLED=0` (AGENTS.md "Linux build check" row) exits 0; `pnpm -r --if-present typecheck` green; full gate `node scripts/check.mjs` → `Hepsi geçti.`; CI green.
- **Kanıt:** 2026-11-24: Go 1.27.4, tidy, Linux vet, all workspace typechecks, modern-tara (0 findings) and full gate (all eight stages, `Hepsi geçti.`, exit 0) verified locally; GitHub CI pending.

### Step M2 — Rust 1.100.0, edition 2024 and clippy pedantic in the board shell
- **Why:** the shell (`apps/sahne/src-tauri`, 765 lines of glue) is on edition 2021 with Rust 1.99.0 in CI and in the Debian build, and has no lint table. The newest stable is Rust 1.100.0 (2026-11-12) with edition 2024; the user's rule asks for clippy pedantic in every crate.
- **Needs:** the same Go as M1 (the full gate runs `go vet` and `gofmt`). If `C:\Program Files\Go\bin\go.exe version` does not print `go1.27.4`, mark `[?] M2 bekleniyor (Makine-Bakimi G9)` and stop.
- **Read:** `apps/sahne/src-tauri/Cargo.toml`, `apps/sahne/src-tauri/src/*.rs`, `.github/workflows/ci.yml:40-56`, `packaging/debian/build.sh:30-60`, `scripts/check.mjs:1-24`, AGENTS.md row "Long commands" (two-step background technique).
- **Files:** `apps/sahne/src-tauri/Cargo.toml`, `apps/sahne/src-tauri/Cargo.lock` (only if cargo rewrites it), `apps/sahne/src-tauri/build.rs`, `apps/sahne/src-tauri/src/field_tests.rs`, `fullscreen.rs`, `ipc.rs`, `lab.rs`, `link.rs`, `main.rs`, `vault.rs`, `.github/workflows/ci.yml`, `packaging/debian/build.sh`, `scripts/check.mjs` (protected by §6.15: this card is the user's decision of 2026-11-22), `README.md` (line 37 only), `AGENTS.md` (only the first checkbox line of §7 "Bitti" tanımı; Claude's decision, the one exception to EXECUTION MANDATE rule 11 and §6.15 for this card), `docs/STATUS.md`.
- **Decisions (literal):**
  1. Every cargo command here rebuilds cold (the local `target/` was built with 1.99.1) and takes several minutes on Windows: run each with AGENTS.md's two-step background technique and a log. First `cargo fix --edition --allow-dirty --all-features --manifest-path apps/sahne/src-tauri/Cargo.toml` with Rust 1.100.0, then set `edition = "2024"` and add `rust-version = "1.100"` under `[package]`.
  2. Add after `[package]`: `[lints.clippy]` with `pedantic = { level = "warn", priority = -1 }`. Fix every warning of `cargo clippy --all-targets --all-features --manifest-path apps/sahne/src-tauri/Cargo.toml -- -D warnings` with the idiomatic form (let-else, inlined format args, `is_some_and`, iterators). Where a fix makes the glue worse (for example `needless_pass_by_value` on the `cfg(not(unix))` stubs whose signatures mirror the Unix versions), put `#[expect(clippy::<lint>, reason = "…")]` on the smallest item. `ipc.rs:5` becomes `#![cfg_attr(not(unix), expect(dead_code, reason = "the IPC transport is Unix-only; Windows builds compile the stubs"))]`.
  3. The `cfg(unix)` half of `ipc.rs` is not compiled on Windows, so CI's ubuntu `gate` job (it runs `node scripts/check.mjs`, which now runs clippy) is where it is linted. The card is done when the Windows-side acceptance passes and the push is made; the CI result and any Linux-only clippy findings go to STATUS "Claude için bulgular" (Claude cards them). If `cargo clippy` reports `unfulfilled_lint_expectations` for the `ipc.rs:5` expectation on Windows, remove that attribute instead. Edition 2024 drops `if let` scrutinee temporaries before the `else` branch; `ipc.rs` lines 51 and 86 only `take()` from the lock guard, so their behaviour is the same: leave them.
  4. Toolchain `1.100.0` in `ci.yml:47-48` (`rustup toolchain install 1.100.0 --profile minimal --component clippy`) and `packaging/debian/build.sh:32`; line 58 has no version and stays.
  5. `scripts/check.mjs`: the Rust step (lines 19-24, still skipped with `--fast`) runs `cargo clippy --all-targets --all-features --manifest-path apps/sahne/src-tauri/Cargo.toml -- -D warnings` (so the `field-tests` code is linted too), label `cargo clippy (apps/sahne)`; line 2's comment, `README.md:37` and the first checkbox line of `AGENTS.md` §7 say `cargo clippy` instead of `cargo check`.
- **Don't:** move business logic into Rust (AGENTS.md: thin glue only); change Tauri's major version; `#[allow]`.
- **Release note:** none.
- **Context7:** gerekmiyor (verified by Claude: Rust 1.100.0 release, https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/; edition 2024 stable since 1.85).
- **Acceptance:** the clippy command of decision 2 exits 0 with no warnings (log); `cargo build --manifest-path apps/sahne/src-tauri/Cargo.toml` green (log); full gate `node scripts/check.mjs` → `Hepsi geçti.` (background technique); push made (decision 3 says where the CI result goes; the release job's Debian build uses the new toolchain on the next tag: note that in the Log).
- **Kanıt:** 2026-11-24: Rust 1.100.0 edition migration, warning-free Windows Clippy, cargo build, 15/15 Rust unit tests, zero modern-tara findings and full gate (`Hepsi geçti.`, exit 0) verified locally. Linux-only CI acceptance pending.

### Step M10 — Newest GitHub Actions in CI, pinned by commit
- **Why:** the user's rule (2026-11-22): modern means the newest stable release, CI included. `.github/workflows/ci.yml` still uses floating major tags two or three majors behind: `actions/checkout@v4`, `actions/setup-go@v5`, `pnpm/action-setup@v4`, `actions/setup-node@v4`, `actions/cache@v4`. The newest are checkout v7.0.1, setup-go v7.1.0, setup-node v7.1.0, pnpm/action-setup v6.1.1 and cache v6.1.0. Each is pinned by its full commit SHA with the tag as a comment, like the modern gate's template (a tag can be moved, a commit cannot). This is a version card, so it comes before the modern gate M3 (user, 2026-11-23: "Mevcut sıra kalsın").
- **Needs:** M1 is `[x]` (root `package.json` has `"packageManager": "pnpm@12.21.0"`, which decision 2 relies on). Otherwise mark `[?] M10 bekleniyor (M1)` and stop.
- **Read:** `.github/workflows/ci.yml` (all three jobs), root `package.json`.
- **Files:** `.github/workflows/ci.yml`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only). No test file pins `ci.yml` (grep of `ci.yml`, `actions/` and `setup-go` in every test file: no hit).
- **Decisions (literal):**
  1. Every `uses:` line of `ci.yml` (12 lines; jobs `gate`, `release` and `release-page`) names its action at the commit below, followed by ` # <tag>`; its `with:` block stays except as decision 2 says:
     - `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1` (3 lines, one per job)
     - `actions/setup-go@d8cbb8045d7f43706b9177cceb36c1f91a6644d5 # v7.1.0` (3 lines, one per job)
     - `pnpm/action-setup@73e46992e05b19abd31f2f3c20e0e7370d762115 # v6.1.1` (jobs `gate` and `release`)
     - `actions/setup-node@949feb2413d6458794dcd2491c4babbbce0c15c1 # v7.1.0` (jobs `gate` and `release`)
     - `actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0` (the cargo cache in `gate`, the step "Restore the package build cache" in `release`)
  2. Both `pnpm/action-setup` steps drop their `version:` input (and the `with:` key, which then holds nothing; the release step keeps its `if:` line). pnpm/action-setup takes the version from `packageManager` in `package.json` and stops with an error when its `version` input names another one: one source for the pnpm version.
  3. Nothing else changes: setup-node keeps `node-version: 26` and `cache: pnpm`; setup-go keeps `go-version-file: go.mod` and `cache: true` (since setup-go v6.3 its module cache key is built from `go.mod`: the first run after this card starts with a cold Go cache, which is expected); the release checkout keeps `fetch-depth: 0`. No `persist-credentials` input: no job runs an authenticated `git` command with the checkout's credentials (the public release page step authenticates its own clone of `tahtapilot-releases` with `gh auth setup-git` and its own token; corrected at audit 2026-12-14-01 after M10's finding, no change to the workflow).
- **Facts checked by Claude (2026-11-24, for the Log):** these majors run on Node 24 and need Actions runner v2.327.1 or newer, which GitHub-hosted `ubuntu-24.04` runners always have; checkout v7 refuses fork pull-request code under `pull_request_target` and `workflow_run`, which this workflow does not use (`push`, `workflow_dispatch`); since checkout v6 the persisted credentials live in a file under `$RUNNER_TEMP`; setup-node v6+ turns on automatic caching only for npm, so the explicit `cache: pnpm` stays.
- **Don't:** use a tag or branch instead of the commit; change `node-version`, the cache paths or keys, or any `run:` step; add steps or inputs.
- **Release note:** none (CI never releases, D64).
- **Context7:** gerekmiyor (verified by Claude: each action's release page and its `action.yml` at that tag; tag-to-commit through the GitHub API, `git/ref/tags/<tag>` and, for pnpm's annotated tag, `git/tags/<sha>`).
- **Acceptance:** `talvora_search_text` for `uses:` in `.github/workflows/ci.yml` lists exactly 12 lines, each with a 40-character SHA from decision 1 and its `# v…` comment, and none with `@v`; `talvora_search_text` for `version: 12` in the same file finds nothing; full gate (AGENTS.md row "Long commands") → `Hepsi geçti.`; push made; the card is then `[x]`. Claude, next audit: the CI run of this push (all three jobs; a CI-only push never publishes, D64). The agent does not wait for CI; a GitHub error it happens to see is still reported as REPORTING TO CLAUDE 6 says.
- **Kanıt:** 2026-11-24: five tag-to-SHA mappings verified, 12 exact pinned references and zero duplicate pnpm version inputs confirmed; YAML validation, modern-tara and full gate (`Hepsi geçti.`, exit 0) passed. GitHub CI confirmation pending.

### Step M3 — The gate stops on old constructs in changed lines
- **Why:** the user's rule (2026-11-22): every project's full gate and CI run `modern-tara` on the changed lines and stop on high-confidence `modern` findings and on a touched stack the tool could not scan (exit 2: no false green); `needs-newer` and low-confidence findings are warnings. Go stays the host stack and is scanned with Go's own modernizers (user, 2026-11-22: "Go kalsın, Go taraması ekle"). The tool comes from its own repository: on this PC `C:\Users\tayla\AppData\Local\Programs\modern-tara\modern-tara.exe` on the user `Path` (Makine-Bakimi G10, done; kept current every Sunday), in CI its GitHub Action at release v0.6.0 (2026-11-23). Version cards come first (user, 2026-11-23: "Mevcut sıra kalsın"), so this card waits for M1, M2 and M10.
- **Needs:** M1, M2 and M10 are `[x]`, and `talvora_user_run {"executable":"C:\\Users\\tayla\\AppData\\Local\\Programs\\modern-tara\\modern-tara.exe","arguments":["--version"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot"}` prints `modern-tara 0.6.0` or newer on its first line. Otherwise mark `[?] M3 bekleniyor (M1, M2, M10)` (or `(modern-tara 0.6.0)`) and stop.
- **Read:** `scripts/check.mjs` (after M2 its Rust step is `cargo clippy (apps/sahne)`), `.github/workflows/ci.yml` job `gate` (after M1, M2 and M10), AGENTS.md MODERN CODE and the rows "Full gate" and "Long commands".
- **Files:** `scripts/check.mjs` (protected by §6.15: this card is the user's decision of 2026-11-22), `.github/workflows/ci.yml` (job `gate` only), `docs/STATUS.md`, `docs/ROADMAP.md` (tick only). No test file pins either file (grep of `check.mjs`, `ci.yml`, `Hepsi geçti`, `modern-tara`, `fetch-depth` and `setup-go` in every test file: no hit).
- **Decisions (method; exact where it is the decision):**
  1. **Find the tool once**, in a function `findModernTara()` above `steps` in `scripts/check.mjs`, returning a path or `null`, in this order: `process.env.MODERN_TARA` when it is set and `existsSync` says it exists; else the first `join(dir, exe)` that exists for each non-empty `dir` of `(process.env.PATH ?? '').split(delimiter)`, with `exe` = `modern-tara.exe` on `win32` and `modern-tara` elsewhere (`delimiter` from `node:path`); else, on `win32` with `process.env.LOCALAPPDATA` set, `join(process.env.LOCALAPPDATA, 'Programs', 'modern-tara', 'modern-tara.exe')` when it exists (a Talvora connector started before G10 still has the old `PATH`); else `null`.
  2. **The step**, inserted right after the `guards` step and **written on one line** (the chain's health check recognises the scan only when `modern-tara`, `scan` and `--gate` stand on the same line): `{ name: 'modern-tara (değişen satırlar)', cmd: modernTara ?? 'modern-tara', args: ['scan', '--repo', root, '--gate', '--json', modernReport], skip: inCi, skipNote: 'CI eylemi denetledi, atlandı', noShell: true, summaryOnly: true },` with `const modernTara = findModernTara()`, `const modernReport = join(root, 'var', 'modern-tara.json')` and `const inCi = process.env.GITHUB_ACTIONS === 'true'` above `steps`. It runs with and without `--fast`. Without a range the tool scans the work tree against `HEAD`, untracked files whole: exactly the card's uncommitted work. A missing tool is not skipped: `spawnSync` then reports `ENOENT` and the step fails (`r.error.message` is already printed).
  3. **The loop:** before it, `mkdirSync(join(root, 'var'), { recursive: true })` (`var/` is git-ignored; a fresh checkout has no such folder). A skipped step prints `- ${step.name}: ${step.skipNote ?? 'atlandı (--fast)'}` (so the Rust step keeps its line). `spawnSync` gets `shell: step.noShell ? false : process.platform === 'win32'` (a resolved path may contain spaces; an `.exe` needs no shell). For a `summaryOnly` step the printed output is `r.stderr` alone (the tool's per-stack lines, the total and the gate line), shown indented by two spaces under the `✓` line as well as under the `✗` line; under `✗` one more line follows: `  Rapor: var/modern-tara.json`. Every other step prints as today. Extend the JSDoc type with `skipNote?: string, noShell?: boolean, summaryOnly?: boolean`; add `mkdirSync` to the `node:fs` import and `delimiter` to the `node:path` import.
  4. **CI, job `gate`:** its checkout step (after M10 `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1`) gets `with:` / `fetch-depth: 0` (the action diffs the push range and needs the history). Insert, directly before the step `Full gate (scripts/check.mjs)`, exactly:
     ```yaml
           - name: Modern constructs on changed lines
             uses: bingoweb/modern-tara@v0.6.0
     ```
     At that point the job has already run `actions/setup-go` with `go-version-file: go.mod` (Go 1.27.4 after M1; the Go scan needs 1.26 or newer), the Rust toolchain step with clippy (M2) and `pnpm install`. The action computes the push range itself (`github.event.before..github.sha`; on `workflow_dispatch` the last commit), writes its summary into the job page and fails the job with the tool's exit code; the gate's own step then prints its skip line. No other job changes.
- **Don't:** pass `--all-lines` or `--allow-skipped`; skip the local step when the tool is missing; treat warnings as failures; print the JSON report into the gate output; split the step object of decision 2 over several lines; move the scan into a separate job or workflow.
- **Release note:** none (CI and scripts never release, D64).
- **Context7:** gerekmiyor (verified by Claude in modern-tara v0.6.0: `docs/USAGE.md` "Command line" and "Exit codes and the gate" give the flags, the stdout/stderr split, exit 0/1/2 and the gate lines; `action.yml` gives the default range, the job summary and the exit code; `spawnSync` and `existsSync` are already used in this file).
- **Acceptance:** `talvora_user_run` of the fast gate (AGENTS.md row "Fast gate") with the card's uncommitted changes shows `✓ modern-tara (değişen satırlar)` with `modern-tara: gate passed` among the lines under it, and `Hepsi geçti.`; full gate (row "Long commands") → `Hepsi geçti.` with the same step; `var/modern-tara.json` exists (`talvora_git_status` does not list it: `var/` is git-ignored); push made; the card is then `[x]`. Claude, next audit: the CI run of this push (the new step's summary on the job page, and that the action's build-attestation check passes with the workflow's `contents: read`). The agent does not wait for CI; a GitHub error it happens to see is still reported as REPORTING TO CLAUDE 6 says, never fixed or worked around in this card.
- **Kanıt:** 2026-11-24: modern-tara 0.6.0, fast and full gates passed with the new scan (zero findings, `modern-tara: gate passed`, `Hepsi geçti.`, exit 0); valid untracked var/modern-tara.json verified; YAML validation passed. GitHub CI confirmation pending.

### Step M4 — Modern constructs in `apps/kumanda/src`
- **Why:** older code is modernised folder by folder (user, 2026-11-22). `modern-tara` finds about a hundred high-confidence old constructs in the phone app (measured by the agent on 2026-11-24 with 0.6.0: 117, 72 in TS/TSX and 45 in CSS; the count your step 1 prints is the authoritative one, the numbers in this card are not acceptance values), many of them physical CSS properties where logical ones fit (`margin-left` → `margin-inline-start`, `@eslint/css` `prefer-logical-properties`), legacy colour notation (`rgba(…)` → `rgb(… / …)`), string concatenation where a template literal fits, and `window` where `globalThis` fits. In a left-to-right page logical properties render exactly like the physical ones.
- **Needs:** M1, M3 and D108 done, and `talvora_user_run {"executable":"C:\\Users\\tayla\\AppData\\Local\\Programs\\modern-tara\\modern-tara.exe","arguments":["--version"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot"}` prints `modern-tara 0.7.1` or newer (Makine-Bakimi G10 installs the newest release, its Sunday task keeps it current); otherwise mark `[?] M4 bekleniyor (M1, M3, D108, modern-tara 0.7.1)` and stop.
- **Files:** `apps/kumanda/src/**/*.{ts,tsx,css}`, `docs/STATUS.md`.
- **Decisions (literal):**
  1. Measure: `modern-tara scan --repo . --files "apps/kumanda/src/**/*" --all-lines --gate --json var/M4-before.json` (`var/` is git-ignored).
  2. Fix every finding with `kind` `modern` and `confidence` `high` in that folder by hand, with the construct the finding names (decision 4 says why vendor prefixes and falsy `||` fallbacks are not among them). The page is left-to-right, so each physical property maps to its logical twin and the computed value stays identical: `left`/`right` → `inset-inline-start`/`inset-inline-end`, `top`/`bottom` → `inset-block-start`/`inset-block-end`, `margin-left`/`-right`/`-top`/`-bottom` → `margin-inline-start`/`-inline-end`/`-block-start`/`-block-end` (the same for `padding-*` and `border-*`), `width`/`height` → `inline-size`/`block-size` (with `min-`/`max-`), `text-align: left|right` → `start|end`, `float: left|right` → `inline-start|inline-end`, `border-top-left-radius` → `border-start-start-radius` (and its three siblings). `rgba(r, g, b, a)` → `rgb(r g b / a)` with the same numbers. Shorthands keep their value order.
  3. `window.setInterval`/`clearInterval` in `apps/kumanda/src/pairing/Pairing.tsx` (lines 128 and 143) become `globalThis.setInterval`/`globalThis.clearInterval`: `apps/kumanda/tsconfig.json` loads only `vite/client` types, so the DOM overload (returning `number`) is the one TypeScript picks.
  4. **Vendor prefixes and falsy `||` fallbacks stay as they are, without waivers (P-36).** modern-tara 0.7.1 rates a vendor prefix `high` only when the unprefixed form is Baseline widely available, and `@typescript-eslint/prefer-nullish-coalescing` `high` only where `??` keeps the behaviour (the left operand can be nothing falsy except `null` or `undefined`, or the test is an explicit `null`/`undefined` check); everything else of these two rules is `low`, and decision 2 fixes only `high`. Measured by Claude on 2026-12-06 with 0.7.1 and step 1's command: `property-no-vendor-prefix` at `app.css:141` (`-webkit-user-select`) is `low`, the clamp idiom (`-webkit-box-orient` with `-webkit-line-clamp`, lines 106 and 202) is not reported, 8 `||` findings (`App.tsx` 44 and 99, `send/Send.tsx` 203 and 267, `send/shareInbox.ts` 59 and three on 62) are `low`, and the one `high` one, `send/Send.tsx:82` (`if (awake.current === null) awake.current = keepAwake()`, an explicit null check; `awake` is `useRef<Promise<…> | null>`), becomes `awake.current ??= keepAwake()`. If step 1 still shows a `high` vendor-prefix finding, or a `high` `||` finding whose left operand's declared type includes `string`, `number`, `bigint` or `boolean`, stop with a proposal quoting it.
- **Don't:** change design tokens, colours, sizes or layout; touch files outside the folder; create `modern-tara.toml` or any other suppression (inline disable comments, `--no-waivers`/`--waivers`, a changed scan command); fix `low` or `needs-newer` findings; remove a vendor-prefixed declaration; replace a `||` whose left type includes a falsy primitive.
- **Release note:** none (no visible change).
- **Context7:** gerekmiyor (CSS logical properties and the colour syntax are Baseline widely available; the fixes are the rules' own suggestions).
- **Acceptance:** step 1's command (with `var/M4-after.json`) exits 0 (`modern-tara: gate passed`); `pnpm --filter @tahtapilot/kumanda test`, `pnpm --filter @tahtapilot/kumanda typecheck` and `pnpm --filter @tahtapilot/kumanda build` green; full gate `Hepsi geçti.` (background technique); `[~] visual check pending (Claude)` (Claude compares the main phone screens at 390 px before and after).

### Step M5 — Modern constructs in `apps/sahne/src`
- **Why:** as M4, for the board shell's web part (310 high-confidence findings, mostly logical CSS properties and colour notation).
- **Needs:** M4 done; otherwise mark `[?] M5 bekleniyor (M4)` and stop.
- **Read:** Step M4 in this file (its decisions, Don't and Context7 apply here with `apps/sahne/src` and `var/M5-before.json`).
- **Files:** `apps/sahne/src/**/*.{ts,tsx,css}`, `docs/STATUS.md`. M4 decision 4 applies (the board's WebKitGTK 2.50 needs vendor prefixes like iOS Safari; no `modern-tara.toml`). Measured by Claude on 2026-12-06 with 0.7.1: no `high` vendor-prefix finding in this folder, and the one `high` `||` finding, `StageWindow.tsx:337` (`fieldRequest || …` inside `Boolean(…)` and `!(…)`), has an object-or-null left operand (`FieldRequest | null`), so `??` keeps its behaviour: in both places write `(fieldRequest ?? pdfSpikeOpen) || …` (`??` next to `||` needs the parentheses).
- **Release note:** none.
- **Acceptance:** as M4 for this folder with `@tahtapilot/sahne` (0.6.0 counted 294 findings in CSS and 16 in TS/TSX in 8 files; your step 1 count is the authoritative one, these numbers are not acceptance values); `[~] visual check pending (Claude)` (Claude compares the board's content, lab and handle screens at 1920 × 1080).

### Step M6 — Modern constructs in `packages/`, `scripts/` and `packaging/`
- **Why:** as M4, for the shared packages (about 100 findings in `packages/scenes`, `packages/assets/animations`, `packages/theme`, `packages/core`, `packages/protocol`) and the build scripts (`scripts/*.mjs`, `packaging/debian/*.mjs`). `tools/etap-spike` and `docs/reference` are finished experiments and references: left out.
- **Needs:** M5 done; otherwise mark `[?] M6 bekleniyor (M5)` and stop.
- **Read:** Step M4 in this file (its decisions, Don't and Context7 apply here with these folders and `var/M6-before.json`).
- **Files:** `packages/**/src/**/*.{ts,tsx,css}`, `packages/assets/animations/**`, `packages/assets/scripts/*.mjs`, `scripts/*.mjs`, `packaging/debian/*.mjs`, `packages/assets/gallery.html` (regenerated only, see below), `docs/STATUS.md`. Protected files inside these globs (§6.15: `scripts/guards.mjs`, `scripts/check.mjs`, `scripts/audit.mjs`, `scripts/validate-contracts.mjs`, `packages/assets/animations/*`, `packages/assets/src/assets.test.ts`) may change, only for this card's findings: modernising older code folder by folder is the user's decision of 2026-11-22 (as in M3). `packages/assets/gallery.html` is generated: never edit it by hand; fix its findings in the page template inside `packages/assets/scripts/build-gallery.mjs`, then regenerate it with `pnpm --filter @tahtapilot/assets gallery` (also after any change to the animations CSS or `packages/theme/src/tokens.css`, which it reads).
- **Release note:** none.
- **Acceptance:** as M4 for these folders (`--files "packages/**/*" "scripts/*.mjs" "packaging/debian/*.mjs"`); `pnpm -r --if-present test` and `typecheck` green; `[~] visual check pending (Claude)` for the scenes.

### Step M7 — Modern Go constructs in `internal/board`
- **Why:** older code is modernised folder by folder (user, 2026-11-22). `modern-tara` 0.3.0 scans Go with Go's own modernizers, the `cmd/fix` suite that `go fix` runs since Go 1.26, each gated by the module's `go` line. In `internal/board` it finds 35 high-confidence old constructs: 21 three-clause loops where `for i := range n` fits (`go/rangeint`), 6 tests that build a cancel context where `t.Context()` fits (`go/testingcontext`), 4 ranges over `strings.Split`/`Fields` where `SplitSeq`/`FieldsSeq` fit (`go/stringsseq`), 2 `strings.Index` plus slicing where `strings.Cut` fits (`go/stringscut`), 1 `errors.As` where `errors.AsType` fits (`go/errorsastype`, `enroll.go:153`) and 1 search loop where `slices.Contains` fits (`go/slicescontains`). Every finding carries the analyzer's own fix, which the Go suite applies only where it is behaviour-preserving; `t.Context()` is cancelled when the test function returns and before its cleanups run, exactly when the replaced `defer cancel()` ran.
- **Needs:** M1 and M3 done, and `talvora_user_run {"executable":"C:\\Users\\tayla\\AppData\\Local\\Programs\\modern-tara\\modern-tara.exe","arguments":["--version"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot"}` prints `modern-tara 0.7.0` or newer (Makine-Bakimi G10 installs the newest release, its Sunday task keeps it current); otherwise mark `[?] M7 bekleniyor (M1, M3, modern-tara 0.7.0)` and stop.
- **Read:** AGENTS.md rows "Linux build check", "Full gate" and "Revert partial work".
- **Files:** `internal/board/**/*.go`, `docs/STATUS.md`.
- **Decisions (literal):**
  1. Measure: `talvora_user_run {"executable":"C:\\Users\\tayla\\AppData\\Local\\Programs\\modern-tara\\modern-tara.exe","arguments":["scan","--repo",".","--files","internal/board/**/*.go","--all-lines","--stacks","go","--gate","--json","var/M7-before.json"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110}` (`var/` is git-ignored). Here it exits 1 (`gate stopped`, the 35 findings above): that is expected, not a tool failure. Exit 2 is a tool error: write a proposal and stop.
  2. Apply the fixes with Go's own tool, never by hand, **one analyzer per call** (P-37: Go issue golang/go#77482, open until Go 1.28: when two fixes in a package conflict, a plain `go fix` discards all of that package's fixes, still prints `applied N of M fixes; K files updated. (Re-run the command to apply more.)` and exits 1; with one analyzer per call nothing conflicts). Take the distinct analyzer names from the high-confidence `modern` findings of step 1's report: the finding's rule `go/<name>` is the flag `-<name>` (for this folder: `-errorsastype`, `-rangeint`, `-slicescontains`, `-stringscut`, `-stringsseq`, `-testingcontext`). In alphabetical order, for each name: `talvora_user_run {"executable":"C:\\Program Files\\Go\\bin\\go.exe","arguments":["fix","-<name>","./internal/board/..."],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot","timeoutSeconds":110}`, then the same call with `"environment":{"GOOS":"linux","GOARCH":"amd64","CGO_ENABLED":"0"}` (the `_linux.go` files build only for Linux), then `talvora_git_run` `diff --stat -- "*.go"` and note in the Log how many Go files that analyzer changed (zero is possible when an earlier analyzer's fix already covered it). Then `talvora_user_run {"executable":"C:\\Program Files\\Go\\bin\\gofmt.exe","arguments":["-l","cmd","internal"],"workingDirectory":"C:\\Users\\tayla\\Repos\\TahtaPilot"}`: when it lists files, run the same call with `-w` instead of `-l` on exactly those files (formatting only). A non-zero exit of a single-analyzer `go fix` call (it prints the package and the error) means a proposal with that output, and the card stops; a plain `go fix` without an analyzer flag is never run.
  3. Re-run step 1's call with `var/M7-after.json`. One fix can open another (for example a loop that becomes `range n` after a `strings.Cut`): if it still lists high-confidence `modern` findings, run step 2 once more for the analyzers still named and then this scan again. A finding still listed by that second scan goes as a dated line with its file, line and rule to STATUS "Claude için bulgular", the card is marked `[~] M7 — <n> findings left for Claude` and its commit is made without the scan check. `go fix` changes only lines its analyzers report; if `git diff --stat` shows a Go file outside `internal/board`, revert that file with the "Revert partial work" row (`docs/STATUS.md` is the card's own file and stays).
  4. If `go test` in the full gate fails after the fixes, revert the hunk of the failing test's package that the failure points to (same row), put the finding as a dated line in "Claude için bulgular" and continue as step 3 says for a left finding.
- **Don't:** edit the findings by hand; change behaviour, names or tests' assertions; fix `low` or `needs-newer` findings.
- **Release note:** none (no visible change; `internal/board` ships in the board package, so CI releases it under D64 like any product change).
- **Context7:** gerekmiyor (Go's own `go fix`, verified by Claude in the go1.27.4 sources: `src/cmd/vendor/golang.org/x/tools/go/analysis/suite/fix/fix.go` and go.dev/doc/go1.26, "go fix"; single-analyzer flags and the discard bug: https://github.com/golang/go/issues/77482 and its duplicate https://github.com/golang/go/issues/80854, where `go fix -rangeint` changed the tree after the plain run had changed nothing).
- **Acceptance:** step 3's call exits 0 (`modern-tara: gate passed`), unless step 3 or 4 left findings for Claude; Linux build check (`go vet ./...` with `GOOS=linux`) exits 0; full gate `node scripts/check.mjs` → `Hepsi geçti.` (background technique; it runs `go test -race ./...`).

### Step M8 — Modern Go constructs in `internal/server`
- **Why:** as M7, for the server: 18 high-confidence findings: 9 `go/rangeint`, 3 `go/errorsastype` (`boardauth.go:106`, `lab_api.go:437`, `updatehook.go:37`), 3 `go/stringsseq`, 2 `go/waitgroupgo` in tests (`boardauth_test.go:203`, `keys_test.go:20`: `wg.Add(1); go func() { defer wg.Done() … }()` becomes `wg.Go(…)`), 1 `go/minmax`.
- **Needs:** M7 done; otherwise mark `[?] M8 bekleniyor (M7)` and stop.
- **Read:** Step M7 in this file (its decisions, Don't, Context7 and acceptance apply here with `./internal/server/...`, `--files "internal/server/**/*.go"`, `var/M8-before.json` and `var/M8-after.json`).
- **Files:** `internal/server/**/*.go`, `docs/STATUS.md`.
- **Also (audit 2026-12-14-02, three constructs no analyzer flags):** delete the unused `notImplemented` (`server.go`, no caller: check with `talvora_search_text`); `validPairingID` (`pair.go`) uses one package-level `regexp.MustCompile(`^[A-Za-z0-9_-]{22}$`)` instead of compiling on every call; `controllerVerify` (`controller.go`) parses the key with `ecdsa.ParseUncompressedPublicKey(elliptic.P256(), raw)` (Go 1.25+) instead of the deprecated `elliptic.Unmarshal` plus the separate `ecdh` check, and keeps `ecdsa.Verify` with `r`, `s` from the 64-byte signature. `TestControllerAuth…` tests stay green unchanged.
- **Release note:** none (the server ships; no visible change).
- **Acceptance:** as M7 for this folder.

### Step M9 — Modern Go constructs in `cmd/` and the other `internal/` packages
- **Why:** as M7, for the rest of the Go code: 14 high-confidence findings in `cmd/tp-lab` (4: `go/mapsloop`, 2 `go/minmax`, `go/stringsseq`), `cmd/tp-release` (4: 2 `go/stringscutprefix`, 2 `go/stringsseq`), `cmd/tp-netprobe` (2: `go/stringscut`, `go/stringsseq`), `internal/e2e` (2: `go/rangeint`, `go/slicessort`), `internal/config` and `internal/update` (1 `go/stringsseq` each). The 2 low-confidence `go-math-rand-v2` findings in `internal/e2e` stay (the tests' random API would change). `internal/e2e/race_on_test.go` builds only with `-race` (`//go:build race`); neither the tool nor `go fix` without that tag reads it: leave it.
- **Needs:** M8 done; otherwise mark `[?] M9 bekleniyor (M8)` and stop.
- **Read:** Step M7 in this file (its decisions, Don't, Context7 and acceptance apply here with the packages `./cmd/... ./internal/e2e/... ./internal/config/... ./internal/update/...` as the `go fix` arguments, `--files "cmd/**/*.go" "internal/e2e/**/*.go" "internal/config/**/*.go" "internal/update/**/*.go"`, `var/M9-before.json` and `var/M9-after.json`).
- **Files:** `cmd/**/*.go`, `internal/e2e/**/*.go`, `internal/config/**/*.go`, `internal/update/**/*.go`, `docs/STATUS.md`.
- **Release note:** none (`cmd/tp-netprobe` and `internal/update` ship; `cmd/tp-lab` and `cmd/tp-release` are tools; no visible change).
- **Acceptance:** as M7 for these folders; afterwards M7 step 1's call with `--files` `**/*.go` and `--json` `var/M9-all.json` exits 0 for the whole repository (the 2 low findings are warnings), unless an M7–M9 step left findings for Claude.

## Faz 5 — Pardus ile tam bütünleşme; tahta tarafı Rust (ADR 0019, user decisions 2026-12-14)

**Direction (user, 2026-12-14):** a sent file opens in Pardus's default program for its type and the phone manages that program, the desktop and the system; TahtaPilot draws no screen on the board; pairing moves to a Pardus notification with a 4-digit code; the classroom tools are dropped; the whole board side (service, desktop agent, updater) moves to Rust; the phone shows the board's real screen. Full text: `docs/adr/0019-pardus-ile-butunlesme-rust-tahta.md`.

**Target shape on the board:** two Rust processes with today's security model. `tahtapilotd` (system service, user `tahtapilot`): enrolment, signed long-poll transport and fallback endpoint, material download into the vault, lab, self-test, status, update signal. `tahtapilot-masaustu` (desktop agent, the teacher's X11/D-Bus session, XDG autostart): opens files with the default program, controls programs (MPRIS for media, XTEST keys with per-program key maps), windows (EWMH), audio, lock, power (logind), program launch from the installed `.desktop` list, screenshots, the pairing notification. They talk over today's Unix socket with the peer-credential check. The server, the phone app and the lab page stay; their protocol grows (Step 5.3).

**Plan (each step becomes method-level cards when its facts are measured; only Step 5.1 is a card today):**
- 5.1 Measure the classroom board's desktop (card below): default programs, notification server, D-Bus names, logind rights, audio server, window manager, XTEST, tools, backlight, LibreOffice version.
- 5.2 `[C]` Rust board workspace (Claude): a Cargo workspace for the board binaries, shared crates for protocol types and request signing proven against today's Go test vectors and `contracts/fixtures`, gate and CI steps.
- 5.3 Protocol for Pardus management (ADR + contracts + server routing + phone types): open with the default program, program control verbs, windows, audio, lock, launch, power with confirmation, screenshot frames to the phone, notification pairing with a code.
- 5.4 Rust `tahtapilotd`, parity with the Go service: enrolment, identity, transport and endpoints, session vault, material download, status, logs, failure reasons, lab commands, self-test (new checks replace the WebKit stage and media checks).
- 5.5 Rust `tahtapilot-masaustu`: the capabilities above, each behind the measured facts of 5.1.
- 5.6 Phone app for remote management (logic cards, then `[C]` look): remote pad by program kind, windows list, system panel with confirmations, the board's real screen.
- 5.7 Packaging switch: the deb ships the Rust binaries and drops Tauri/WebKit/pdf.js; vault and owner files migrate in place; the Go updater stays installed.
- 5.8 Rust updater (last); the Go updater remains a fallback until the Rust one has updated the classroom board by itself at least three times.
- 5.9 Removal: `apps/sahne`, `internal/board`, `cmd/tahtapilotd`, the Go board updater and the board-only parts of `packages/core`/`packages/scenes`; docs.

### Adım 5.1 — Measure the classroom board's desktop through the lab (`probe`)
- **Why (ADR 0019):** every later Faz 5 card depends on facts only the real ETAP 23 board knows: which program opens each file type, whether its notification server shows images, which D-Bus services and media players exist, whether the session user may power off without a password, PipeWire or PulseAudio, which EWMH hints the window manager supports, whether XTEST is present. The lab already reaches the board's desktop through the shell, which runs in the teacher's session; one read-only command gathers all of it so Claude can design the agent from measurements, not guesses.
- **Read:** `internal/server/lab_api.go` (`validLabArgs`), `internal/server/lab_api_test.go` (`TestLabCommandValidation`), `internal/board/lab.go` (`execute`, the `"shot", "press", "reload"` case and `executeShell`), `apps/sahne/src-tauri/src/ipc.rs` (`handle_lab`, the `"shot" | "frame"` thread pattern and `state.result`), `apps/sahne/src-tauri/src/lab.rs` (how `x11rb` is used), `apps/sahne/src-tauri/src/main.rs` (module list), `cmd/tp-lab/main.go` (the `case "info", "selftest", "reload", …` command group and `printCommand`).
- **Files (only these):** `internal/server/lab_api.go`, `internal/server/lab_api_test.go`, `internal/board/lab.go`, `internal/board/lab_test.go`, `apps/sahne/src-tauri/src/probe.rs` (new), `apps/sahne/src-tauri/src/ipc.rs`, `apps/sahne/src-tauri/src/main.rs` (only `mod probe;` under the same `#[cfg(any(unix, test))]` as `mod lab;`), `cmd/tp-lab/main.go`, `cmd/tp-lab/main_test.go`, `docs/STATUS.md`, `docs/ROADMAP.md` (tick only).
- **Decisions:**
  1. **Command `probe`, no arguments.** Server: `validLabArgs` accepts `probe` with an empty object exactly like `info`. Daemon: `case "probe"` calls `executeShell(cmd, "probe", "full")` (same path as `shot`). tp-lab: `tp-lab probe [--board <id>]` sends it and prints the result's `data` as indented JSON (`--json` prints the raw result as for the other commands).
  2. **Shell:** `handle_lab` gets a `"probe"` arm that runs `probe::collect()` on its own thread (the `shot` pattern, with a new `probing: AtomicBool` in `LabState` next to `capturing`, initialised where `capturing` is, answering `busy` to a second probe) and answers `state.result(&id, true, "", &data)`; any internal error answers `ok:false` with `probe_failed`.
  3. **`probe.rs` is read-only and uses only `std`, `serde_json` and the existing `x11rb`; no new crate.** Every external program runs through one helper `run(program, args, timeout)` with a fixed argument vector (never a shell), stdin null, stderr discarded, stdout captured up to 8 KiB, killed after 2 s (spawn + `try_wait` polling every 20 ms); a missing program or a timeout yields `null` for that field. The whole probe has a 15 s deadline; fields not reached by then are `null`. The JSON result must stay under 48 KiB (cut lists in the stated order before serialising).
  4. **The result, exactly these keys:**
     - `session`: `type`, `desktop`, `sessionName`, `lang` from `XDG_SESSION_TYPE`, `XDG_CURRENT_DESKTOP`, `DESKTOP_SESSION`, `LANG` (missing → `null`).
     - `defaults`: for each of these MIME types, the output of `xdg-mime query default <type>` trimmed (empty → `null`): `application/pdf`, `application/vnd.openxmlformats-officedocument.presentationml.presentation`, `application/vnd.ms-powerpoint`, `application/vnd.oasis.opendocument.presentation`, `application/vnd.openxmlformats-officedocument.wordprocessingml.document`, `application/msword`, `application/vnd.oasis.opendocument.text`, `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`, `image/jpeg`, `image/png`, `video/mp4`, `video/quicktime`, `video/webm`, `audio/mpeg`, `x-scheme-handler/https`.
     - `apps`: sorted, de-duplicated file names (`*.desktop`, name only) found in `/usr/share/applications`, `/usr/local/share/applications` and `$HOME/.local/share/applications`; at most 400.
     - `tools`: for each of `xdg-open`, `xdg-mime`, `gio`, `gdbus`, `busctl`, `pactl`, `wpctl`, `xdotool`, `wmctrl`, `xrandr`, `brightnessctl`, `soffice`, `cinnamon-screensaver-command`, `notify-send`: `true` when an executable of that name is on `PATH` (check the directories of `PATH` for a regular file with an execute bit; do not run it).
     - `notifications`: `server` = the output of `gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.GetServerInformation` trimmed, and `capabilities` = the same with `GetCapabilities`, trimmed (raw GVariant text, Claude reads it).
     - `busNames`: from `gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.ListNames`, the quoted names that start with `org.mpris.MediaPlayer2.`, `org.cinnamon`, `org.gnome.ScreenSaver`, `org.freedesktop.ScreenSaver`, `org.freedesktop.portal.`, `org.freedesktop.Notifications`; sorted, at most 60.
     - `power`: `canPowerOff`, `canReboot`, `canSuspend` = the trimmed outputs of `gdbus call --system --dest org.freedesktop.login1 --object-path /org/freedesktop/login1 --method org.freedesktop.login1.Manager.CanPowerOff` (and `CanReboot`, `CanSuspend`); these only ask, they change nothing.
     - `audio`: `server` = the `Server Name:` line of `pactl info` (value only), `sink` = the `Default Sink:` value, `volume` = the first line of `pactl get-sink-volume @DEFAULT_SINK@`.
     - `x11`: `wm` = `_NET_WM_NAME` of the window named by the root's `_NET_SUPPORTING_WM_CHECK`; `netSupported` = the names of the root's `_NET_SUPPORTED` atoms, sorted, at most 120; `xtest` = whether `QueryExtension("XTEST")` reports present; `screens` = root width × height; `clients` = for each window in the root's `_NET_CLIENT_LIST` (at most 30): `class` (the second string of `WM_CLASS`), `type` (the first `_NET_WM_WINDOW_TYPE` atom name without the `_NET_WM_WINDOW_TYPE_` prefix) and `fullscreen` (`_NET_WM_STATE` holds `_NET_WM_STATE_FULLSCREEN`). **Never window titles** (they may carry pupils' file names).
     - `backlight`: for each directory under `/sys/class/backlight`: `name`, `max` (`max_brightness`), `now` (`brightness`), numbers or `null`.
     - `libreoffice`: the value of the `ProductVersion`/`buildid` lines in `/usr/lib/libreoffice/program/versionrc` (`{ "version": …, "build": … }`, `null` when the file is absent).
     - `elapsedMs`: the probe's own duration.
  5. Pure helpers are unit-tested without a desktop: the GVariant name filter for `busNames`, `pactl info` line parsing, the `versionrc` parsing, the `PATH` executable check against a temporary directory (`#[cfg(unix)]`, the gate also runs on Windows), the size cut (a 500-entry `apps` list is cut to 400 and the result stays under 48 KiB), and `run` with a program that sleeps longer than the timeout (Linux only, `#[cfg(target_os = "linux")]`, `sleep 5` → `None` within 3 s).
- **Don't:** run anything that changes the system (no `xdg-mime default`, no volume change, no D-Bus method other than the read-only ones above); read window titles, file contents, `$HOME` beyond the applications directory, or environment variables beyond the four named; add a lab page button; add a crate; touch the stage or handle web code.
- **Release note:** none (lab only).
- **Context7:** gerekmiyor (`std::process`, the existing `x11rb` requests, documented command lines).
- **Acceptance:** Go tests for the server validation and the daemon case (`TestLabCommandValidation` gains `probe` valid and `probe` with an argument invalid; a daemon test sends `probe` and sees the `lab` frame to the shell with kind `probe`), tp-lab test for `probe`; `cargo test` and `cargo clippy` in `apps/sahne/src-tauri`; full gate `node scripts/check.mjs` → `Hepsi geçti.`; push to both remotes; the CI of this push ends `EXIT:0`. `[~]` Claude: after the release reaches the classroom board, `tp-lab probe` answers within 20 s with every key present, and Claude writes the measured facts into Step 5.2–5.5's cards.

## Faz 3 — Sınıf araçları

**Kapsamdan çıktı (kullanıcı, 2026-12-14, ADR 0019: "Hepsi kaldırılsın").** Aşağıdaki taslak yalnız kayıt içindir; D117–D122 ve F3v kuyruktan çıktı. Önceki not: **Yeniden açıldı (kullanıcı, 2026-12-14).** 2026-10-29'da ertelenmişti. Aşağıdaki maddeler eski taslaktır; Claude her birini güncel kart biçiminde (Why / Read / Files / Decisions / Acceptance) yeniden yazar, kuyruğa ancak öyle girer.

### Adım 3.1 — Zil takvimi ve teneffüs
- **Yap:** Tema paketine `bellSchedule`; zilde içerik kapanır, `idle`; lease düşmez (ADR 0005).
- **Varlıklar:** illüstrasyon `teneffus`; ikon `zil`.

### Adım 3.2 — Adil seçici
- **Yap:** Sınıf listesi **yalnız tahtada** girilir (ekran klavyesi) veya USB'den metin dosyası ile; yalnız ad. "Adil torba", geri al, "bugün yok".
- **Gizlilik kuralı:** `BoardState` öğrenci adı taşımaz; yalnız `{ pickedToken: number }`. Ad yalnız tahtada çizilir; telefon "#7 seçildi" görür. (State buluttan geçer; öğrenci verisi buluta çıkamaz.)
- **Varlıklar:** ikonlar `secici`, `sinif-listesi`, `kisi-yok`, `geri-al`; illüstrasyon `sinif-listesi-bos`; animasyonlar `tp-picker-*`, `tp-confetti`.

### Adım 3.3 — Takımlar
- **Yap:** 2–6 takım, ad + renk temadan; puan yalnız tahtada saklanır (takım adları öğrenci verisi değildir, state'te olabilir).
- **Varlıklar:** ikonlar `takimlar`, `kupa`, `sifirla`; animasyonlar `tp-score-bump`, `tp-score-delta`, `tp-confetti`.

### Adım 3.4 — Lazer
- **Yap:** Telefonda dokunmatik alan; `pointer` şeridi (`docs/PROTOCOL.md` §2.5); tahtada interpolasyon.
- **Varlıklar:** ikon `lazer`; animasyon `tp-laser`.
- **Yapma:** DeviceOrientation modunu, p95 < 200 ms ölçütü sağlanmadan açmak.

### Adım 3.5 — Karart / dondur
- **Varlıklar:** ikonlar `karart`, `dondur`; animasyon `tp-blank-in`.

### Adım 3.6 — Tahta WSS hızlandırıcısı (koşullu)
- **Ön koşul:** `tp-netprobe` MEB ağında WebSocket'in geçtiğini gösterdi.
- **Yap:** `Transport` arayüzünün ikinci uygulaması; koparsa long-poll'a düşer.

### Kapı 3
1. [~] Yeni tahtaya kurulum + aktivasyon ≤ 15 dk.
2. [~] Tanı aracı temiz rapor.
3. [~] Lazer: mobil veri → bulut → MEB ağı uçtan uca p95 < 400 ms (dokunmatik alan).

---

## Faz 4 — Pilot (5 öğretmen)

### Adım 4.1 — İmzalı güncelleme kanalı → Faz 1'e taşındı
- Adım 1.17 (tahta aracı) ve 1.18 (sürüm hattı ve ayna), ADR 0009: GitHub Releases birincil, kendi sunucumuz yedek ayna. Kullanıcı MEB ağından GitHub ve Pardus depolarına erişimi doğruladı (2026-10-29).

### Adım 4.2 — Tanı aracı
- **Yap:** `tp-netprobe`'u genişlet: hizmet durumu, oturum, paket sürümü. Kişisel veri, anahtar, ham log **yok**.

### Adım 4.3 — Yönetim ekranı
- **Yap:** Tahtalar, sahip cihazlar, lease geçmişi; cihaz iptali. Öğrenci verisi yok.

### Adım 4.4 — Öğretmen rehberi
- **Dosyalar:** `docs/OGRETMEN-REHBERI.md`
- **Yap:** Tek sayfalık, ekran görüntülü kullanım kılavuzu (illüstrasyonlar katalogdan).

### Kapı 4 (başarı ölçütleri)
| Ölçüt | Hedef |
|---|---|
| Sahip telefonla kontrole geçiş | < 3 sn |
| Kopma sonrası yeniden bağlanma | < 5 sn |
| Kaybolan / iki kez uygulanan niyet | 0 |
| Öğretmen başına haftalık kullanım | ≥ 3 ders |
| Tahtaya yürümek zorunda kalınan an | haftada < 1 |
