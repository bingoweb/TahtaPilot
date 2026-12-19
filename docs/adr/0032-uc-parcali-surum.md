# ADR 0032: Üç parçalı sürüm numarası

- Durum: Kabul edildi
- Tarih: 2026-12-19
- İlgili: ADR 0010'un 1. ve 2. maddesinin yerine geçer

## Bağlam
Kullanıcı (2026-12-19): "sürüm numaraları çok hızlı ilerliyor, 3 aşamalı olmalı. 0.x.x şeklinde bunu düzelt ve kurallara ekle". `A.BBB` düzeninde her özellik bir üst onluğa atlıyordu; bir günde 0.370'ten 0.480'e gelindi.

## Karar
1. Sürüm `A.B.C` biçimindedir: `0.48.2`. Etiket `v0.48.2`, Debian sürümü `0.48.2`.
2. Her yayın, özellik de olsa düzeltme de olsa, yalnız **C**'yi bir artırır: 0.48.9'dan sonra 0.48.10 gelir.
3. **B** yalnız büyük bir aşama tamamlanınca, commit'teki `Sürüm: 0.49.0` satırıyla artar. **A** okul teslimi gibi dönüm noktalarında kullanıcının kararıyla artar.
4. Eski numaralar `A.BB.B` diye okunur: 0.481 = 0.48.1. Yeni düzen kaldığı yerden sürer, sıra bozulmaz.
5. Debian 0.48.2'yi 0.481'den küçük sayar. Hangisinin yeni olduğuna imzalı bildirimi okuyan güncelleyici karar verir; apt'ye `--allow-downgrades` ile kurdurur.

## Geçiş
Kurulu güncelleyiciler yalnız `A.BBB` tanır. Sıra bu yüzden önemlidir:
1. Yeni biçimi tanıyan son eski biçimli sürüm (0.481) yayımlanır ve tahtaya kurulur.
2. VPS güncelleyicisi kendini güncellemez; kullanıcının onayıyla elle yenilenir.
3. Ancak ikisi doğrulandıktan sonra ilk yeni biçimli sürüm çıkar. Numarası son sürümden bir sonrakidir ve commit'te yazılır: 0.481'den sonra `Sürüm: 0.48.2`, araya 0.482 girdiyse `Sürüm: 0.48.3`. Bu satır yazılmadıkça yayın hattı eski biçimi sürdürür.

Geçişi kaçıran bir tahta (o sırada kapalı, 0.481 almamış) yeni sürümleri kendiliğinden alamaz; paketi bir kez elle kurmak gerekir. Debian bunu eski sürüme dönüş saydığı için komut şudur: `sudo apt install --allow-downgrades ./tahtapilot_<sürüm>_amd64.deb`.
