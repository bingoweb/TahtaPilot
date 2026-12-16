// Icon registry (docs/VISUAL.md). Names are the file names without ".svg".
// Adding an asset: draw it by docs/VISUAL.md rules, add the name below, run the
// assets test and `pnpm --filter @tahtapilot/assets gallery`.

export const ICON_NAMES = [
  'ayarlar', 'baglanti', 'devam', 'duraklat', 'gecmis', 'geri-sar', 'gonder', 'gorsel', 'guc',
  'ileri-sar', 'ilk', 'kamera', 'kapat', 'kilit', 'kopya', 'masaustu', 'onay', 'onceki', 'pdf',
  'pencere', 'ses', 'sessiz', 'sifirla', 'sigdir', 'son', 'sonraki', 'tahta', 'tam-ekran',
  'telefon', 'uyari', 'uzaklastir', 'video', 'yakinlastir', 'yukleniyor',
] as const

export type IconName = (typeof ICON_NAMES)[number]
