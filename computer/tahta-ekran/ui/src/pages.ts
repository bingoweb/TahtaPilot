// Every page and where it stands: nine areas, each with its pages under it
// (docs/DESIGN.md §9).
import { createContext } from 'preact'
import { useContext } from 'preact/hooks'
import type { IconName } from '@tahtapilot/assets'

export type PageName = 'overview' | 'screen' | 'files' | 'programs' | 'updates' | 'scenes' | 'tasks' | 'settings' | 'look' | 'power' | 'network' | 'startup' | 'users' | 'devices' | 'health' | 'events' | 'web' | 'wall' | 'disks' | 'system' | 'terminal' | 'processes' | 'services' | 'timers' | 'logs'
export const PAGES: Record<PageName, { title: string; icon: IconName }> = {
  overview: { title: 'Genel bakış', icon: 'genel-bakis' },
  screen: { title: 'Canlı ekran', icon: 'tahta' },
  files: { title: 'Dosyalar', icon: 'klasor' },
  programs: { title: 'Kur ve kaldır', icon: 'programlar' },
  startup: { title: 'Açılış programları', icon: 'acilis' },
  updates: { title: 'Güncellemeler', icon: 'guncelleme' },
  scenes: { title: 'Senaryolar', icon: 'devam' },
  tasks: { title: 'Otomatik görevler', icon: 'gorev' },
  timers: { title: 'Zamanlanmış görevler', icon: 'gecmis' },
  settings: { title: 'Ses ve ekran', icon: 'ayarlar' },
  look: { title: 'Görünüm', icon: 'gorsel' },
  devices: { title: 'Yazıcı ve Bluetooth', icon: 'yazici' },
  power: { title: 'Kilit ve güç', icon: 'guc' },
  users: { title: 'Kullanıcılar', icon: 'kullanici' },
  system: { title: 'Sistem ve saat', icon: 'bilgi' },
  network: { title: 'Bağlantılar', icon: 'baglanti' },
  web: { title: 'Tarayıcılar', icon: 'dunya' },
  wall: { title: 'Güvenlik duvarı', icon: 'kalkan' },
  health: { title: 'Sağlık ve donanım', icon: 'saglik' },
  events: { title: 'Olaylar', icon: 'gecmis' },
  disks: { title: 'Depolama', icon: 'disk' },
  processes: { title: 'İşlemler', icon: 'islemler' },
  services: { title: 'Hizmetler', icon: 'hizmet' },
  logs: { title: 'Günlükler', icon: 'gunluk' },
  terminal: { title: 'Terminal', icon: 'terminal' },
}

export type Area = { label: string; icon: IconName; pages: [PageName, ...PageName[]] }
export const AREAS: Area[] = [
  { label: 'Genel', icon: 'genel-bakis', pages: ['overview'] },
  { label: 'Canlı ekran', icon: 'tahta', pages: ['screen'] },
  { label: 'Dosyalar', icon: 'klasor', pages: ['files'] },
  { label: 'Programlar', icon: 'programlar', pages: ['programs', 'updates', 'startup'] },
  { label: 'Görevler', icon: 'gorev', pages: ['scenes', 'tasks', 'timers'] },
  { label: 'Ayarlar', icon: 'ayarlar', pages: ['settings', 'look', 'devices', 'users', 'power', 'system'] },
  { label: 'Ağ', icon: 'baglanti', pages: ['network', 'web', 'wall'] },
  { label: 'Bakım', icon: 'saglik', pages: ['health', 'events', 'disks', 'processes', 'services', 'logs'] },
  { label: 'Terminal', icon: 'terminal', pages: ['terminal'] },
]
export const areaOf = (page: PageName) => AREAS.find((a) => a.pages.includes(page))

/** Where a page is, as the board's own command line would write it. */
export function pathOf(page: PageName): string {
  const area = areaOf(page)
  const way = page === 'overview' || !area ? [] : area.pages.length > 1 ? [area.label, PAGES[page].title] : [PAGES[page].title]
  return `tahta:${['~', ...way.map((name) => name.toLocaleLowerCase('tr-TR').replaceAll(' ', '-'))].join('/')}#`
}

/** What is put on the board's screen for those in the room. */
export type Shown = { what: 'message' | 'page'; text: string }
export type Here = {
  page: PageName
  go: (page: PageName) => void
  show: (shown: Shown) => void
  /** Written into the terminal; Enter is the user's. */
  type: (command: string) => void
}
export const HereContext = createContext<Here>({ page: 'overview', go: () => undefined, show: () => undefined, type: () => undefined })
export const useHere = () => useContext(HereContext)
