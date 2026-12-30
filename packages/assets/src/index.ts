// Icon registry (docs/VISUAL.md). Names are the file names without ".svg".
// Adding an asset: draw it by docs/VISUAL.md rules, add the name below, run the
// assets test and `cargo arac gallery`.

export const ICON_NAMES = [
  'acilis', 'arama', 'ayarlar', 'baglanti', 'bilgi', 'cop', 'devam', 'disk', 'dokun', 'dosya', 'dunya', 'duraklat', 'duzenle', 'ev',
  'gecmis', 'genel-bakis', 'geri-koy', 'geri-sar', 'gonder', 'gorev', 'gorsel', 'guc', 'guncelleme',
  'gunluk', 'hizmet',
  'ileri-sar', 'ilk', 'indir', 'islemler', 'kalkan', 'kamera', 'kapat', 'kilit', 'klasor', 'kopya', 'kullanici', 'masaustu', 'mesaj', 'onay',
  'onceki', 'pdf', 'pencere', 'programlar', 'saglik', 'ses', 'sessiz', 'sifirla', 'sigdir', 'son', 'sonraki',
  'tahta', 'tam-ekran', 'telefon', 'terminal', 'usb', 'uyari', 'uzaklastir', 'video', 'yakinlastir', 'yazici', 'yukari',
  'yukleniyor',
] as const

export type IconName = (typeof ICON_NAMES)[number]
