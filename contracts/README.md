# contracts/ — Protokolün tek kaynağı

| Dosya | İçerik |
|---|---|
| `schema/envelope.schema.json` | Tüm zarf türleri (intent, ack, state, sync, pointer) |
| `schema/state.schema.json` | `BoardState` |
| `schema/intents.schema.json` | Niyet tipine göre `args` şeması |
| `fixtures/valid/*.json` | Geçerli olması **zorunlu** örnekler |
| `fixtures/invalid/*.json` | Reddedilmesi **zorunlu** örnekler |

## Doğrulama

- Go: `internal/protocol/fixtures_test.go` her iki dizini okur.
- TS: `packages/protocol/src/fixtures.test.ts` her iki dizini okur.
- Şema: `pnpm contracts:validate` (`scripts/validate-contracts.mjs`) fixture'ları şemaya karşı doğrular.

Üçü de `pnpm check` içindedir. Bir fixture'ı geçirmek için validator'ı gevşetmek yasaktır; ya fixture yanlıştır ya şema, karar `docs/PROTOCOL.md`'ye göre verilir.

## Değişiklik sırası

`docs/CONVENTIONS.md` → "Sözleşme değişikliği sırası".
