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

(henüz yok)
