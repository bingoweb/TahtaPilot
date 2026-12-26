// Every page and where it stands: nine areas, each with its pages under it
// (docs/DESIGN.md §9).
import { createContext } from 'preact'
import { useContext } from 'preact/hooks'
import type { IconName } from '@tahtapilot/assets'
import type { Ability, RequestName } from './requests.ts'

export type PageName = 'overview' | 'boards' | 'screen' | 'files' | 'programs' | 'updates' | 'scenes' | 'tasks' | 'settings' | 'look' | 'power' | 'advanced' | 'tweaks' | 'network' | 'startup' | 'users' | 'devices' | 'health' | 'events' | 'web' | 'wall' | 'disks' | 'system' | 'terminal' | 'processes' | 'services' | 'timers' | 'logs'
export const PAGES: Record<PageName, { title: string; icon: IconName }> = {
  overview: { title: 'Genel bakış', icon: 'genel-bakis' },
  boards: { title: 'Bütün tahtalar', icon: 'tahta' },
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
  advanced: { title: 'İleri ayarlar', icon: 'ayarlar' },
  tweaks: { title: 'Windows ayrıntıları', icon: 'programlar' },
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
  { label: 'Genel', icon: 'genel-bakis', pages: ['overview', 'boards'] },
  { label: 'Canlı ekran', icon: 'tahta', pages: ['screen'] },
  { label: 'Dosyalar', icon: 'klasor', pages: ['files'] },
  { label: 'Programlar', icon: 'programlar', pages: ['programs', 'updates', 'startup'] },
  { label: 'Görevler', icon: 'gorev', pages: ['scenes', 'tasks', 'timers'] },
  { label: 'Ayarlar', icon: 'ayarlar', pages: ['settings', 'look', 'devices', 'users', 'power', 'advanced', 'tweaks', 'system'] },
  { label: 'Ağ', icon: 'baglanti', pages: ['network', 'web', 'wall'] },
  { label: 'Bakım', icon: 'saglik', pages: ['health', 'events', 'disks', 'processes', 'services', 'logs'] },
  { label: 'Terminal', icon: 'terminal', pages: ['terminal'] },
]
export const areaOf = (page: PageName) => AREAS.find((a) => a.pages.includes(page))

/** Only on Windows, whose boards always say what they have. */
export const WINDOWS: ReadonlySet<string> = new Set<PageName | RequestName>(['tweaks', 'tweaks.get', 'tweaks.set', 'advanced.hours', 'advanced.pause'])

/** Whether the board has this page; `said` is what it told, absent on Pardus. The list of all boards is this program's own. */
export const has = (said: readonly string[] | undefined, page: PageName) => page === 'boards' || (said ? said.includes(page) : !WINDOWS.has(page))

/** Whether the board answers this request; `said` as above. */
export const able = (said: ReadonlySet<string> | undefined, request: Ability) => said ? said.has(request) : !WINDOWS.has(request)

/** The areas with only the pages the board has. */
export function areasFor(said: readonly string[] | undefined): Area[] {
  return AREAS.flatMap((area) => {
    const [first, ...rest] = area.pages.filter((page) => has(said, page))
    return first ? [{ ...area, pages: [first, ...rest] as Area['pages'] }] : []
  })
}

/** What is put on the board's screen for those in the room. */
export type Shown = { what: 'message' | 'page'; text: string }
export type Here = {
  page: PageName
  go: (page: PageName) => void
  show: (shown: Shown) => void
  /** Opens the list of boards. */
  boards: () => void
  /** Written into the terminal; Enter is the user's. */
  type: (command: string) => void
}
export const HereContext = createContext<Here>({ page: 'overview', go: () => undefined, show: () => undefined, boards: () => undefined, type: () => undefined })
export const useHere = () => useContext(HereContext)
