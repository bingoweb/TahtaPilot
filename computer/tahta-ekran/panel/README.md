# Panelin malzemeleri

Yönetim ekranının paneli program çalışırken kurulan bir sahnedir (`ui/src/panel/sahne.ts`). Sahnenin malzemeleri gerçek yüzeylerin taramasıdır; bu klasör o taramaları indirip programın kullandığı karolara (`ui/src/panel/doku/`) çevirir. Program çalışırken bu klasör kullanılmaz.

## Yeniden hazırlamak

Node ve `uv` gerekir. Komutlar bu klasörde çalışır; indirilenler `indir/` altına gelir ve depoya girmez.

1. `uv run --no-project --python 3.15 --with pillow python acg.py Leather030 Leather026 Metal009 Plastic012A`
2. `node indir.mjs doku smoked_walnut_veneer 2k`
3. `uv run --no-project --python 3.15 --with pillow python doku.py ../ui/src/panel/doku`

Her malzemeden iki karo çıkar: `<ad>-renk.webp` (renk) ve `<ad>-yuzey.webp` (kabartı ve pürüz).

## Kullanılan taramalar

Hepsi CC0'dır (kamu malı).

| Tarama | Kaynak | Nerede |
|---|---|---|
| smoked_walnut_veneer (ceviz kaplama) | Poly Haven | plakalar, açılır pencereler |
| Leather030 (kahverengi deri) | ambientCG | gövde |
| Leather026 (siyah deri) | ambientCG | sol raf |
| Metal009 (fırçalanmış metal) | ambientCG | sürgü ve anahtar başlıkları, vidalar, çerçeveler |
| Plastic012A (siyah plastik) | ambientCG | tuşlar |
