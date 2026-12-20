# Panelin malzemeleri

Yönetim ekranının paneli program çalışırken kurulan bir sahnedir (`ui/src/panel/sahne.ts`). Sahnenin malzemeleri gerçek yüzeylerin taramasıdır; bu klasör o taramaları indirip programın kullandığı karolara (`ui/src/panel/doku/`) çevirir. Program çalışırken bu klasör kullanılmaz.

## Yeniden hazırlamak

Node ve `uv` gerekir. Komutlar bu klasörde çalışır; indirilenler `indir/` altına gelir ve depoya girmez.

1. `uv run --no-project --python 3.15 --with pillow python acg.py Leather026 Metal009`
2. `uv run --no-project --python 3.15 --with pillow python doku.py ../ui/src/panel/doku`

Her malzemeden iki karo çıkar: `<ad>-renk.webp` (renk) ve `<ad>-yuzey.webp` (kabartı ve pürüz).

## Kullanılan taramalar

Hepsi CC0'dır (kamu malı).

| Tarama | Kaynak | Nerede |
|---|---|---|
| Leather026 (siyah deri) | ambientCG | gövde ve sol raf |
| Metal009 (fırçalanmış metal) | ambientCG | renkli kutu gövdeleri, sürgü ve anahtar başlıkları, vidalar, okul plakasının çerçevesi |

## Tuş ve lambalar

Tuşlar ve lambalar gerçek parçaların görüntüsüdür; sahne onları çizmez, sayfa görüntüyü tuşun ve lambanın yerine koyar.

- `tus.webp`: siyah çerçevesinde mat bir tuş. Dokuz parçaya bölünerek her boya uyar.
- `tus-hap.webp`, `tus-hap-mavi.webp`: uçları yuvarlak tuş; yazılı düğmeler bunu kullanır. Mavi olan, aynı tuşun kapağının boyanmış hâlidir.
- `tus-yuvarlak.webp`: daire tuş; pencere tuşları ve yalnız simgesi olan düğmeler.
- `lamba-sonuk.webp`, `lamba-yesil.webp`, `lamba-sari.webp`, `lamba-kirmizi.webp`, `lamba-beyaz.webp`: siyah bilezikli panel lambası. Beyaz olan, kutunun kendi ışık rengine boyanır.

Görüntüler bu iş için üretildi (düz macenta zemin üstünde, tam tepeden); başkasının fotoğrafı ya da modeli kullanılmadı. Kesmek için: `uv run --no-project --python 3.15 --with pillow --with numpy python kes.py <kabul edilen görüntülerin klasörü> ../ui/src/panel/doku`

## Görmek ve ölçmek

Örnek verili sunucu çalışırken (`pnpm --filter @tahtapilot/yonetim dev --port 5175`), depo kökünde:

- `node computer/tahta-ekran/panel/bak.mjs kare <klasör> 1440 900 "Genel bakış"` sayfanın resmini kaydeder; sayfa yazılmazsa hepsini.
- `node computer/tahta-ekran/panel/bak.mjs olc <klasör> 1440 900`, ardından `uv run --no-project --python 3.15 --with pillow --with numpy python computer/tahta-ekran/panel/olcum.py <klasör>` bütün sayfalardaki yazıların arkalarındaki zemine karşıtlığını ölçer; etkin metinlerde 4,5:1'in, devre dışı kontrollerde 3:1'in ve tüm yazılarda 12 pikselin altını ayrı ayrı yazar. Kapalı açılır listenin seçili değeri ve devre dışı anahtarın etiketi de ölçülür.

`bak.mjs` bilgisayardaki Chrome'u ve `puppeteer-core`u kullanır; yerleri `CHROME` ve `PUPPETEER` değişkenleriyle değişir.
