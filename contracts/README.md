# contracts/ — Protokolün tek kaynağı

| Dosya | İçerik |
|---|---|
| `schema/envelope.schema.json` | Tüm zarf türleri (intent, ack, state, sync, pointer) |
| `schema/state.schema.json` | `BoardState` |
| `schema/intents.schema.json` | Niyet tipine göre `args` şeması |
| `schema/enrollment.schema.json` | HTTP tahta kayıt isteği ve yanıtı (zarf değildir) |
| `fixtures/enrollment.json` | Kayıt sözleşmesinin Go ve TS ortak kabul/ret örnekleri |
| `fixtures/valid/*.json` | Geçerli olması **zorunlu** örnekler |
| `fixtures/invalid/*.json` | Reddedilmesi **zorunlu** örnekler |
| `fixtures/signing/vectors.json` | İstek imzası ve sunucu yanıt imzası için sabit tohumlu ortak vektörler (Go üretti; Go ve Rust doğrular) |
| `fixtures/signing/identity.json` | Tahta kimlik dosyası örneği; vektörlerdeki tahta anahtarını verir |

## Doğrulama

- Go: `internal/protocol/fixtures_test.go` her iki dizini okur.
- TS: `packages/protocol/src/fixtures.test.ts` her iki dizini okur.
- Rust (tahta, Faz 5): `board/crates/tp-protocol` zarf ve kayıt örneklerini, `board/crates/tp-signing` imza vektörlerini ve kimlik dosyasını okur; Go karşılıkları `internal/reqsign/vectors_test.go` ve `internal/identity/identity_test.go`.
- Şema: `pnpm contracts:validate` (`scripts/validate-contracts.mjs`) fixture'ları şemaya karşı doğrular.

Dördü de `pnpm check` içindedir. Bir fixture'ı geçirmek için validator'ı gevşetmek yasaktır; ya fixture yanlıştır ya şema, karar `docs/PROTOCOL.md`'ye göre verilir.

Kayıt örnekleri ayrı `internal/protocol/enrollment_test.go` ve `packages/protocol/src/enrollment.test.ts` testlerinde iki dilde doğrulanır; mevcut zarf validator'ının girişlerine eklenmez. HTTP sözleşmesinin alanları `enrollment.schema.json` içindedir.

## Değişiklik sırası

`docs/CONVENTIONS.md` → "Sözleşme değişikliği sırası".

## Content file extensions (2.1)

| Processing class | Accepted extensions | Board media |
|---|---|---|
| PDF | `pdf` | `pdf` |
| Office | `docx doc odt rtf txt pptx ppt ppsx odp xlsx xls ods` | `pdf` after local conversion |
| Image | `jpg png webp gif` | `image` |
| Video | `mp4 webm` | `video` |
| Audio | `mp3 m4a wav ogg` | `audio` |

The accepted extensions are shared by the sender, server and board. No file name or path is included in `BoardState`; `materialId` is 16 random bytes encoded as 22 base64url characters.
