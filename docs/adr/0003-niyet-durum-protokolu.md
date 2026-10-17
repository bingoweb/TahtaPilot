# ADR 0003: Niyet → Durum protokolü ve tek sözleşme kaynağı

- Durum: Kabul edildi
- Tarih: 2026-10-17

## Bağlam
v0.1'de komutlar `"blue:+1"`, `"05:00"` gibi dizelerdi; durum yalnız masaüstü ViewModel'indeydi. Telefon sonucu bilmiyordu.

## Karar
- Telefon `intent` gönderir; durumun sahibi tahtadaki kabuktur; kabuk `ack` ve sürüm numaralı `state` yayınlar.
- Durum geçişleri yalnız `packages/core` içindeki saf `reduce` fonksiyonunda. Tahtadaki dokunmatik girdi de aynı fonksiyondan geçer.
- Sözleşmenin tek kaynağı `contracts/` (JSON Schema + fixtures). Go ve TS, fixture'ları testle doğrular.

## Sonuçlar
- Telefon ve tahta asla farklı şey göstermez.
- Her niyet idempotenttir (`id`).
- Yeni özellik = yeni niyet tipi + reducer dalı + fixture.
