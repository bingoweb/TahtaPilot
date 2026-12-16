// Asset registry (docs/VISUAL.md). Names are the file names without ".svg".
// Adding an asset: draw it by docs/VISUAL.md rules, add the name below, run the
// assets test and `pnpm --filter @tahtapilot/assets gallery`.

export const ICON_NAMES = [
  'arti-dakika', 'ayarlar', 'baglanti', 'bilgi', 'bulut', 'canta', 'cevrimdisi', 'devam', 'dikkat',
  'dondur', 'duraklat', 'geri-al', 'geri-sar', 'gonder', 'gorsel', 'guc', 'ileri-sar', 'ilk',
  'kamera', 'kapat', 'karart', 'kilit', 'kisi-yok', 'kupa', 'lazer', 'masaustu', 'onay', 'onceki',
  'pdf', 'pencere', 'qr', 'sayac', 'secici', 'ses', 'sessiz', 'sifirla', 'sigdir', 'sinif-listesi',
  'son', 'sonraki', 'tahta', 'takimlar', 'tam-ekran', 'telefon', 'tutamac', 'uyari', 'uzaklastir',
  'video', 'yakinlastir', 'yukleniyor', 'zil',
] as const

export const ILLUSTRATION_NAMES = [
  'bos-canta', 'eslestirme-onay', 'eslestirme-qr', 'hosgeldin', 'internet-yok',
  'sinif-listesi-bos', 'sure-doldu', 'tahta-kapali', 'teneffus',
] as const

export type IconName = (typeof ICON_NAMES)[number]
export type IllustrationName = (typeof ILLUSTRATION_NAMES)[number]
