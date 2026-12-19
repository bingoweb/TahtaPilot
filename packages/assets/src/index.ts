// Icon registry (docs/VISUAL.md). Names are the file names without ".svg".
// Adding an asset: draw it by docs/VISUAL.md rules, add the name below, run the
// assets test and `pnpm --filter @tahtapilot/assets gallery`.

export const ICON_NAMES = [
  'arama', 'ayarlar', 'baglanti', 'cop', 'devam', 'disk', 'dosya', 'duraklat', 'duzenle', 'ev',
  'gecmis', 'genel-bakis', 'geri-koy', 'geri-sar', 'gonder', 'gorev', 'gorsel', 'guc', 'guncelleme',
  'ileri-sar', 'ilk', 'indir', 'kamera', 'kapat', 'kilit', 'klasor', 'kopya', 'masaustu', 'onay',
  'onceki', 'pdf', 'pencere', 'programlar', 'ses', 'sessiz', 'sifirla', 'sigdir', 'son', 'sonraki',
  'tahta', 'tam-ekran', 'telefon', 'usb', 'uyari', 'uzaklastir', 'video', 'yakinlastir', 'yukari',
  'yukleniyor',
] as const

export type IconName = (typeof ICON_NAMES)[number]
