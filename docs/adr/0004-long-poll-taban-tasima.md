# ADR 0004: Tahta için taban taşıyıcı HTTPS long-poll

- Durum: Kabul edildi
- Tarih: 2026-10-17

## Bağlam
Tahtalar MEB sertifikalı internet kullanır: birçok site engelli, TLS proxy tarafından açılabilir, WebSocket ve uzun istekler kesilebilir (ADR 0006). Gelen bağlantı yoktur. Öğretmen telefonu **her zaman kendi mobil verisini** kullanır; telefon ile tahta hiçbir zaman aynı ağda değildir.

## Karar
- Tahta yalnız dışarı bağlanır. Taban: `GET /v1/board/poll` (25 sn long-poll) + `POST /v1/board/events`.
- WSS (tahta → sunucu) yalnız hızlandırıcıdır; `tp-netprobe` ile sahada ölçülmeden etkinleştirilmez, hiçbir özellik ona bağımlı olamaz.
- Telefon ↔ tahta yerel ağ yolu (LAN WebSocket, mDNS, Bluetooth) **yoktur**: aynı ağda olmadıkları için tasarlanmaz.
- Telefon her zaman sunucuya WebSocket ile bağlanır.
- `internal/board` taşıyıcıları tek `Transport` arayüzünün arkasındadır.

## Sonuçlar
- Gecikme yaklaşık bir tur süresi; Kapı 1'de p95 < 1 sn ölçülür.
- Asimetrik taşıma: telefon tarafı basit kalır.
