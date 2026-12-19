// Numbers, dates and refusals as sentences.
import { Refused } from './bridge.ts'

const number = new Intl.NumberFormat('tr-TR', { maximumFractionDigits: 1 })
const day = new Intl.DateTimeFormat('tr-TR', { day: 'numeric', month: 'long', year: 'numeric' })
const exact = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
const short = new Intl.DateTimeFormat('tr-TR', { day: '2-digit', month: '2-digit' })
const clock = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit' })

export function size(bytes: number | null | undefined): string {
  if (bytes == null) return ''
  let left = bytes
  for (const unit of ['bayt', 'KB', 'MB', 'GB']) {
    if (left < 1000 || unit === 'GB') return `${number.format(left < 10 || unit === 'GB' ? left : Math.round(left))} ${unit}`
    left /= 1024
  }
  return ''
}

export function percent(part: number): string {
  return `%${Math.round(Math.min(1, Math.max(0, part)) * 100)}`
}

export function date(of: Date, now = new Date()): string {
  // The board's files may say anything.
  if (Number.isNaN(of.getTime())) return ''
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const days = Math.round((start(now) - start(of)) / 86_400_000)
  const time = clock.format(of).replace(':', '.')
  if (days === 0) return `Bugün ${time}`
  if (days === 1) return `Dün ${time}`
  return `${day.format(of)} ${time}`
}

/** To the second, with the day when it is not today. */
export function moment(of: Date, now = new Date()): string {
  if (Number.isNaN(of.getTime())) return ''
  const time = exact.format(of)
  return of.toDateString() === now.toDateString() ? time : `${short.format(of)} ${time}`
}

/** "4 saat 15 dakikadır": for how long already. */
export function since(seconds: number): string {
  const minutes = Math.floor(seconds / 60)
  const [d, h, m] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24, minutes % 60]
  const parts = d ? [d && `${d} gün`, h && `${h} saat`] : [h && `${h} saat`, (m || !h) && `${m} dakika`]
  const text = parts.filter(Boolean).join(' ')
  return `${text}${text.endsWith('saat') ? 'tir' : text.endsWith('gün') ? 'dür' : 'dır'}`
}

/** For searching: small letters without the Turkish marks, so that "muzik" finds "Müzik". */
export function fold(text: string): string {
  return text.toLocaleLowerCase('tr-TR').normalize('NFD').replaceAll(/\p{M}/gu, '').replaceAll('ı', 'i')
}

export function quoted(names: string[]): string {
  return names.length === 1 ? `“${names[0]}”` : `${names.length} öğe`
}

const REFUSALS: Record<string, string> = {
  istek: 'İstek tahtada anlaşılamadı.',
  bilinmiyor: 'Tahtadaki TahtaPilot sürümü bunu henüz yapamıyor. Yeni sürüm kendiliğinden kurulur.',
  oturum: 'Tahtada açık oturum yok. Önce tahtada oturum açılmalıdır.',
  yok: 'Artık tahtada bulunmuyor.',
  izin: 'Tahta buna izin vermedi.',
  dolu: 'Diskte yeterli yer yok.',
  'salt-okunur': 'Bu diske yazılamıyor; yalnız okunabiliyor.',
  var: 'Bu adda bir öğe zaten var.',
  olmadi: 'İşlem tamamlanamadı.',
  program: 'Tahtadaki program işlemi tamamlayamadı.',
  masaustu: 'Tahtanın masaüstü yanıt vermedi.',
  kurulum: 'Tahtada bir kurulum sürüyor. Bitince yeniden deneyin.',
  sistem: 'Bu, tahtanın sistemine ait olduğu için kaldırılamaz.',
  depo: 'Pardus deposuna ulaşılamadı.',
  'depoda-yok': 'Program Pardus deposunda bulunamadı.',
  gereksinim: 'Programın gerektirdiği paketler kurulamıyor.',
  korunan: 'Bu klasör tahtanın çalışması için gereklidir; taşınamaz ve silinemez.',
  ad: 'Bu ad kullanılamaz. Ad boş olamaz ve “/” içeremez.',
  icine: 'Bir klasör kendi içine taşınamaz.',
  acilmadi: 'Tahtada bunu açacak bir program bulunamadı.',
  degisti: 'Bu klasör artık başka bir yeri gösteriyor. Klasörü yeniden açıp deneyin.',
  kilitli: 'Ekran kilitliyken görüntü değiştirilemez. Önce kilidi açın.',
  'geri-dondu': 'Süre dolduğu için tahta önceki görüntüye döndü.',
  'ekran-cok': 'Tahtaya birden çok ekran bağlı. Görüntü ayarı tahtanın başından yapılır.',
  'ekran-yanitsiz': 'Ekran yanıt vermedi. Biraz sonra yeniden deneyin.',
  giris: 'Tahta bu ayarı kabul etmedi; önceki ayar duruyor.',
  gerekli: 'Tahta ya da bu bağlantı buna ihtiyaç duyuyor; buradan durdurulamaz.',
  'uzun-surdu': 'Kayıtlarda arama çok uzun sürdü. Zamanı ya da önemi daraltıp yeniden deneyin.',
  'terminal-cok': 'Çok sayıda terminal açık. Birini kapatıp yeniden deneyin.',
  mesgul: 'Önceki işlem sürüyor. Yarım dakika sonra yeniden deneyin.',
  baglanti: 'Tahtaya bağlı değilsiniz.',
  kesildi: 'Bağlantı kesildi. Tahtada başlamış bir dosya işlemi orada tamamlanır.',
}
/** The board's own words help only with these. */
const WITH_DETAIL = new Set(['olmadi', 'program'])

export function refusal(code: string, detail = ''): string {
  const text = REFUSALS[code] ?? 'İşlem tamamlanamadı.'
  const more = detail.trim().split('\n').at(-1)
  return WITH_DETAIL.has(code) && more ? `${text} (${more})` : text
}

export function why(error: unknown): string {
  return error instanceof Refused ? refusal(error.code, error.detail) : refusal('olmadi')
}
