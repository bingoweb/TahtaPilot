// Everything that can be reached by writing what it is called (Ctrl+K).
import type { IconName } from '@tahtapilot/assets'
import { areasFor, areaOf, has, PAGES, type PageName } from './pages.ts'
import type { Ability } from './requests.ts'
import { fold } from './text.ts'

export type Command = {
  title: string
  /** Where it is, or what it does. */
  about: string
  icon: IconName
  /** What else it is looked for by. */
  words?: string
  run: () => void
}

/** What stands on a page, by the names people give it. */
/** The last: the request without which it cannot be done. */
const THINGS: [PageName, string, string?, Ability?][] = [
  ['boards', 'Tahtaların durumu', 'sınıflar hepsi tümü'],
  ['settings', 'Ses düzeyi', 'hoparlör sesi aç kıs kapat sessiz'],
  ['settings', 'Mikrofon', '', 'panel.set'],
  ['settings', 'Parlaklık', 'ekran ışığı karşıtlık kontrast', 'panel.set'],
  ['settings', 'Gece ışığı', 'mavi ışık sarı göz', 'panel.set'],
  ['settings', 'Çözünürlük', 'görüntü 4k öğelerin boyutu ölçek', 'panel.set'],
  ['settings', 'Yazı boyutu', 'büyük harf', 'panel.set'],
  ['look', 'Duvar kâğıdı', 'arka plan masaüstü resmi'],
  ['look', 'Varsayılan programlar', 'hangi programla açılsın pdf sunu'],
  ['look', 'Yazı tipleri', 'font dik temel abece'],
  ['devices', 'Yazıcı ekle', 'baskı çıktı printer', 'printers.add'],
  ['devices', 'Bekleyen yazdırmalar', 'baskı kuyruğu çıktı iptal'],
  ['devices', 'Bluetooth aygıtı eşleştir', 'kulaklık hoparlör fare klavye kablosuz', 'bluetooth.pair'],
  ['users', 'Parola değiştir', 'şifre hesap', 'users.password'],
  ['users', 'Yeni hesap aç', 'kullanıcı ekle öğretmen öğrenci', 'users.new'],
  ['power', 'Otomatik giriş', 'açılışta parola sormasın oturum', 'login.set'],
  ['power', 'Hesap değiştir', 'oturumu kapat çıkış', 'login.now'],
  ['power', 'Akşam kapanması', 'kendiliğinden kapansın saat', 'tasks.set'],
  ['power', 'Çalışma biçimi', 'güç tasarrufu yüksek başarım performans', 'power.profile'],
  ['power', 'Tahtayı uyut', 'uyku askıya al uyandır', 'power.sleep'],
  ['power', 'Tahtayı kapat', 'güç kapatma'],
  ['advanced', 'Ekranın kararması', 'boşta kalınca kapanması süre ekran koruyucu', 'advanced.screen'],
  ['advanced', 'Uyku', 'boşta kalınca uyusun askıya al', 'advanced.sleep'],
  ['advanced', 'Güç düğmesine basılınca', 'kapansın sorsun', 'advanced.button'],
  ['advanced', 'USB bellek izni', 'flash yasakla engelle kapat', 'advanced.usb'],
  ['advanced', 'Bildirimleri kapat', 'ileti uyarı ders sırasında', 'advanced.notices'],
  ['advanced', 'Ders saatlerinde yeniden başlamasın', 'windows güncelleme etkin saatler', 'advanced.hours'],
  ['advanced', 'Güncellemelere ara ver', 'windows duraklat ertele sınav haftası', 'advanced.pause'],
  ['tweaks', 'Reklam ve önerileri kapat', 'windows başlat menüsü kilit ekranı', 'tweaks.set'],
  ['tweaks', 'Haberler ve hava durumu', 'windows görev çubuğu bileşen', 'tweaks.set'],
  ['tweaks', 'Belleklerin kendiliğinden çalışması', 'windows otomatik kullan autorun virüs', 'tweaks.set'],
  ['tweaks', 'Dosya uzantılarını göster', 'windows gezgin virüs', 'tweaks.set'],
  ['system', 'Saat ve saat dilimi', 'tarih', 'system.zone'],
  ['system', 'Dil ve klavye', 'türkçe ingilizce q f', 'system.language'],
  ['system', 'Tahtanın adı', 'bilgisayar adı hostname', 'system.name'],
  ['system', 'Seri numarası ve model', 'donanım işlemci'],
  ['network', 'Kablosuz ağa bağlan', 'wifi wi-fi internet parola', 'net.join'],
  ['network', 'Bağlantıyı denetle', 'internet yok yavaş hız testi ping', 'net.check'],
  ['network', 'IP adresi ve DNS', 'sabit adres ağ geçidi', 'net.set'],
  ['web', 'Site kapat', 'engelle yasakla aç oyun sosyal ağ internet filtre'],
  ['web', 'Açılış sayfası', 'ana sayfa chrome firefox'],
  ['web', 'Yer imleri', 'sık kullanılanlar favori bağlantı'],
  ['web', 'Geçmişi ve açık hesapları sil', 'çerez gizlilik gizli pencere'],
  ['web', 'Güvenli arama', 'google çocuk'],
  ['wall', 'Açık kapılar', 'port bağlantı noktası firewall'],
  ['updates', 'Bekleyen güncellemeler', 'pardus sürüm yükselt'],
  ['updates', 'Kurulum geçmişi', 'ne kuruldu'],
  ['updates', 'Depolar', 'paket kaynakları sources'],
  ['programs', 'Yeni program kur', 'yükle indir mağaza', 'packages.store'],
  ['programs', 'Program kaldır', 'sil', 'packages.remove'],
  ['scenes', 'Yeni senaryo', 'makro tek düğme derse başla sınav sunum'],
  ['tasks', 'Gece temizliği', 'gereksiz dosyalar'],
  ['tasks', 'Sabah hazırlığı', 'ders öncesi'],
  ['health', 'Uyarılar', 'sorun hata arıza'],
  ['health', 'Sıcaklık', 'ısınma'],
  ['health', 'Açılış süresi', 'yavaş açılıyor'],
  ['health', 'Takılı USB aygıtları', 'donanım bellek'],
  ['events', 'Tahtada neler oldu', 'zaman çizgisi geçmiş elektrik kesildi kapandı kim girdi takıldı'],
  ['disks', 'Yer kaplayanlar', 'disk dolu büyük klasör'],
  ['disks', 'USB belleği çıkar', 'flash güvenle kaldır biçimlendir'],
  ['processes', 'Donan programı sonlandır', 'görev yöneticisi işlemci bellek'],
  ['files', 'Çöp kutusu', 'silinen geri getir'],
  ['files', 'USB bellekteki dosyalar', 'flash'],
]

export function places(go: (page: PageName) => void, said?: readonly string[], can: (request: Ability) => boolean = () => true): Command[] {
  const pages = areasFor(said).flatMap((a) => a.pages).map((page): Command => {
    const area = areaOf(page)
    const about = area && area.pages.length > 1 ? `${area.label} sayfası` : 'Sayfa'
    return { title: PAGES[page].title, about, icon: PAGES[page].icon, words: area?.label ?? '', run: () => go(page) }
  })
  const things = THINGS.filter(([page, , , needs]) => has(said, page) && (!needs || can(needs))).map(([page, title, words = '']): Command => ({ title, about: PAGES[page].title, icon: PAGES[page].icon, words, run: () => go(page) }))
  return [...pages, ...things]
}

/** 0 is the best; null when it is something else. */
function far(of: Command, words: string[]): number | null {
  const title = fold(of.title)
  const rest = ` ${fold(`${of.words ?? ''} ${of.about}`)}`
  let sum = 0
  for (const word of words) {
    if (title.startsWith(word)) continue
    if (title.includes(` ${word}`)) sum += 1
    else if (rest.includes(` ${word}`)) sum += 3
    else if (title.includes(word)) sum += 4
    else return null
  }
  return sum
}

const MOST = 9
export function find(all: Command[], typed: string): Command[] {
  const words = fold(typed).split(/\s+/).filter(Boolean)
  if (!words.length) return all.slice(0, MOST)
  const found = all.flatMap((of, i) => {
    const at = far(of, words)
    return at === null ? [] : [{ of, at, i }]
  })
  return found.toSorted((a, b) => a.at - b.at || a.i - b.i).slice(0, MOST).map((f) => f.of)
}

/** Without what a paste may bring along: in the terminal Ctrl+O, for one, would run the line. */
export const plain = (typed: string) => typed.replaceAll(/\p{Cc}/gu, '').trim()

/** "eba.gov.tr" → "https://eba.gov.tr"; null when it is no address. */
export function address(typed: string): string | null {
  const text = typed.trim()
  if (/\s/.test(text)) return null
  const whole = /^https?:\/\//i.test(text) ? text : `https://${text}`
  // Not "ders.pdf" alone: a name needs an ending of letters, and files have those too.
  if (/^[^/]+\.(pdf|docx?|pptx?|xlsx?|txt|png|jpe?g|mp[34]|zip|rar|7z|gz|deb|od[tsp]|csv|html?)$/i.test(text)) return null
  // Nor somebody's e-mail.
  if (/^[^/]*@/.test(text)) return null
  const host = URL.parse(whole)?.hostname ?? ''
  if (/^\d+(\.\d+){3}$/.test(host)) return /^(https?:\/\/)?\d+(\.\d+){3}/i.test(text) ? whole : null
  return /^[^.].*\.\p{L}{2,}$/u.test(host) ? whole : null
}

/** The name of the site an address belongs to, as the browsers write it; what is under it belongs to it. */
export function site(typed: string): string | null {
  const whole = address(typed)
  const host = (whole && URL.parse(whole)?.hostname) ?? ''
  return host.replace(/^www\.(?=.+\.)/, '') || null
}
