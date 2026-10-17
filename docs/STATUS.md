# Durum

> DEVAM PROTOKOLÜ (AGENTS.md) bu dosyayı okur ve günceller. En yeni bilgi en üstte.

## Şu an

- **Aktif faz:** Faz 0 — İskelet ve keşif
- **Devam eden:** (yok)
- **Saha teslim standardı:** Tek uygulama, gömülü test dosyaları/hedefler, test düğmeleri, otomatik ortam bilgisi ve tek rapor. Kullanıcıya terminal komutu, ayar alanı veya doldurulacak şablon verilmez; yeni saha testleri de aynı uygulamaya eklenir.

## Ajan kuyruğu (sırayla, ilk `[ ]` alınır)

- [x] **0.4a** — `tp-netprobe` Linux binary'si ve tahtada çalıştırma kartı: `tools/etap-spike/dist/tp-netprobe` (CGO_ENABLED=0, linux/amd64) üreten `tools/etap-spike/build-netprobe.mjs` + `tools/etap-spike/NETPROBE-KART.md` (öğretmenin USB'den kopyalayıp çalıştıracağı 5 adımlık Türkçe talimat). Binary repoya commit edilmez (.gitignore).
- [x] **0.5** — Tauri deneme paketi (ROADMAP Adım 0.5); Debian 12 amd64 `.deb` ve temiz container kurulum testi tamamlandı.
- [x] **0.7a** — pdf.js deneme sayfası, Sahne geliştirme menüsü, gömülü worker/kaynaklar, 19 geçiş ölçümü ve saha paketi hazır (ROADMAP Adım 0.7, yalnız ajan kısmı; 0.7b kullanıcı ölçümü bekliyor).
- [x] **0.8** — Tek ayarsız saha uygulaması ve tek rapor; gerçek Debian 12/X11/WebKit açılışı, 20 sayfa/19 geçiş ve boş profilde Masaüstü'ne otomatik kayıt doğrulandı. Kullanıcıya yalnız tek `.deb` verilir; gerçek ETAP oturumu 0.8b'de beklenir.
- [x] **1.1** — Sunucu veri katmanı: WAL, gömülü sıralı migration, altı tablo ve ilişki kuralları; Windows ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli ön çalışma).
- [x] **1.2** — Tahta kaydı ve imza doğrulama: kalıcı kayıt/anahtar, Ed25519 middleware, 6 dk atomik replay önbelleği ve Cloudflare IP hız sınırı; Windows ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli).
- [x] **1.3** — Tahta enroll istemcisi: kimlik önce diskte, kayıt yanıtı atomik/0600, yeniden açılışta POST yok, kesinti sonrası aynı anahtarla tekrar; daemon entegrasyonu ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli).
- [ ] **D1** — Denetim düzeltmesi (rapor `docs/audits/2026-10-17-03.md` B-1). Dosyalar: `internal/board/daemon.go`, `internal/board/enroll.go`, `internal/board/*_test.go`. Yap: önce sunucu yokken `Run`'ın çıktığını gösteren **kırmızı test**; sonra enroll hatasında iç yeniden deneme döngüsü (1 sn → 60 sn üstel, ±%20 jitter, `ctx` iptalinde temiz çıkış); IPC sunucusu kayıttan bağımsız başlar (kayıt bitene kadar Sahne'ye `shell_offline`/kayıtsız durum); yalnız **yapılandırma hataları** (geçersiz URL/ad/kod, bozuk/uyuşmayan `server_key.json` veya kimlik) süreçten çıkar. HTTP 403 (yanlış aktivasyon kodu) kalıcı hata sayılır: tek açık log satırı, hızlı döngü yok. Yapma: systemd `StartLimit*`/`Restart` ile sorunu örtmek; yeniden kayıtta yeni kimlik üretmek. Kabul: kapalı sunucuda `Run` ≥ 3 deneme yapıp çıkmadan bekler, sonra açılan sahte sunucuya kayıt olur; IPC soketi kayıttan önce dinler; `ctx` iptalinde <1 sn döner; `go test -race ./internal/board/` geçer.
- [ ] **D2** — Denetim düzeltmesi (B-3). Dosyalar: `internal/server/authcache.go`, `internal/server/*_test.go`, `docs/SECURITY.md`. Yap: replay önbelleğini her istekte tam tarama yapmayacak hale getir (süre sırasına göre kuyruk/min-heap ile yalnız süresi dolanları at, ya da dakikada bir süpürme) — sınır ve fail-closed 503 davranışı aynen kalır; yeniden başlatma sonrası replay riskini kapat: imza zamanı sunucunun açılış anından önceyse istek reddedilir (istemci yeni zaman damgasıyla yeniden imzalayıp dener) — bu davranışı SECURITY.md §3'e yaz. Yapma: pencereyi büyütmek, sınırı kaldırmak. Kabul: 16384 kayıtla tek istek O(log n)/amorti; yeniden başlatma sonrası aynı imzalı istek reddedilir (test). **1.4 notu (B-4):** `SetMaxOpenConns(1)` nedeniyle long-poll beklerken DB bağlantısı veya işlemi tutulmaz; bu madde 1.4 açıldığında Yapma listesine eklenir.
- [ ] **D3** — Denetim aracı düzeltmesi (B-5). Dosya: yalnız `scripts/audit.mjs` satır 81 (korumalı dosya; bu tek satır için denetim raporu izin verir, başka satıra dokunma). Yap: `xit\(` → `\bxit\(` (ve `xdescribe` için de `\b`). Kabul: `process.exit(2)` içeren dosya artık "test atlama" diye işaretlenmez; `xit(` içeren geçici dosya hâlâ işaretlenir (geçici dosya testten sonra silinir).
- ⏸ **D4** — Sunucu anahtarını pakete sabitleme (B-2). **Kullanıcı kararı bekliyor; alma.** Taslak: `docs/audits/2026-10-17-03.md` → "D4 taslağı". Kullanıcı onaylarsa `[ ]` yapılır.
- ⛔ **Kapı 0** — kullanıcı onayı olmadan aşağısı başlamaz.
- [ ] 1.4 → 1.14 (ROADMAP Faz 1 sırasıyla; Kapı 0 onayından sonra bu listeye tek tek açılır).

## Kullanıcı kuyruğu (ajan yapamaz; ajan hazırlar ve hatırlatır)

- [ ] **0.2 / 0.3 altyapı** — Bağımsız TahtaPilot Go sunucusunun Tunnel/Worker yayını henüz doğrulanmadı. Talvora'da bulunan canlı adres başka uygulamaya ait; doğru hedefler geliştirici tarafından hazırlanıp pakete konur. Saha uygulamasında kullanıcıdan adres veya ayar istenmez.
- [ ] **0.8b — 0.4b / 0.6 / 0.7b tek saha oturumu** — Tek `.deb` ile **TahtaPilot Saha Testleri**'ni aç → **Tüm testleri başlat** → uygulamadaki dokunma/gözlem düğmelerini kullan → Masaüstü'nde otomatik oluşan tek raporu gönder. Terminal, örnek PDF, URL/ayar girişi ve elle doldurulacak belge yok. Gerçek ETAP doğrulaması bekleniyor.
- [ ] **D4 kararı (denetim 2026-10-17-03, B-2)** — Sunucu açık anahtarı tahtaya paketle mi gelsin (önerilen), yoksa ilk kayıtta ağdan öğrenme (TOFU) riski kabul mü edilsin? Karar verilince D4 açılır veya "Bilinen riskler"e yazılır.
- [ ] **Kapı 0 onayı** — `tools/etap-spike/RESULTS.md` → "Karar".

## Sabit bilgiler (kullanıcıdan)

- Okul: ilkokul; **her öğretmenin kendi tahtası var**, tahtalar paylaşılmaz (ADR 0005).
- Tahtalar: Pardus ETAP 23, **MEB sertifikalı internet**; birçok site engelli, **Cloudflare erişilebilir** (ADR 0006).
- MEB'den / okuldan izin istemek **mümkün değil**.
- Öğretmen telefonları **yalnız mobil veri** kullanır; MEB ağına bağlanmaz (AGENTS.md D9).
- Kullanıcının bir VPS'i var; erişim Cloudflare Named Tunnel ile.
- Ticari değil; yalnız bu okulda kullanılacak.
- Geliştirme ajanı: OpenAI Codex (masaüstü uygulaması, Windows).
- Tunnel adayı (Talvora, 2026-10-17): `https://tahta.taylansoylu.tech`; canlı yanıt `service=sahin-sevin-tahta`, yeni Go servisinin `product=tahtapilot` kimliği değil. Yalnız aday teşhisi; ürün backend'i olarak atanmadı.
- workers.dev adresi: Talvora kayıtlarında çalışan bir TahtaPilot yedeği doğrulanmadı; 0.3 açık.

## Günlük

### 2026-10-17 — Denetim 2026-10-17-03 (Claude): DÜZELTME GEREKLİ
- Aralık audit/2026-10-17-02..6e6a1be, 8 commit. Kural ihlali yok; 2 açık soru. Bulgular: B-1 YÜKSEK (daemon kayıt hatasında çıkıyor), B-2 YÜKSEK tasarım (TOFU sunucu anahtarı, kullanıcı kararı), B-3 DÜŞÜK (replay önbelleği), B-5 ORTA (audit.mjs sahte pozitif). Düzeltme fazı: D1–D3 Ajan kuyruğunda, D4 kararda. Rapor: `docs/audits/2026-10-17-03.md`.

### 2026-10-17 — Adım 1.3 tamamlandı: tahta kayıt istemcisi (Codex)
- `internal/board/enroll.go`: ilk ağ kayıt isteğinden önce `identity.LoadOrCreate` kimliği kalıcı yazar. Mevcut ortak HTTP kayıt tipleriyle POST yapılır; yalnız 200 + JSON + geçerli ve yerel açık anahtarın SHA-256 özetiyle eşleşen `boardId` kabul edilir. `boardId` ve sunucu açık anahtarı `TP_STATE_DIR/server_key.json` içine mevcut atomik dosya yardımcısıyla 0600 yazıldıktan sonra başarı döner. Kod/özel anahtar bu kayıtta yoktur.
- Geçerli kayıt yeniden açılışta, ağ veya aktivasyon kodu olmadan yüklenir ve enroll POST atlanır. Bozuk/uyuşmayan/aşırı büyük kayıt, kayıp/bozuk yerel kimlik ve Linux'ta yanlış izin veya symlink otomatik yenilenmez. Yanıt kaybı ve disk yazma hatası tamamlanmış kayıt sayılmaz; tekrar aynı kalıcı kimlikle yapılır. Sunucu hata gövdesi hata/log metnine alınmaz; kodu geri yansıtan 401 yanıtı da sızmaz.
- `Daemon.Run` kayıt tamamlanınca IPC'yi başlatır; yalnız kısaltılmış kimlik loglanır. Hizmetin ikinci açılışı yeniden enroll etmez. Kayıt sırasında normal iptal temiz çıkıştır; IPC başladıktan sonra kapanışta döngünün bitmesi beklenir. Long-poll/lease/davet/telefon işlevi uygulanmadı.
- Kayıt öncesi adres seçicisindeki HTTP 200 yanlış-pozitifliği testle yakalanıp düzeltildi: artık en çok 4096 bayt sağlık yanıtında `ok:true` + `product=tahtapilot` zorunlu. Başka uygulamaya aktivasyon POST'u gönderilmez. Sağlık/kayıt isteği yönlendirme izlemez; verilen istemci kopyalanır ve çağıranın ayarı değiştirilmez. Userinfo/yol/query/fragment içeren adres ve loopback dışı HTTP reddedilir. Sistem TLS güveni korunur; güvenilmeyen self-signed test sertifikası kabul edilmez. Uç nokta önceliği veya `TP_POLL_HOLD` değişmedi.
- Önce kırmızı testler, sonra kod: ilk kayıt/çevrimdışı yeniden açılış; sunucu kaydı alıp bağlantıyı kapattıktan sonra aynı anahtarla tekrar; yerel yazma hatası; yanlış/bozuk kimlik-kayıt; 401/429/503, bozuk/ek alanlı/büyük/yanlış türde yanıt; deadline; yönlendirme ve kod gizliliği; daemon iki açılış/normal iptal. Sağlık ürünü ve redirect regresyonları da önce kırmızıydı. `pnpm check --fast` geçti; tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` ve gerçek `tahtapilotd` derlemesi temiz. Aynı ayarlarla derlenen tahta test binary'si ağsız temiz `debian:12-slim` container'ında uid 65534 ile **19 ana / 28 alt test PASS**; Linux dosya izinleri/symlink kontrolleri dahil. Bu geliştirici kanıtıdır; ETAP/MEB saha kabulü değildir. Yeni bağımlılık, port veya ayrı saha uygulaması eklenmedi; mevcut HTTP sözleşmesi/fixture'lar ve korumalı dosyalar/Cargo.lock/glib risk notu değişmedi.
- **Sıradaki durum: Kapı 0 bekleniyor.** Kapı öncesinde izinli 1.1–1.3 bitti; 1.4 ve sonrası açılmadı. Kullanıcı kuyruğu: bağımsız sunucu/Tunnel/Worker yayını (0.2/0.3), mevcut tek saha uygulamasının oluşturduğu tek 0.8b raporu, ardından Kapı 0 kararı. Kullanıcıya yeni ayar/komut/test paketi verilmedi.

### 2026-10-17 — Adım 1.2 tamamlandı: tahta kaydı ve imza doğrulama (Codex)
- `POST /v1/board/enroll`: ortak JSON sözleşmesine göre aktivasyon kodu/açık anahtar/ad; kodun SHA-256 özetleri sabit-zaman karşılaştırılır. Kayıt SQLite'a yazıldıktan sonra `boardId` ve sunucu açık anahtarı döner. Aynı açık anahtarla yeniden deneme/yeniden başlatma aynı kimliği ve sunucu anahtarını korur; önceki ad/kayıt zamanı değişmez. Kod veya özel anahtar yanıtlanmaz/loglanmaz. Boş `TP_ACTIVATION_CODE` yeni kaydı kapatır; örnek env dosyası boş bırakıldı.
- `server.New` artık DB ve anahtarı açar, hata döndürür; main başarıdan sonra HTTP'yi başlatır ve kapanışta DB'yi kapatır. Sunucu anahtarı `TP_DB` yanındaki `server_key.json` içinde 0600; fsync edilmiş geçici dosya hard link ile mevcut anahtarın üzerine yazmadan yayımlanır. Eşzamanlı 8 açılış aynı anahtarı aldı. Bozuk anahtar, sembolik bağ ve Linux'ta hatalı izinler reddedilir.
- `invite`, `poll`, `events` uçları `internal/reqsign.Verify` ile korunur. Metot, escape edilmiş yol + ham query ve gövde baytları doğrulanır; sonraki işleyici gövdeyi ve kayıtlı tahta bağlamını alır. İmzasız/yanlış/±181 sn/tekrar 401; ±180 sn kabul edilir. Hatalı istek `last_seen_at` veya replay kaydı oluşturmaz. İşleyiciler geçerli imzadan sonra halen 501; long-poll/davet/telefon özelliği eklenmedi.
- Replay anahtarı `(board, sayısal TIME, ham imza)`; saat yazımı ve base64 padding-bit takma gösterimleri denetimi aşamaz. Mutex ile eşzamanlı 16 aynı isteğin yalnız biri geçti. 6 dakika son an dahil tutulur; 16.384 canlı kayıtta eskisini düşürmek yerine 503. Kayıt denemesi `CF-Connecting-IP` başına 5/dk; IPv4-mapped IPv6 normalize edilir, XFF/RemoteAddr kullanılmaz, eksik/bozuk CF başlığı ortak kova. IP yalnız geçici hash anahtarıdır; 4096 canlı kova sınırı vardır.
- Önce sözleşme ve kırmızı testler, sonra kod: `contracts/schema/enrollment.schema.json`, ortak 10 kabul/ret örneği, Go + TS tipleri/parser'ları. TS ayrıca prototipten devralınan alanları reddeder (regresyon önce kırmızı, sonra yeşil). Mevcut intent/state zarfı ve korumalı invalid fixture'lar değiştirilmedi; ortak HTTP örnekleri iki dilde ayrı test edilir. PROTOCOL/SECURITY/ARCHITECTURE ve sözleşme belgesi güncellendi.
- Windows sunucu testleri **17 ana / 18 alt test**; CGO'suz Linux/amd64 gerçek test binary'si ağsız temiz `debian:12-slim` container'ında uid 65534 ile **18 ana / 20 alt test PASS** (ek Linux izin/symlink kontrolleri dahil). HTTP üzerinden kayıt, yeniden başlatma, gövde/query değişikliği, gövde sınırları, hız sınırı/pencere sıfırlama, cache doluluğu/TTL ve anahtar gizliliği kapsanır. TS protokol paketi **31 test** geçti. `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` ve gerçek sunucu derlemesi temiz. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- Geliştirici testidir; VPS/Cloudflare/ETAP değişikliği yapılmadı. Yeni runtime bağımlılığı, port veya saha paketi eklenmedi. Korumalı dosyalar, Cargo.lock ve kabul edilmiş glib risk notu değişmedi. **Sıradaki ajan işi 1.3 — tahta enroll istemcisi**; Faz 0/Kapı 0 ve tek uygulamanın 0.8b saha raporu halen açık.

### 2026-10-17 — Adım 1.1 tamamlandı: sunucu veri katmanı (Codex)
- `internal/server/store/`: `Open(ctx, path)` kalıcı SQLite dosyasını açar, üst dizin/dosyayı oluşturur, WAL modunu doğrular ve gömülü `0001_init.sql` şemasını kurar. Şema yalnız ROADMAP'teki `boards`, `devices`, `invites`, `pairings`, `leases`, `queue` tablolarıdır. Öğrenci/IP/materyal içeriği kolonu ve ORM yoktur. HTTP uçlarına bağlama sonraki adımdadır.
- Tek bağlantılı havuz; her fiziksel bağlantıda foreign key, 5 sn busy timeout ve `synchronous=FULL`. Lease cihazı aynı tahtaya ait olmak zorundadır, tahta başına tek etkin lease ve tahta başına benzersiz pozitif kuyruk sırası DB tarafından korunur. Biten lease yeni lease'i engellemez.
- Sıralı/boşluksuz migration dosyaları ile `PRAGMA user_version` tek transaction'dadır. Yeniden çalıştırma no-op; bozuk migration veri/şema/sürüm değişikliğini geri alır, yeni sürümlü veritabanını eski kod açmaz. `ARCHITECTURE.md` veri katmanı davranışını ve kullanımını açıklar.
- İzinli `modernc.org/sqlite` **v1.60.1** ve sürücünün kendi `modernc.org/libc` **v1.77.1** bağımlılığı kilitlendi. Sürücünün minimum gereksinimi nedeniyle `go.mod` / README Go **1.26+** oldu; yerel Go 1.27.1 ile doğrulandı. `go.sum` eklendi; başka doğrudan runtime paketi yok.
- Önce test: `Open` yokken kırmızı. `go test -v ./internal/server/store` → **8 ana test / 15 alt test geçti**: boş DB ve tam kolon listesi, yeniden açılışta altı tablonun verileri + aynı şema sürümü, ilişki/tek lease/tahta başına sıra kuralları, yenilenen bağlantı ayarları, hatalı yol/bozuk DB/iptal, migration sırası/no-op/rollback/yeni DB sürümünü reddetme.
- `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` temiz; aynı ayarlarla derlenen gerçek test binary'si ağsız temiz `debian:12-slim` container'ında **uid 65534** ile çalıştırıldı: aynı **8 ana / 15 alt test PASS**. Geliştirici testidir; ETAP saha kanıtı değildir. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.** Korumalı dosyalar ve Cargo.lock değişmedi.
- **Sıradaki ajan işi 1.2 — tahta kaydı ve imza doğrulama**. Faz 0/Kapı 0 açık; tek uygulamadaki 0.8b saha raporu ve bağımsız sunucu yayını bekleniyor.

### 2026-10-17 — Kullanıcı önceliği 0.8: tek ayarsız saha uygulaması tamamlandı (Codex)
- Kullanıcının talimatı kalıcı standart yapıldı: tek uygulama/kurulum, test düğmeleri, gömülü örnek/hedefler, otomatik ortam ve tek rapor; sonraki saha testleri de aynı merkeze eklenir. STATUS + CONVENTIONS + ROADMAP güncellendi. Eski ayrı paket/terminal/örnek PDF/elle tablo akışları saha belgelerinden kaldırıldı; önceki Günlük kayıtları tarihçe olarak korundu.
- Sahne'nin yalnız saha derlemesinde **TahtaPilot Saha Testleri** merkezi açılır. Ortam ve ağ ölçümü aynı `.deb` içindeki CGO'suz Linux/amd64 `tp-netprobe` yardımcısı ile; pencere/dokunmatik gerçek stage/handle pencereleriyle; PDF paketteki standart 20 sayfalık metin/görsel örnek ve yerel pdf.js worker ile yapılır. Normal üretim derlemesi saha/PDF modüllerini içermez. İş mantığı Go/TS'de; Rust yalnız sabit yardımcı, pencere ve dosya erişimi köprüsüdür. Yeni bağımlılık/port/sürekli hizmet eklenmedi.
- Her sonuç aynı Markdown + yapılandırılmış JSON raporuna girer; yerel kullanıcı yetkisiyle Masaüstü'ne otomatik kaydedilir. XDG Masaüstü ayarı yoksa `home/Desktop` kendiliğinden oluşturulur. Yeniden açılışta yarım test başarı sayılmaz. Fare/eksik pencere boyutu/eksik gözlem dokunmatik kabulü sayılmaz. Fiziksel adımlar uygulama içindeki düğmelerle kaydedilir; kullanıcı belge düzenlemez.
- Talvora ile Hostinger VPS ve mevcut Cloudflare kaydı okundu (VPS'te değişiklik/SSH yapılmadı). `https://tahta.taylansoylu.tech/healthz` canlı yanıtı `service=sahin-sevin-tahta`; yeni Go servisinin `product=tahtapilot` kimliği değil. Gerçek Go ölçümü de HTTP 200 + `wrong_product` verdi. Bu yalnız aday teşhisidir; başka proje backend bağımlılığı yapılmadı, yanlış serviste hold/WS denenmez. Doğrulanmış workers.dev yedeği bulunamadı. Gerçek sunucu yayını ve Kapı 0 ağ kabulü halen açık; öğretmenden ayar istenmez.
- Önce kırmızı testler, sonra uygulama: Sahne **8/8 test**, yeni Go alanı ve TLS/HTTP1 regresyonu temiz. Üç gerçek Vite derlemesi normal/spike/saha ayrımını ve gömülü worker/font/CMap/decoder SHA-256 eşleşmesini doğrular. Gerçek PDF parse testi 20 sayfa ve sayfa numarasını kontrol eder; pencere kanıtı, yarım raporu geri yükleme ve GTK ilk açılış sırası kapsanır. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.** Ek saha özelliği `cargo check --features field-tests` ve paket testinin strict TypeScript kontrolü geçti.
- Gerçek Linux açılışında bulunan iki hata düzeltildi: gizli/henüz gerçekleşmemiş GTK penceresinde input shape değiştirmek Tao panic üretiyordu; pencere önce gösterilip ardından girdi ayarı uygulanır, gizliyken API çağrılmaz. Go DefaultTransport klonu ALPN'de h2 bırakıp HTTP1 parser'ına HTTP2 çerçevesi getiriyordu; sistem güveni korunarak açık HTTP1 ALPN kullanılır. İki davranışın da regresyon testi var.
- `pnpm exec vitest run tools/etap-spike/saha/package.test.ts` → **1/1 gerçek paket entegrasyonu geçti (7,13 sn; önbellekli imaj)**. Temiz Debian 12 tabanında kurulum/`ldd`, uygulama menü kaydı, yetkisiz ve Masaüstü ayarı/klasörü olmayan kullanıcıda gerçek Tauri → Go → WebKit → tek dosya akışı doğrulandı. Üç pencere anlık görüntüsü, 20 sayfa/19 geçiş, rapordaki PDF SHA-256 alanı ve `purpose=developer-selftest` doğrulandı. Son Xvfb örneğinde en uzun geçiş **114 ms**; fiziksel pencere/dokunmatik sonucu bilerek üretilmedi. Bu geliştirici kanıtıdır, ETAP kabulü değildir.
- Tek `.deb`: **8.257.056 bayt**, SHA-256 `b31c14dabccdecab78a5457a1f0999b614214f84fba1ccdbffcab400dbef58b2`. Binary/checksum/derleme bilgisi ve gerçek kurulum/GUI/rapor kanıtları `tools/etap-spike/dist/field-app/` içinde Git dışında. Kullanıcıya tek indirilebilir uygulama olarak teslim edilir. Tarayıcıda dört kart, tek başlatma/rapor akışı, **0 düzenlenebilir ayar alanı** ve temiz konsol doğrulandı.
- **Sıradaki ajan işi 1.1 — sunucu veri katmanı** (Kapı 0 beklerken izinli). Kullanıcı tarafında tek 0.8b oturumu: uygulamayı aç, test düğmelerini kullan, oluşan tek raporu gönder. 0.4b/0.6/0.7b ve Kapı 0 gerçek saha kanıtını bekliyor. Korumalı dosyalar, kabul edilmiş glib risk satırı ve Cargo.lock değiştirilmedi.

### 2026-10-17 — Adım 0.7a tamamlandı (Codex)
- `tools/etap-spike/pdf/`: yerel PDF seçimi, sıralı canvas çizimi, önceki/sonraki, 20 sayfalık toplu ölçüm ve rapor indirme. İlk çizim dışlanır; 1→2 … 19→20 geçişleri sayfa isteğinden canvas render + sonraki boyama fırsatına kadar ölçülür. Her geçiş için sınır kesin olarak `< 300 ms`; başarısız/üst üste çizim ölçüme girmez.
- Sahne geliştirme menüsü mevcut stage penceresini açar; kapatınca önceki sahne/girdi davranışı geri gelir. PDF adaptörü `apps/sahne/src/dev/` içinde; protokole niyet veya ürün içerik özelliği eklenmedi. Faz 0 denemesi için `pdfjs-dist` 6.4.299 yalnız Sahne bağımlılıklarına kilitlendi. Normal üretim çıktısında PDF modülü/worker/kaynaklar yok; `VITE_ETAP_SPIKE=1` deneme paketi üretir.
- Legacy PDF.js ve aynı sürüm worker; CMap, standart font, decoder ve lisanslar yerel pakette. CSP değiştirilmedi; Wasm / OffscreenCanvas kapalı. Türkçe deneme metinleri `packages/theme/src/strings.ts` içinde, 32 px tahta metni ve en az 64 px dokunma hedefleriyle. Rapor PDF adı/içeriğini içermez.
- Önce test: `probe.ts` yokken test kırmızıydı. Sonra Sahne testleri **4/4 geçti**: ilk çizimi dışlama, kesin süre sınırı, hata sonrası yeniden deneme, eşzamanlı çizim kilidi/sayfa sınırları; iki gerçek Vite derlemesinde normal çıktının ayrılması ve tüm yerel kaynakların SHA-256 eşleşmesi. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- Paketlenmiş üretim çıktısı Tauri CSP'siyle Chromium'da doğrulandı: yerel 20 sayfalık hafif fixture, önceki/sonraki, 19 geçiş, rapor indirme, bozuk PDF'den toparlanma, üç sayfalık PDF'de toplu ölçümün kapanması ve çizim sırasında çıkış. Son 1920×1080 ölçümde, yüklü PDF ile tarayıcı bağlantısı kapatılarak 19 geçiş tamamlandı; en uzun/p95 **51,0 ms**. Geçerli PDF akışında konsol hatası yok. Bu masaüstü/önceden yüklenmiş fixture kanıtıdır; gerçek ETAP veya soğuk çevrimdışı açılış kabulü değildir.
- Deneme menüsü açık Debian 12 amd64 `.deb` üretildi: **5.189.294 bayt**, SHA-256 `6581fd5eb87ea4c4c0a60f0c75bd09a17067f235d2ee2ee2a8886ba3ef30e82b` (bağımsız `Get-FileHash` ile eşleşti). Ayrı temiz `debian:12-slim` container'ında checksum, `apt install`, paket durumu, `ldd` ve binary içindeki güncel PDF chunk/worker/font yolları doğrulandı: `PDF_SPIKE_CLEAN_INSTALL_AND_EMBEDDED_ASSETS_OK`. İlk ek font kontrolünde eski `FoxitSans.pfb` adı arandı; v6'nın gerçek `LiberationSans-Regular.ttf` yolu ile bütün kurulum kontrolü yeniden çalıştırılıp geçti.
- Binary, checksum, `build-info.txt`, derleme ve kurulum günlükleri Git dışında `tools/etap-spike/dist/pdf-sahne/` içinde. Saha kartı, yeniden kurulum (`--reinstall`) ve internet kapalı ölçüm adımları `pdf/README.md` ile üst README §C'de. Komutlar masaüstü kullanıcı oturumundan çalıştırıldı; korumalı dosyalar/Cargo.lock değişmedi.
- ROADMAP 0.7 `[~]`, 0.7a `[x]`; **0.7b ve Kapı 0 kullanıcı/saha doğrulaması bekliyor**. Sıradaki ajan işi: **1.1 — sunucu veri katmanı** (Kapı 0 beklerken açıkça izinli ön çalışma).

### 2026-10-17 — Adım 0.5 tamamlandı (Codex)
- `tools/etap-spike/build-sahne.sh`: Windows'tan Docker ile çağrılan Debian 12 amd64 derlemesi. Node 26.11.1, pnpm 12.10.1, Rust 1.99.0; kaynak salt okunur bağlanır, Linux dosya sistemine kopyalanır. Windows bağımlılık klasörleri yeniden kullanılmaz; önbellekler `tahtapilot-sahne-cache` Docker volume'undadır.
- `pnpm install --frozen-lockfile` ve `pnpm --filter @tahtapilot/sahne tauri build --bundles deb -- --locked` ile `TahtaPilot Sahne_0.0.0_amd64.deb` üretildi (2.317.412 bayt). Paket adı `tahta-pilot-sahne`, sürüm `0.0.0`, mimari `amd64`.
- Önce test: betik yokken entegrasyon testi 127 ile kırmızıydı. Sonra `pnpm exec vitest run tools/etap-spike/build-sahne.test.ts` → **1 entegrasyon testi geçti (533,16 sn)**. Gerçek derleme, SHA-256, ayrı temiz `debian:12-slim` container'ında `apt install`, kurulu paket durumu ve `ldd` doğrulandı; `CLEAN_DEBIAN_INSTALL_OK`. Cargo/pnpm kilit dosyalarının SHA-256 değerleri değişmedi.
- Paketin SHA-256 değeri bağımsız `Get-FileHash` ile de doğrulandı: `7d6a0a30901e9e6938847864460a37654e6bf862425beb3cd92862eeed20086f`. Paket, checksum, `build-info.txt`, `build.log` ve `install.log` mevcut `.gitignore` kapsamındaki `dist/sahne/` içinde; binary commit edilmez.
- `bash -n` ve yeni testin strict TypeScript kontrolü geçti. Tam `pnpm check` → guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check temiz; son satır **Hepsi geçti.** Komutlar masaüstü kullanıcı oturumundan çalıştırıldı.
- README §B'ye Windows Docker çağrısı, entegrasyon kapısı, tahta kurulum adımları ve saha kanıtı akışı eklendi. Adım 0.6 gerçek tahta/pencere doğrulaması kullanıcı kuyruğunda bekliyor; Kapı 0 kapanmadı.
- Sıradaki ajan işi: **0.7a — pdf.js deneme sayfası**.

### 2026-10-17 — Adım 0.4a tamamlandı (Codex)
- `build-netprobe.mjs`, çağrıldığı klasörden bağımsız olarak `CGO_ENABLED=0`, `GOOS=linux`, `GOARCH=amd64` ile gerçek Go binary'sini üretir; SHA-256 dosyası ve beş adımlık Türkçe kartla USB paketi `tools/etap-spike/dist/` içinde hazırlanır. Bu klasör mevcut `.gitignore` kuralıyla commit dışında kalır.
- Önce test: derleme betiği yokken entegrasyon testi kırmızıydı. Sonra `pnpm exec vitest run tools/etap-spike/build-netprobe.test.ts` → **2 test geçti**: dış klasörden / ters hedef ortam değişkenleriyle Linux ELF64 amd64 çıktısı, Go build ayarları ve SHA-256; başarısız Go derlemesinin hata kodu ve eski checksum'ı koruması.
- `go version -m` → `GOOS=linux`, `GOARCH=amd64`, `CGO_ENABLED=0`; bağımsız `Get-FileHash` ile SHA-256 eşleşti: `a28b5b6aae2fd8fe26bebd7d9899f215bfb42de54c32930000531f81fda820cc`.
- Tam `pnpm check` → guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check temiz; son satır **Hepsi geçti.** Komutlar masaüstü kullanıcı oturumunda çalıştırıldı.
- ROADMAP 0.4a tamamlandı; Adım 0.4 bütünü `[~]`, 0.4b kullanıcı/saha doğrulaması bekliyor. Gerçek MEB ölçümü yapılmadı; uç nokta sırası ve `TP_POLL_HOLD` değiştirilmedi.
- Sıradaki ajan işi: **0.5 — Tauri deneme paketi**. Kullanıcıdan: Adım 0.2 / 0.3 adresleri hazır olunca kartı tahtada çalıştırıp `rapor.md` getir.

### 2026-10-17 — Denetim 2026-10-17-02 (Claude): TEMİZ
- Aralık `audit/2026-10-17..1db743b` (1 commit). Otomatik tarama 0 bulgu; el ile inceleme: DEVAM PROTOKOLÜ §3'e uygun, kuyruk değişmedi, STATUS güncel, iki remote eşit, noreply kimlik.
- `pnpm check` kullanıcı oturumunda bağımsız olarak doğrulandı: Hepsi geçti.
- Kök neden: ilk `pnpm install` iskeleti kuran tarafından SYSTEM hesabıyla çalıştırılmıştı. Önlem: AGENTS.md §6.17.
- `denetim-kiti` birleştirildi: `scripts/audit.mjs`, `docs/AUDIT.md`, korumalı dosyalar (§6.15–16). Sonraki denetim `audit/2026-10-17-02`'den başlar.

### 2026-10-17 — Başlangıç kontrolü onarıldı (Codex)
- İlk `pnpm check --fast`: Go kontrolleri geçti; contracts, tsc ve vitest `EPERM` / `ERR_INVALID_PACKAGE_CONFIG` ile başarısız oldu. pnpm deposu SYSTEM profilindeydi; hard link dosyalarının izinleri yalnız SYSTEM / Administrators erişimi taşıyordu.
- `pnpm-workspace.yaml` içine `packageImportMethod: copy` eklendi; `docs/CONVENTIONS.md` içine neden ve onarım komutu yazıldı. pnpm 12 bu ayarı workspace YAML dosyasından okuyor (`pnpm config get packageImportMethod` → `copy`).
- Bağımlılıklar ilk kurulumu yapan hizmet hesabından `pnpm install --force --frozen-lockfile` ile yeniden kuruldu. Kilit dosyası ve bağımlılık sürümleri değişmedi.
- Doğrudan `node` ile `node_modules/ajv/package.json` okuma önce `EPERM`, sonra 4405 karakter: normal geliştirme oturumunda erişim doğrulandı. Dosya artık proje klasörünün kullanıcı izinlerini taşıyor.
- Tam `pnpm check`: guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check geçti; son satır **Hepsi geçti.**
- DEVAM PROTOKOLÜ §3 gereği bu oturum başlangıç kontrolünün onarımına ayrıldı; ajan kuyruğu değiştirilmedi. Sıradaki: **0.4a — tp-netprobe Linux binary'si ve tahtada çalıştırma kartı**.

### 2026-10-17 — Temel atıldı (Claude)
- v0.1 (.NET/Avalonia) `legacy/v0.1` dalında ve `v0.1-legacy` etiketinde korundu.
- `main` sıfırdan kuruldu: belgeler, sözleşmeler, Go iskeleti, TS paketleri, Kumanda/Sahne iskeletleri, varlık paketi. Adım 0.1 tamamlandı.
- Gitea (`origin`) ve GitHub (`github`, private) depoları oluşturuldu ve eşitlendi; commit e-postaları noreply'a çevrildi.
- `pnpm check` tam hali geçti: guards · gofmt · go vet · go test (6 paket) · contracts (ajv) · tsc · vitest 110 test · cargo check. Ek: iki uygulamanın üretim derlemesi ve `tp-netprobe` yerel uçtan uca denemesi başarılı.

## Bilinen riskler (kabul edildi)

- **GHSA-wrw7-89jp-8q8g** (Dependabot #1, orta): `glib` 0.18.5, `apps/sahne/src-tauri/Cargo.lock`. Zincir: tauri 2.12.4 → wry 0.57 → gtk 0.18 → glib 0.18; düzeltme glib ≥ 0.20 ister, Tauri henüz desteklemiyor. Kodumuz `glib::VariantStrIter` kullanmıyor. **Yapma:** glib/gtk sürümünü elle yükseltme, `[patch]` ekleme. **Yap:** her faz kapısında `cargo update -p tauri` sonrası `cargo tree -i glib` ile kontrol et; Tauri gtk ≥ 0.20'ye geçince güncelle ve bu satırı sil. (Denetim 2026-10-17-02)

## Açık sorular

- (Denetim 2026-10-17-03, K-5) Adım 0.8 "tek ayarsız saha uygulaması" ve "Saha teslim standardı" ROADMAP'te yok; kullanıcı bunu Codex'e açıkça söyledi mi? Evetse ROADMAP'e kalıcı olarak eklenecek.
- (Denetim 2026-10-17-03, K-6) Codex Talvora ile VPS/Cloudflare kayıtlarını okudu (değişiklik yok). Kural önerisi: altyapıyı okumak serbest, **değiştirmek yasak** — kullanıcı onaylarsa AGENTS.md'ye eklenecek.

- Bağımsız Go TahtaPilot sunucusu için doğrulanmış Tunnel/Worker uçları henüz yok. Mevcut adayın başka uygulamaya ait olduğu Talvora ve gerçek Go ölçümüyle kanıtlandı. Ağ testi bunu `wrong_product` olarak raporlar; doğru servis yayımlandıktan sonra hedefleri geliştirici günceller. Öğretmene ayar yaptırılmaz; Kapı 0 ağ kabulü henüz verilemez.
