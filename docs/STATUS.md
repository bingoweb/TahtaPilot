# Durum

> DEVAM PROTOKOLÜ (AGENTS.md) bu dosyayı okur ve günceller. En yeni bilgi en üstte.

## Şu an

- **Aktif faz:** Faz 0 — İskelet ve keşif
- **Devam eden:** (yok)

## Ajan kuyruğu (sırayla, ilk `[ ]` alınır)

- [ ] **0.4a** — `tp-netprobe` Linux binary'si ve tahtada çalıştırma kartı: `tools/etap-spike/dist/tp-netprobe` (CGO_ENABLED=0, linux/amd64) üreten `tools/etap-spike/build-netprobe.mjs` + `tools/etap-spike/NETPROBE-KART.md` (öğretmenin USB'den kopyalayıp çalıştıracağı 5 adımlık Türkçe talimat). Binary repoya commit edilmez (.gitignore).
- [ ] **0.5** — Tauri deneme paketi (ROADMAP Adım 0.5).
- [ ] **0.7a** — pdf.js deneme sayfası (ROADMAP Adım 0.7, yalnız ajan kısmı; ölçümü kullanıcı yapar).
- [ ] **1.1** — Sunucu veri katmanı (Kapı 0 beklerken izinli ön çalışma; sahadan bağımsız).
- [ ] **1.2** — Tahta kaydı ve imza doğrulama (Kapı 0 beklerken izinli).
- [ ] **1.3** — Tahta enroll istemcisi (Kapı 0 beklerken izinli).
- ⛔ **Kapı 0** — kullanıcı onayı olmadan aşağısı başlamaz.
- [ ] 1.4 → 1.14 (ROADMAP Faz 1 sırasıyla; Kapı 0 onayından sonra bu listeye tek tek açılır).

## Kullanıcı kuyruğu (ajan yapamaz; ajan hazırlar ve hatırlatır)

- [ ] **0.2** — VPS + Cloudflare Named Tunnel (`infra/vps/README.md`). Çıkan alan adını aşağıya yaz.
- [ ] **0.3** — workers.dev yönlendiricisini yayınla (`infra/edge-forwarder`).
- [ ] **0.4b** — Tahtada `tp-netprobe` çalıştır, raporu `tools/etap-spike/RESULTS.md` §A'ya koy. (0.4a'dan sonra)
- [ ] **0.6** — Tauri deneme paketini tahtaya kur, §B listesini doldur. (0.5'ten sonra)
- [ ] **0.7b** — pdf.js ölçümü tahtada. (0.7a'dan sonra)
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
