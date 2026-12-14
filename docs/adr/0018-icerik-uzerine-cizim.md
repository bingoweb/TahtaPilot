# ADR 0018 — İçerik üzerine çizim tahta durumunda tutulmaz

- Durum: Kabul edildi (kullanıcı seçimi, 2026-12-14: "İçerik üzerine çizim")
- Genişlettiği: ADR 0003 (durum yalnız reducer'da değişir), docs/PROTOCOL.md

## Bağlam
Öğretmen tahtada açık PDF sayfasının ya da resmin üzerine telefondan kalemle çizmek, işaretlemek ve silmek istiyor. Tahta durumu her değişiklikte telefonlara gider ve bir zarf en çok 8 KiB'tır; birkaç çizgi bu sınırı aşar.

## Karar
1. **Çizgi bir niyettir, durum değildir.** Telefon her bitmiş çizgiyi (parmak kalkınca; uzun çizgi 0,5 saniyede bir parça) `ink.stroke` niyetiyle gönderir: en çok 256 nokta, koordinatlar sayfa kutusuna göre 0–1000 tam sayı, renk ve kalınlık sabit listeden. `ink.clear` hepsini siler.
2. **Durumda yalnız sayaç.** Reducer `overlays.ink` alanında yalnız çizgi sayısını tutar; sayfa değişince, içerik kapanınca ya da başka içerik açılınca alan `null` olur. Çizgilerin kendisi sahnenin bellekteki katmanındadır: sahne, uygulanan her `ink.stroke` niyetini katmana ekler; sayaç `null` olunca katmanı boşaltır.
3. **Sayfa oranı.** Sahne, açık sayfanın en-boy oranını `content.pages` ile duruma yazar; telefonun çizim alanı bu orandadır, böylece telefondaki daire tahtada da dairedir. Telefon sayfanın kendisini göstermez; öğretmen tahtaya bakarak çizer, telefonda yalnız kendi çizgilerini görür.
4. Çizim yalnız PDF ve resimde vardır; video, ses ve kamerada yoktur.

## Sonuçlar
- Sahne yeniden yüklenirse ya da tahta servisi yeniden başlarsa çizgiler kaybolur; sayaç kalır ama katman boştur. Çizim kalıcı değildir, bu kabul edilmiştir.
- Durumun boyutu çizgi sayısından bağımsız kalır; telefonlara giden yük büyümez.
- Çizim kaydı, çizimi dosyaya çevirme ve tahtadan parmakla çizim bu kararın dışındadır.
