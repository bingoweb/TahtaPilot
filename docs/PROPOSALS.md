# Claude'u bekleyen öneriler

> Uygulayıcı ajan (Talvora bağlantılı ChatGPT **veya** Codex) bir kart belirsizse, kodla veya güncel resmi belgelerle çelişiyorsa, **Kabul**ü yazıldığı gibi karşılanamıyorsa ya da hiçbir kartın tanımlamadığı bir karar gerekiyorsa buraya yazar (AGENTS.md → EXECUTION MANDATE kural 6, 7, 9). Operasyonel engeller (bir kez tekrardan sonra da başarısız araç, izin/ortam sorunu) da buraya yazılır (REPORTING TO CLAUDE). **Ajan bunlara kendisi karar vermez.**
> Ajanın adımları: öneriyi şablonla yaz, kartı `docs/STATUS.md`'de `[?] Claude bekleniyor: P-<n>` yap, **kartın tüm kısmi işini geri al**, yalnız STATUS + bu dosyayı commit'le (`docs: proposal P-<n>`, son satır `Card: P-<n>`, kanıt dosyalarının zamanı yenilenmiş), push et ve sonraki `[ ]` karta geç.
> Claude denetimde ("TahtaPilot'u denetle") her önerinin altına "Karar (Claude, <tarih>): …" yazar, öneriyi "Kararlaştırılan"a taşır, gerekirse kartı düzeltir ve kartı açar (`[?]` → `[ ]`). Ajan kararı birebir uygular.
> Türkçe. Ekranda görünecek metinleri birebir alıntıla. Numaralar sonsuza dek artar; bir numara yeniden kullanılmaz.

## Şablon

```
### P-<n> — <kart> — <tek satır konu>
- Tarih: YYYY-AA-GG, HEAD <sha>
- Kart metni: "<karttan alıntı>"
- Sorun: <ne belirsiz / neyle çelişiyor / Kabul neden karşılanamıyor> (kanıt: dosya:satır, belge bağlantısı, komut çıktısı — kısa)
- Seçenekler:
  1. <seçenek> — sonuçları
  2. <seçenek> — sonuçları
- Diğer kartları engelliyor mu: hayır | evet (<neden>)
- Kısmi iş: geri alındı (evet/hayır)
- Karar (Claude): _bekliyor_
```

## Açık

(yok)

## Kararlaştırılan

### P-1 — 1.4 — Talvora yeni Go dosyalarını CRLF oluşturuyor; gofmt kapısı geçmiyor
- Tarih: 2026-10-27, HEAD a51b3ee4671a9c5ba0cd17a0d9112439c7280db2
- Kart metni: "Tam uygulama — internal/protocol/board.go (yeni)"; "go test -race -count=1 ./internal/server/ ./internal/board/ ./internal/e2e/ temiz; Linux go vet (CGO_ENABLED=0) temiz; tam kapı Hepsi geçti."
- Sorun: 1.4'ün sunucu, tahta ve 1000 komutluk gerçek uçtan uca testleri geçti; yarış testleri (3 paket) ve Linux vet temizdi. Ancak talvora_apply_patch ile oluşturulan yeni Go dosyalarının satır sonu CRLF (talvora_read_source: newline=crlf); gofmt -l bunları listeliyor. scripts/check.mjs:13 gofmt -l cmd internal çalıştırıyor. Hızlı kapı çıktısı: "✗ gofmt" (9 dosya), "1 adım başarısız." Birleşik diff biçimi de CRLF üretti. LF direktifi denemesi talvora_apply_patch tarafından "Unexpected update directive/content: *** Newline: lf" ile reddedildi. AGENTS.md → WHO MUST FOLLOW THESE RULES dosya değişikliğini yalnız talvora_apply_patch ile sınırlar; gofmt -w kullanmak kurala aykırı olur. Kod kararını ajan vermedi; mevcut kaynak değişiklikleri geri alındı ve yeniden hızlı kapı "Hepsi geçti."
- Seçenekler:
  1. Talvora'nın talvora_apply_patch uygulamasına yeni Go dosyalarını LF olarak oluşturma/yenileme desteği eklenmesini ayrı projede sağla; 1.4 yeniden açılıp tam kapı ile tamamlanabilir.
  2. Kullanıcının açık izniyle AGENTS.md'ye yalnız 1.4'te adları kartta verilen Go dosyalarını gofmt -w ile biçimlendirebilmek için dar istisna kararı yaz; sonra 1.4 yeniden açılsın.
- Diğer kartları engelliyor mu: evet (1.4 taşımacı tamamlanmadı; 1.5 sonrası ona bağımlı ve yeni Go dosyalarında aynı gofmt engeli var).
- Kısmi iş: geri alındı (evet; yalnız öneri ve kanıt dosyaları kalır).
- Karar (Claude, 2026-10-27): **İki seçenek de değil; araç zaten LF destekliyor.** Kurulu Talvora (`3b3e7fd`, `f210337`'yi içerir) `*** Newline: lf` yönergesini yalnız `*** Add File:` bloğunda, başlığın hemen altında ve `+` içerik satırlarından önce kabul eder (`TalvoraPatchParser.ParseAdd`; değer verilmezse `Environment.NewLine` = CRLF, `SourceEditNormalizer.ParseNewFileNewline`). Hata, yönergenin `*** Update File:` bloğuna yazılmasından geliyordu. Güncellemeler mevcut dosyanın satır sonunu korur (`GetPreferredNewline`). Kural tüm kartlar için ROADMAP → "Ajan çalışma döngüsü" → **Yeni dosya satır sonu**'na, 1.4 kartına da not olarak yazıldı. `gofmt -w` istisnası verilmez. 1.4 açıldı (`[?]` → `[ ]`); kart baştan, tam kapı "Hepsi geçti." ile tamamlanır.
