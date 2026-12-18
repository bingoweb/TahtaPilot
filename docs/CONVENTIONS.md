# Kod Kuralları

## Genel
- Küçük, odaklı dosyalar. 400 satırı geçen dosya bölünmeli.
- Yorum "neden"i anlatır, "ne"yi değil.
- Kodda yorum, tanımlayıcı, log: İngilizce. Kullanıcı metni: Türkçe ve yalnız `packages/theme/src/strings.ts`.

## Go
- `gofmt`, `go vet` temiz. Paket adları tek kelime, küçük harf.
- Hata: `fmt.Errorf("...: %w", err)`; sentinel hatalar `var ErrX = errors.New(...)`. `panic` yalnız programcı hatası için.
- Log: `log/slog`, JSON handler, anahtar-değer. Kişisel veri loglanmaz (`docs/SECURITY.md` §7).
- `context.Context` ilk parametre; her ağ çağrısında zaman aşımı.
- Global değişken yok (sabitler hariç). Bağımlılıklar yapıcıyla verilir.
- Test: tablo güdümlü, `t.Parallel()` uygun yerde, `httptest` ile HTTP. Dosya sistemi için `t.TempDir()`.
- Platforma özel kod: `_linux.go` / `_other.go` + build tag.

## TypeScript
- Bağımlılıklar `pnpm-workspace.yaml` içindeki `packageImportMethod: copy` ile kurulur. Windows'ta SYSTEM hesabının pnpm deposundan gelen hard link'ler yalnız SYSTEM / Administrators erişimi taşıyabilir; kopyalama proje klasörünün izinlerini korur. pnpm 11 ve sonrası bu ayarı `.npmrc` dosyasından okumaz ([pnpm ayarları](https://pnpm.io/settings)).
- Eski kurulumda `EPERM` / `ERR_INVALID_PACKAGE_CONFIG` görülürse aynı kurulum hesabından `pnpm install --force --frozen-lockfile` çalıştır, sonra normal geliştirme oturumunda `pnpm check` ile doğrula. Kilit dosyasını veya bağımlılık sürümlerini değiştirme.
- `strict: true`, `noUncheckedIndexedAccess: true`. `any` yasak; dış veri `unknown` olarak girer ve doğrulanır.
- ESM, `import type` tip importlarında.
- React: fonksiyon bileşen, hook. Sınıf bileşen yok. Global durum kütüphanesi yok.
- Stil: bileşen yanında `.css`, yalnız `--tp-*` CSS değişkenleri (tema). Satır içi stil yalnız dinamik konum/boyut için.
- Test: Vitest; reducer'ın her niyet tipi için en az bir başarı ve bir ret testi.

## Rust (`board/`, `server/`)
- Tahta yazılımının tamamı `board/` (ADR 0019), sunucu `server/` (ADR 0023) içindedir; iş mantığı Rust'tadır.
- Sunucunun uçtan uca sınamaları (`server/tahtapilot-sunucu/tests/api`) gerçek programı başlatır ve ona tahta, telefon ve bilgisayar gibi davranır. `TP_TEST_SERVER=<program>` ile aynı sınamalar başka bir derlemede çalışır.
- `cargo fmt`, `cargo clippy -D warnings` ve `cargo test` `pnpm check` içindedir; çalışma alanının dışından dosya okuyan sınama yazılmaz.

## Saha teslimi (kullanıcının kalıcı talimatı, 2026-10-17)

- Öğretmene tek uygulama ve tek kurulum dosyası verilir. Ağ, PDF, pencere ve sonraki tüm saha testleri aynı **TahtaPilot Saha Testleri** merkezine eklenir.
- Hedef adresleri ve test dosyaları geliştirici tarafından hazırlanıp pakete gömülür. Kullanıcıya terminal komutu, ayar/token/URL alanı veya doldurulacak Markdown şablonu bırakılmaz.
- Ortam/model/tarih otomatik okunur; testler düğmelerle çalışır. Fiziksel dokunma ve görsel gözlem gerekiyorsa yalnız uygulama içindeki kısa kontrollerle kaydedilir. Otomatik ölçülemeyen bir şey geçti diye işaretlenmez.
- Her test aynı rapora yazılır ve Masaüstü'ne otomatik kaydedilir. Kullanıcı bu tek dosyayı gönderir. Yarım kalan, başarısız ve geliştirici/tarayıcı ölçümleri açıkça ayırt edilir.
- Yeni testin kodu/testi, aynı merkezdeki kartı, rapor sonucu ve gerçek tek paket doğrulaması birlikte tamamlanır. Ayrı saha uygulaması veya manuel yapılandırma akışına geri dönülmez.

## Sözleşme değişikliği sırası
1. `contracts/schema/*.json`
2. `contracts/fixtures/` (geçerli + geçersiz örnek)
3. `packages/protocol` + `board/crates/tp-protocol`
4. `docs/PROTOCOL.md`
5. `pnpm check`
