# ADR 0026: Sayfalar Preact'e, araçlar Rust'a geçer

- Tarih: 2026-12-19
- Durum: kabul edildi (kullanıcı kartları, 2026-12-19). Aynı gün sahibi mimariyi güncel kaynaklarla yeniden araştırttı; araştırmadan sonra 3. madde değişti (Leptos yerine Preact), 1. madde aynı kaldı.
- Değiştirdiği: ADR 0025 madde 2 (yönetim ekranının React ile çizilmesi), AGENTS.md §3 izin listesi

## Bağlam

Tahta ve sunucu tamamen Rust'tır. TypeScript üç yerde kalmıştı: öğretmenin telefon sayfası ile laboratuvar sayfası, bilgisayardaki yönetim ekranı, geliştirme ve yayın betikleri. Sahibi bu bölümlerin daha modern, daha hızlı ve profesyonel karşılıklarıyla değiştirilmesini istedi ve dört kartta seçimini yaptı.

## Karar

1. **Telefon sayfası ve laboratuvar sayfası Preact ile çizilir.** Dil TypeScript, derleyici Vite olarak kalır. Sayfa öğretmenin kendi mobil verisiyle iner ve her telefonun tarayıcısında çalışmak zorundadır; burada kazanç kitaplığın küçülmesidir. Rust'tan derlenen bir sayfa (WASM) bu iki ölçüte uymaz.
   - `preact/compat` kullanılmaz: kanca ve tipler doğrudan `preact` ve `preact/hooks`'tan gelir.
   - Metin kutuları `onInput` dinler. Süzülen bir kutu (eşleştirme kodu) süzülmüş değeri kutuya kendisi yazar, çünkü değişmeyen durum sayfayı yeniden çizmez.
   - Sonradan açılan bir kutu odağı `focusOnMount` ile alır. `showModal` ile açılan soruda odak `autofocus` taşıyan düğmeye, yani vazgeçmeye gider.
   - Dokunuşun hemen yapması gerekenler (odak, panelin kayması, soru penceresi) `useBeforePaint` ile yapılır. Preact sıradan bir `useEffect`'i ekran çizildikten sonra çalıştırır; React dokunuşta çizimden önce çalıştırıyordu.
   - Birbirinin yerine geçen koşullu öğelere `key` verilir.
2. **Geliştirme ve yayın betikleri Rust'a geçer.** Eski ve yeni araç aynı girdide aynı çıktıyı verene kadar eski betik silinmez.
   - Hepsi tek programdır: `tools/tp-arac`, kendi Cargo çalışma alanında; kökten `cargo arac <komut>` ile çalışır. Yayın işi, kapının derlediği aynı dosyayı kullanır.
   - Crate'leri: `regex`, `fancy-regex` (ileri ve geri bakan denetim kalıpları), `jsonschema` (ajv'nin yerine), `serde_json`, `base64`, `jiff` (rapor tarihi), testte `tempfile`.
   - Tam kontrolün birbirinden bağımsız adımları aynı anda çalışır; CI'ın küçük makinesinde Cargo derlemeleri sıraya girer.
   - Kökteki `package.json` tek başına sürüm çıkarmaz: derlemeye giren her şeyi `pnpm-lock.yaml` taşır.
   - `packaging/debian/server-key.mjs` ve `packages/assets/scripts/build-gallery.mjs` ürün yolundadır; yerlerine geçen komutlar hazırdır, dosyalar 3. maddenin sürümüyle kalktı. Paket artık Node içermeyen bir Debian kabında derlenir.
3. **Bilgisayardaki yönetim ekranı da Preact ile çizilir,** görünüşü ve davranışı değişmez. Depoda iki teknoloji kalır: arayüzlerde Preact, geri kalan her yerde Rust. React çıktı.
   - İlk karar Leptos'tu. Leptos'un geliştiricisi Mayıs 2026'da projenin hafif bakımla süreceğini, büyük yenilik beklenmediğini yazdı; ayrıca WebAssembly için sayfanın güvenlik kuralı gevşetilecekti. Yeni bir geçişin hedefi olarak zayıf bulundu.
   - Slint gerçek bir Rust arayüzüdür, ama bütün sayfalar kendi diliyle baştan yazılır ve görünüş birebir kalmaz. Dioxus, egui ve GPUI bu ekran için daha az olgun ya da daha çok iş bulundu. İleride Rust şart olursa ilk aday Slint'tir.
   - Telefon için Solid en güçlü rakipti; 2.0 sürümü bir aylık ve eskisiyle uyumsuz olduğu için geçilmedi.
   - Ortak durum (`useBoard`) `preact/hooks` ile yazılmış küçük bir aboneliktir; `preact/compat` burada da yoktur.

## Ölçüm (üretim derlemesi, gzip)

| | React | Preact |
|---|---|---|
| Telefonda inen betik | 103,6 KB | 40,7 KB |
| Yönetim ekranının betiği | 87,9 KB | 25,3 KB |

## Sonuçlar

- `packages/assets` tek simge girişi taşır: `./preact`.
- Yeni izinli paketler: `preact`, geliştirmede `preact-render-to-string`.
- Görünüş ve davranış, eski ve yeni derleme gerçek tarayıcıda yan yana çalıştırılarak karşılaştırılır.
