# Panelin malzemeleri

Yönetim ekranının paneli program çalışırken kurulan bir sahnedir (`ui/src/panel/sahne.ts`). Sahnenin malzemeleri gerçek yüzeylerin taramasıdır; bu klasör o taramaları indirip programın kullandığı karolara (`ui/src/panel/doku/`) çevirir. Program çalışırken bu klasör kullanılmaz.

## Yeniden hazırlamak

Node ve `uv` gerekir. Komutlar bu klasörde çalışır; indirilenler `indir/` altına gelir ve depoya girmez.

1. `uv run --no-project --python 3.15 --with pillow python acg.py Leather037 Metal009 Plastic012A`
2. `uv run --no-project --python 3.15 --with pillow python doku.py indir/acg ../ui/src/panel/doku`

Her malzemeden iki karo çıkar: `<ad>-renk.webp` (ton) ve `<ad>-yuzey.webp` (kabartı ve pürüz). Rengi `parcalar.ts` ve `govde.ts` verir.

## Kullanılan taramalar

Hepsi CC0'dır (kamu malı), kaynak ambientCG.

| Tarama | Karo | Nerede |
|---|---|---|
| Leather037 (deri) | `deri` | gövde, sol raf, sayfanın altındaki yastık |
| Metal009 (fırçalanmış metal) | `metal` | gümüş ve grafit gövdeler, kenarlar, vidalar, sürgü ve anahtar başlıkları |
| Plastic012A (kalıplanmış plastik) | `plastik` | tuşlar, boyalı gövdeler, ekran çerçeveleri |

Tuşlar, lambalar, göstergeler ve vidalar görüntü değildir; sahnenin parçalarıdır (`ui/src/panel/parcalar.ts`) ve `ui/src/panel/isik.ts` içinde aydınlatılır.

## Görmek ve ölçmek

Örnek verili sunucu çalışırken (`pnpm --filter @tahtapilot/yonetim dev --port 5175`), depo kökünde:

- `node computer/tahta-ekran/panel/bak.mjs kare <klasör> 1440 900 "Genel bakış"` sayfanın resmini kaydeder; sayfa yazılmazsa hepsini.
- `node computer/tahta-ekran/panel/bak.mjs olc <klasör> 1440 900`, ardından `uv run --no-project --python 3.15 --with pillow --with numpy python computer/tahta-ekran/panel/olcum.py <klasör>` bütün sayfalardaki yazıların arkalarındaki zemine karşıtlığını ölçer; etkin metinlerde 4,5:1'in, devre dışı kontrollerde 3:1'in ve tüm yazılarda 12 pikselin altını ayrı ayrı yazar. Kapalı açılır listenin seçili değeri ve devre dışı anahtarın etiketi de ölçülür.
- `node computer/tahta-ekran/panel/bak.mjs pencere <klasör> 1080 640` sayfanın üstünde açılanları (sorular, kutular, dosya menüsü, açık liste, arama, alttaki iletiler) tek tek açar, resmini çeker ve `olcum.py` için yazılarını toplar. Pencereden taşanı `KESİK`, odak halkası görünmeyen tuşu `ODAK GÖRÜNMÜYOR` diye yazar. Sonuna ad yazılırsa yalnız onu açar.
- `node computer/tahta-ekran/panel/bak.mjs bas <klasör> 1440 900` bütün sayfalardaki, menüdeki, aramadaki ve açılan kutulardaki tuşlara, anahtarlara, sürgülere ve listelere tek tek basar. Sorulara önce “Vazgeç”, sonra evet der. Yanıt gecikirken iki kez, reddedilirken klavyeyle, bağlantı yokken de basar. Her denetimin gönderdiği isteği ve sayfada görüneni `denetimler.md` ve `denetimler.json` dosyalarına, yanlış bulduğunu ekrana `SORUN` diye yazar. Aynı adlı denetimlerden ikisine basar. Sonuna sayfa adı yazılırsa yalnız onu dener.

`TAHTALAR=12` ortam değişkeniyle (adreste `?tahtalar=12`) örnek bilgisayar on iki tahta yönetir; “Bütün tahtalar” sayfası böyle ölçülür.

Adresin sonuna `?gec` yazılırsa örnek veri her soruya üç saniye geç yanıt verir, `?red` yazılırsa her isteği reddeder; `?windows` örnek tahtayı Windows yapar.

`bak.mjs` bilgisayardaki Chrome'u kullanır; yeri `CHROME` değişkeniyle değişir. Onu süren kitaplık depoda durmaz: komutların başındaki `node` yerine `pnpm --package=puppeteer-core@26.3.0 dlx node` yazılır.
