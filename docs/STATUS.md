# Durum

> DEVAM PROTOKOLÜ (AGENTS.md) bu dosyayı okur ve günceller. En yeni bilgi en üstte.

## Şu an

- **Aktif faz:** Faz 0 — İskelet ve keşif
- **Devam eden:** (yok)

## Ajan kuyruğu (sırayla, ilk `[ ]` alınır)

- [x] **0.4a** — `tp-netprobe` Linux binary'si ve tahtada çalıştırma kartı: `tools/etap-spike/dist/tp-netprobe` (CGO_ENABLED=0, linux/amd64) üreten `tools/etap-spike/build-netprobe.mjs` + `tools/etap-spike/NETPROBE-KART.md` (öğretmenin USB'den kopyalayıp çalıştıracağı 5 adımlık Türkçe talimat). Binary repoya commit edilmez (.gitignore).
- [x] **0.5** — Tauri deneme paketi (ROADMAP Adım 0.5); Debian 12 amd64 `.deb` ve temiz container kurulum testi tamamlandı.
- [x] **0.7a** — pdf.js deneme sayfası, Sahne geliştirme menüsü, gömülü worker/kaynaklar, 19 geçiş ölçümü ve saha paketi hazır (ROADMAP Adım 0.7, yalnız ajan kısmı; 0.7b kullanıcı ölçümü bekliyor).
- [ ] **1.1** — Sunucu veri katmanı (Kapı 0 beklerken izinli ön çalışma; sahadan bağımsız).
- [ ] **1.2** — Tahta kaydı ve imza doğrulama (Kapı 0 beklerken izinli).
- [ ] **1.3** — Tahta enroll istemcisi (Kapı 0 beklerken izinli).
- ⛔ **Kapı 0** — kullanıcı onayı olmadan aşağısı başlamaz.
- [ ] 1.4 → 1.14 (ROADMAP Faz 1 sırasıyla; Kapı 0 onayından sonra bu listeye tek tek açılır).

## Kullanıcı kuyruğu (ajan yapamaz; ajan hazırlar ve hatırlatır)

- [ ] **0.2** — VPS + Cloudflare Named Tunnel (`infra/vps/README.md`). Çıkan alan adını aşağıya yaz.
- [ ] **0.3** — workers.dev yönlendiricisini yayınla (`infra/edge-forwarder`).
- [ ] **0.4b** — USB paketi hazır: `tools/etap-spike/dist/`. Adım 0.2 / 0.3 adresleri hazır olunca [beş adımlık kartla](../tools/etap-spike/NETPROBE-KART.md) tahtada `tp-netprobe` çalıştır, raporu tarih ve tahta modeliyle `tools/etap-spike/RESULTS.md` §A'ya koy. Kullanıcı/saha doğrulaması bekliyor.
- [ ] **0.6** — Paket hazır: `tools/etap-spike/dist/sahne/`. `.deb` ve `.deb.sha256` dosyalarını tahtaya kopyala, `tools/etap-spike/README.md` §B'ye göre kur ve pencere listesini tarih / tahta modeli / fotoğraf veya videoyla `RESULTS.md` §B'ye işle. Kullanıcı/saha doğrulaması bekliyor.
- [ ] **0.7b** — Deneme menüsü açık paket hazır: `tools/etap-spike/dist/pdf-sahne/`. [Ölçüm kartına](../tools/etap-spike/pdf/README.md) göre gerçek tahtada internet kapalıyken temsili 20 sayfalık PDF ile 19 geçişi ölç; raporu tarih / tahta modeli / ekran kanıtıyla `RESULTS.md` §C'ye koy. Kullanıcı/saha doğrulaması bekliyor.
- [ ] **Kapı 0 onayı** — `tools/etap-spike/RESULTS.md` → "Karar".

## Sabit bilgiler (kullanıcıdan)

- Okul: ilkokul; **her öğretmenin kendi tahtası var**, tahtalar paylaşılmaz (ADR 0005).
- Tahtalar: Pardus ETAP 23, **MEB sertifikalı internet**; birçok site engelli, **Cloudflare erişilebilir** (ADR 0006).
- MEB'den / okuldan izin istemek **mümkün değil**.
- Öğretmen telefonları **yalnız mobil veri** kullanır; MEB ağına bağlanmaz (AGENTS.md D9).
- Kullanıcının bir VPS'i var; erişim Cloudflare Named Tunnel ile.
- Ticari değil; yalnız bu okulda kullanılacak.
- Geliştirme ajanı: OpenAI Codex (masaüstü uygulaması, Windows).
- Tunnel alan adı: _(0.2'de yazılacak)_
- workers.dev adresi: _(0.3'te yazılacak)_

## Günlük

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

- (yok)
