// What happened at the board, as sentences on one line of time.
import type { IconName } from '@tahtapilot/assets'
import { duration, refusal, userName } from './text.ts'
import type { Happened, Past } from './types.ts'

export type Group = 'power' | 'login' | 'devices' | 'network' | 'programs' | 'trouble' | 'remote'
export const GROUPS: [Group | 'all', string][] = [
  ['all', 'Hepsi'], ['trouble', 'Sorunlar'], ['power', 'Güç'], ['login', 'Oturum'], ['devices', 'Aygıtlar'], ['network', 'Ağ'], ['programs', 'Programlar'], ['remote', 'Uzaktan'],
]
export type Event = {
  at: number
  group: Group
  icon: IconName
  text: string
  /** The board's own word for it. */
  raw?: string
  count?: number
  tone?: 'red' | 'amber'
}

/** What is changed from here, by the name of its request. */
const REMOTE: Record<string, string> = {
  'sound.set': 'ses ayarı', 'sound.test': 'ses denemesi', 'panel.set': 'ekranın parlaklığı', 'screen.night': 'gece ışığı', 'screen.text': 'yazı boyutu',
  'screen.try': 'görüntü ayarı denemesi', 'screen.keep': 'görüntü ayarı', 'screen.back': 'önceki görüntüye dönüş',
  'window.close': 'pencere kapatma', 'window.kill': 'pencereyi zorla kapatma', 'programs.open': 'program açma',
  'packages.install': 'program kurma', 'packages.install-file': 'dosyadan program kurma', 'packages.remove': 'program kaldırma', 'packages.upgrade': 'güncelleme', 'packages.refresh': 'güncelleme listesini yenileme',
  'power.lock': 'ekranı kilitleme', 'wake.send': 'başka bir tahtayı açma isteği', 'power.unlock': 'kilidi açma', 'power.restart': 'yeniden başlatma', 'power.off': 'kapatma', 'power.sleep': 'uyutma', 'power.profile': 'çalışma biçimi',
  'files.new': 'yeni klasör', 'files.new-file': 'yeni dosya', 'files.pack': 'sıkıştırma', 'files.unpack': 'arşivden çıkarma', 'files.set-rights': 'dosya izinlerini değiştirme',
  'trash.restore': 'çöp kutusundan geri getirme', 'trash.delete': 'çöp kutusundan silme',
  'files.trash': 'çöp kutusuna taşıma', 'files.open': 'dosya açma', 'files.copy': 'kopyalama', 'files.move': 'taşıma', 'files.rename': 'yeniden adlandırma', 'files.write': 'dosya düzenleme',
  'show.message': 'mesaj gösterme', 'show.page': 'web sayfası açma', 'scene.run': 'senaryo çalıştırma', 'scene.set': 'senaryo düzenleme',
  'web.set': 'tarayıcı kuralları', 'users.password': 'parola değiştirme', 'users.new': 'yeni hesap', 'users.delete': 'hesap silme', 'login.now': 'hesap değiştirme', 'login.set': 'otomatik giriş', 'login.out': 'oturumu kapatma',
  'users.name': 'hesabın adını değiştirme', 'users.admin': 'yöneticilik yetkisini değiştirme', 'users.lock': 'hesabı açma ya da kapatma',
  'services.start': 'hizmeti başlatma', 'services.stop': 'hizmeti durdurma', 'services.restart': 'hizmeti yeniden başlatma', 'services.begin': 'hizmeti başlatma', 'services.enable': 'hizmeti açılışa ekleme', 'services.disable': 'hizmeti açılıştan çıkarma',
  'timers.set': 'zamanlanmış görev ayarı', 'timers.run': 'zamanlanmış görevi çalıştırma',
  'printers.add': 'yazıcı ekleme', 'printers.main': 'varsayılan yazıcıyı seçme', 'printers.pause': 'yazıcıyı duraklatma', 'printers.resume': 'yazıcıyı sürdürme', 'printers.test': 'deneme sayfası yazdırma', 'printers.cancel': 'yazdırmayı iptal etme', 'printers.delete': 'yazıcı silme',
  'bluetooth.power': 'Bluetooth’u açma ya da kapatma', 'bluetooth.pair': 'Bluetooth eşleştirme', 'bluetooth.connect': 'Bluetooth aygıtına bağlanma', 'bluetooth.disconnect': 'Bluetooth aygıtından ayrılma', 'bluetooth.forget': 'Bluetooth aygıtını unutma',
  'net.up': 'ağa bağlanma', 'net.down': 'ağ bağlantısını kesme', 'net.set': 'adres ayarı', 'net.join': 'kablosuz ağa bağlanma', 'net.forget': 'ağı unutma', 'net.auto': 'ağa kendiliğinden bağlanma ayarı', 'net.wifi': 'kablosuz ağı açma ya da kapatma', 'net.keep': 'ağ ayarını onaylama', 'net.back': 'önceki ağ ayarına dönüş',
  'look.wallpaper': 'duvar kâğıdı değiştirme', 'look.style': 'duvar kâğıdının yerleşimi', 'look.open': 'varsayılan programı seçme', 'look.font-add': 'yazı tipi ekleme', 'look.font-remove': 'yazı tipi silme',
  'wall.set': 'güvenlik duvarı ayarı', 'wall.keep': 'güvenlik duvarını onaylama', 'disks.mount': 'belleği açma', 'sources.set': 'depo ayarı', 'health.clear': 'hata işaretini temizleme', 'proc.nice': 'işlem önceliği',
  'system.name': 'tahtanın adını değiştirme', 'system.zone': 'saat dilimi', 'system.auto': 'saati internetten alma ayarı', 'system.clock': 'saat ayarı', 'system.language': 'dil değiştirme', 'system.keyboard': 'klavye düzeni',
  'startup.set': 'açılış programı ayarı', 'startup.add': 'açılış programı ekleme', 'startup.remove': 'açılış programı çıkarma',
  'tasks.set': 'otomatik görev ayarı', 'tasks.run': 'görevi şimdi çalıştırma', 'disks.eject': 'belleği çıkarma', 'disks.format': 'bellek biçimlendirme', 'proc.end': 'işlem sonlandırma',
}
export const remote = (name: string) => REMOTE[name] ?? 'ayar değişikliği'

function told(row: Happened['rows'][number]): Event {
  const { at, name, count } = row
  const called = name ? `“${name}”` : ''
  const all = { at, ...(count ? { count } : {}) }
  switch (row.kind) {
    case 'login': return { ...all, group: 'login', icon: 'kullanici', text: `${userName(name ?? '')} oturumu açıldı` }
    case 'logout': return { ...all, group: 'login', icon: 'kullanici', text: `${userName(name ?? '')} oturumu kapandı` }
    case 'plugged': return { ...all, group: 'devices', icon: 'usb', text: `${called} takıldı` }
    case 'unplugged': return { ...all, group: 'devices', icon: 'usb', text: `${called || 'Bir USB aygıtı'} çıkarıldı` }
    case 'offline': {
      const time = row.until == null ? '' : `${duration(Math.max(1, row.until - at) * 1000)} `
      return { ...all, group: 'network', icon: 'baglanti', tone: 'amber', text: `Ağ bağlantısı ${time}kesildi` }
    }
    case 'failed': return { ...all, group: 'trouble', icon: 'hizmet', tone: 'red', text: `${called} hata verdi` }
    case 'killed': return { ...all, group: 'trouble', icon: 'uyari', tone: 'red', text: `Bellek dolduğu için ${called} kapatıldı` }
    case 'button': return { ...all, group: 'power', icon: 'guc', text: 'Tahtanın güç düğmesine basıldı' }
    case 'remote': {
      const ok = row.ended === 'tamam'
      return {
        ...all, group: 'remote', icon: 'duzenle', raw: name ?? '',
        text: `Uzaktan ${remote(name ?? '')}${ok ? '' : `: tamamlanamadı. ${refusal(row.ended ?? '')}`}`,
        ...(ok ? {} : { tone: 'amber' as const }),
      }
    }
  }
}

/** When the board came on and went off; without an end the power went or it hung. */
function power({ on }: Happened): Event[] {
  return on.flatMap((b): Event[] => [
    ...(b.from === null ? [] : [{ at: b.from, group: 'power', icon: 'acilis', text: 'Tahta açıldı' } satisfies Event]),
    ...(b.to === null || b.now ? [] : [
      b.end ? { at: b.to, group: 'power', icon: 'guc', text: b.end === 'again' ? 'Tahta yeniden başlatıldı' : 'Tahta kapatıldı' } satisfies Event
      : { at: b.to, group: 'power', icon: 'uyari', tone: 'red', text: 'Tahta birden kapandı: elektrik kesilmiş ya da tahta donmuş olabilir' } satisfies Event,
    ]),
  ])
}

const DID = { install: 'kuruldu', upgrade: 'güncellendi', downgrade: 'eski sürüme döndü', again: 'yeniden kuruldu', remove: 'kaldırıldı' }
function packages(past: Past[], names: Record<string, string>): Event[] {
  return past.flatMap((p) => p.did.map(({ what, packages: all }): Event => {
    const shown = all.slice(0, 3).map(({ name }) => names[name] ?? name).join(', ')
    const rest = all.length > 3 ? ` ve ${all.length - 3} paket daha` : ''
    const at = Math.floor(new Date(p.when.replace(' ', 'T')).getTime() / 1000)
    return { at, group: 'programs', icon: 'programlar', text: `${shown}${rest} ${DID[what]}${p.failed ? ', ama tamamlanamadı' : ''}`, ...(p.failed ? { tone: 'amber' as const } : {}) }
  }))
}

/** The newest first, only what is between `from` and `to`. */
export function timeline(of: Happened, past: Past[], names: Record<string, string>, from: number, to: number): Event[] {
  return [...of.rows.map(told), ...power(of), ...packages(past, names)]
    .filter((e) => e.at >= from && e.at < to)
    .toSorted((a, b) => b.at - a.at)
}

/** The whole day, in seconds; it may have 23 or 25 hours. */
export function dayOf(ago: number, now = new Date()): { from: number; to: number } {
  const start = (days: number) => Math.floor(new Date(now.getFullYear(), now.getMonth(), now.getDate() + days).getTime() / 1000)
  return { from: start(-ago), to: start(1 - ago) }
}

const long = new Intl.DateTimeFormat('tr-TR', { day: 'numeric', month: 'long', weekday: 'long' })
export function dayName(ago: number, now = new Date()): string {
  return ['Bugün', 'Dün'][ago] ?? long.format(new Date(dayOf(ago, now).from * 1000))
}

/** Where the board was on, as parts of the day between 0 and 1. */
export function spans(of: Happened, from: number, to: number, now = Date.now() / 1000): { left: number; width: number }[] {
  const part = (at: number) => Math.min(1, Math.max(0, (at - from) / (to - from)))
  return of.on.flatMap((b) => {
    const left = part(b.from ?? from)
    const width = part(b.now ? now : b.to ?? now) - left
    return width > 0 ? [{ left, width }] : []
  })
}
