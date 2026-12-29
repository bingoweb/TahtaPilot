# contracts/ — Protokolün tek kaynağı

| Dosya | İçerik |
|---|---|
| `schema/envelope.schema.json` | Tüm zarf türleri (intent, ack, state, sync, pointer) |
| `schema/enrollment.schema.json` | HTTP tahta kayıt isteği ve yanıtı (zarf değildir) |
| `fixtures/enrollment.json` | Kayıt sözleşmesinin tahta ve sunucu için ortak kabul/ret örnekleri |
| `schema/board-report.schema.json`, `fixtures/board-report.json` | Windows tahtanın açılış hata bildirimi (`POST /v1/board-report`, ADR 0043); ortak kabul/ret örnekleri |
| `fixtures/valid/*.json` | Geçerli olması **zorunlu** zarf örnekleri |
| `fixtures/invalid/*.json` | Reddedilmesi **zorunlu** zarf örnekleri |
| `fixtures/signing/vectors.json` | İstek imzası ve sunucu yanıt imzası için sabit tohumlu vektörler; tahta ve sunucu aynı crate ile doğrular |
| `fixtures/signing/identity.json` | Tahta kimlik dosyası örneği; vektörlerdeki tahta anahtarını verir |
| `schema/v2/state.schema.json`, `schema/v2/intents.schema.json` | Durum modeli 2 (ADR 0020): tahtanın yayınladığı durum ve niyet tipine göre `args`; model 1 (Faz 1-4) 2026-12-17'de kaldırıldı |
| `fixtures/v2/valid/*.json`, `fixtures/v2/invalid/*.json` | Model 2 için kabul ve ret örnekleri |
| `yonetim-istekler.json` | Bilgisayar programının bütün istekleri: kimin yanıtladığı (`by`), bir şeyi değiştirip değiştirmediği (`changes`), örnek girdi (`with`) ve örnek yanıt (`ok`; yoksa yanıt beklenmez) |

## Doğrulama

- TS: `packages/protocol/src/fixtures.test.ts` her iki dizini okur.
- Rust (tahta ve sunucu): `board/crates/tp-protocol` zarf ve kayıt örneklerini, `board/crates/tp-signing` imza vektörlerini ve kimlik dosyasını okur.
- Model 2: `board/crates/tp-protocol/src/v2.rs` (Rust) ve `packages/protocol/src/v2.ts` (TS) `fixtures/v2` dizinlerini okur; `cargo arac contracts` niyet `args`ını da tipinin şemasına karşı doğrular.
- Yönetim istekleri: `computer/tahta-ekran/ui/src/requests.test.ts`, `board/tahtapilot-yonetim/src/requests.rs` ve `board/tahtapilotd/src/winmgmt.rs`; sayfalar istek adlarını bu dosyadan tür olarak alır.
- Şema: `cargo arac contracts` (`tools/tp-arac/src/contracts.rs`) fixture'ları şemaya karşı doğrular.

Hepsi `pnpm check` içindedir. Bir fixture'ı geçirmek için validator'ı gevşetmek yasaktır; ya fixture yanlıştır ya şema, karar `docs/PROTOCOL.md`'ye göre verilir.

Kayıt ve açılış bildirimi örnekleri `board/crates/tp-protocol` içindeki `enrollment.rs` ve `report.rs` testlerinde doğrulanır; mevcut zarf validator'ının girişlerine eklenmez. Bu iki sözleşmeyi telefon kullanmaz, TS karşılıkları yoktur. HTTP sözleşmesinin alanları `enrollment.schema.json` içindedir.

## Değişiklik sırası

`docs/CONVENTIONS.md` → "Sözleşme değişikliği sırası".

## Content file extensions (2.1)

| Class | Accepted extensions |
|---|---|
| PDF | `pdf` |
| Office | `docx doc odt rtf txt pptx ppt ppsx odp xlsx xls ods` |
| Image | `jpg png webp gif` |
| Video | `mp4 webm mov` |
| Audio | `mp3 m4a wav ogg` |

The accepted extensions are shared by the sender, server and board, which opens each in its default program. No file name or path is included in the state; `materialId` is 16 random bytes encoded as 22 base64url characters.
