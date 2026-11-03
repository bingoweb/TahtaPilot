# ADR 0015 — Varlıklarda gömülü kaynak etiketi yok

- Durum: Kabul edildi (kullanıcı kararı, 2026-11-03)
- Genişlettiği: D10 (hazır varlıklar), AGENTS.md §6.15 (korunan dosyalar), §8 (yayımlanan metinde araç adı yok)

## Bağlam
Denetim 2026-11-03-16'da projedeki 66 görsel dosyanın (49 SVG, 15 PNG, 2 GIF) içinde gömülü bir C2PA "içerik kaynağı" etiketi bulundu. Etiket görünmez, ama dosyanın içinde bir yapay zekâ aracının ve şirketinin adını taşır; simgeler telefon uygulamasının JavaScript dosyasına gömüldüğü için bu yazı herkese açık telefon paketine, tahta paketine ve sürüm sayfasına da gider. Ayrıca ağırdır: telefonun ana JavaScript dosyası 457 KB'tır, bunun 364 KB'ı bu etiketlerdir (sıkıştırılmış hâliyle 50 KB yerine 24 KB yeterli). Öğretmen bu veriyi kendi mobil verisiyle indirir.

## Karar
1. Depodaki hiçbir SVG, PNG ya da GIF dosyası C2PA etiketi taşımaz. Bugünkü 66 dosya bir kez temizlenir (D102). Temizlik yalnız etiket baytlarını siler: SVG'de `<metadata><c2pa:manifest>…</c2pa:manifest></metadata>` öğesi ve `xmlns:c2pa` özniteliği, PNG'de `caBX` parçası, GIF'te `C2PA_GIF` uygulama uzantısı. Çizim yolları ve pikseller değişmez.
2. Temizlik aracı depoda kalır: `scripts/strip-c2pa.mjs` (bağımsız Node betiği, bağımlılık yok). Yeni bir varlık etiketle gelirse `node scripts/strip-c2pa.mjs <dosya>` ile temizlenir.
3. `scripts/guards.mjs`'e bir kural eklenir: atlanan klasörler dışında `.svg`, `.png`, `.gif` uzantılı bir dosyada `c2pa` baytları (büyük-küçük harf duyarsız) varsa kapı kırmızı olur.
4. Kullanıcı (2026-11-03, "Temizle ve engelle") bu iş için korunan dosyalara (`scripts/guards.mjs`, `packages/assets/{icons,illustrations,brand}/*`) dokunulmasına açıkça izin verdi; izin yalnız D102 içindir.

## Sonuçlar
- Telefon ilk açılışta yaklaşık yarı veri indirir; tarayıcı daha az kod çözümler.
- Yayımlanan dosyalarda araç adı kalmaz.
- Görsel üreten bir araçtan gelen her yeni dosya, kapıdan geçmeden önce temizlenmek zorundadır.
