// A board that is made up, for looking at the pages in a browser. Not in the program.
import requests from '../../../../contracts/yonetim-istekler.json'
import { PAGES } from './pages.ts'
import { receive, Refused } from './bridge.ts'
import type { Look } from './others.ts'
import type { RequestName } from './requests.ts'
import type { Advanced, Bluetooth, BoardSettings, Checked, Device, Disk, Gate, Happened, Health, Job, LogLine, Looks, Network, Offer, Opens, Person, Pc, Printers, Process, Row, Scene, Service, Settings, Source, Status, System, Timer, Wall, Web, WebRules } from './types.ts'

const home = '/home/ogretmen'
let silentBoardAsked = false
const day = (ago: number, hour = 10) => Math.floor(new Date(2026, 11, 19 - ago, hour, 24).getTime() / 1000)
const row = (name: string, bytes: number | null, ago: number): Row => ({ name, folder: bytes === null, size: bytes, changed: day(ago, 8 + (ago % 8)), link: false })
const tree: Record<string, Row[]> = {
  [`${home}/Masaüstü`]: [
    row('Matematik', null, 1), row('Fen Bilimleri', null, 3), row('Türkçe Okuma Metinleri', null, 8),
    row('Kesirler Sunusu.pptx', 4_812_000, 1), row('Çarpma Alıştırmaları.pdf', 812_400, 2), row('Gezegenler.png', 2_104_000, 4),
    row('Istiklal Marsi.mp3', 3_702_000, 30), row('Deney Videosu.mp4', 148_220_000, 5), row('Ders Notları.txt', 1_840, 0), row('Yoklama.xlsx', 18_200, 0),
    row('.gizli', 20, 9),
  ],
  [`${home}/Masaüstü/Matematik`]: [row('Geometri.pdf', 1_240_000, 2), row('Problem Çözme.docx', 44_000, 6)],
  [`${home}/Belgeler`]: [], '/home': [row('ogretmen', null, 0)], '/': [row('etc', null, 12), row('home', null, 90), row('usr', null, 12)], '/etc': [row('hosts', 220, 90)],
}
let scenes: Scene[] = [
  { name: 'Derse başla', steps: [{ do: 'unlock' }, { do: 'close' }, { do: 'volume', level: 40 }, { do: 'brightness', level: 100 }, { do: 'program', id: 'xournalpp.desktop' }, { do: 'page', address: 'https://www.eba.gov.tr' }] },
  { name: 'Sınav', steps: [{ do: 'close' }, { do: 'mute' }, { do: 'message', text: 'Sınav başladı. Başarılar!', stays: true }] },
]
/** A school day: on from 07.40 to 16.10, with a power cut at noon. */
function happened(from: number, to: number): Happened {
  const at = (h: number, m: number) => from + h * 3600 + m * 60
  const now = Date.now() / 1000
  const rows: Happened['rows'] = [
    { at: at(7, 41), kind: 'login', name: 'ogretmen' }, { at: at(8, 32), kind: 'plugged', name: 'DataTraveler 3.0' }, { at: at(9, 12), kind: 'unplugged', name: 'DataTraveler 3.0' },
    { at: at(9, 40), kind: 'remote', name: 'show.message', ended: 'tamam' }, { at: at(9, 41), kind: 'remote', name: 'sound.set', ended: 'tamam', count: 4 }, { at: at(10, 5), kind: 'offline', until: at(10, 7) },
    { at: at(10, 50), kind: 'failed', name: 'cups.service', count: 3 }, { at: at(11, 20), kind: 'killed', name: 'chrome' }, { at: at(12, 31), kind: 'login', name: 'ogretmen' },
    { at: at(13, 15), kind: 'remote', name: 'files.copy', ended: 'dolu' }, { at: at(16, 10), kind: 'button' },
  ]
  const on: Happened['on'] = [{ from: at(12, 30), to: at(16, 10), now: false, end: 'off' }, { from: at(7, 40), to: at(12, 4), now: false, end: null }]
  return { rows: rows.filter((r) => r.at < now).toReversed(), on: to > now ? on.map((b) => ({ ...b, to: Math.min(b.to ?? now, now) })).filter((b) => (b.from ?? 0) < now) : on, more: false }
}
let settings: Settings = {
  clean: { on: true, at: '02:00', days: 'all' },
  prepare: { on: true, at: '08:10', days: 'weekdays', volume: 60, programs: ['xournalpp.desktop', 'google-chrome.desktop'] },
  off: { on: false, at: '18:00', days: 'all' },
}
const board: BoardSettings = {
  sound: {
    outputs: [
      { id: 'usb', name: 'AC511 Sound Bar Analog Stereo', main: false, level: 39, muted: false, screen: false },
      { id: 'hdmi', name: 'Dahili Ses', main: true, level: 40, muted: false, screen: true },
    ],
    microphones: [{ id: 'mic', name: 'AC511 Sound Bar Analog Stereo', main: true, level: 100, muted: false, screen: false }],
  },
  screen: {
    picture: {
      mode: '4k', scale: 2,
      modes: [{ id: '4k', wide: 3840, high: 2160, scales: [1, 2, 3] }, { id: 'qhd', wide: 2560, high: 1440, scales: [1, 2] }, { id: 'hd', wide: 1920, high: 1080, scales: [1] }],
    },
    text: 100,
    night: { on: false, warmth: 5500 },
  },
  panel: { brightness: 97, contrast: 100, volume: 15 },
  profile: { now: 'balanced', all: ['performance', 'balanced', 'power-saver'] },
}
let before: { mode: string | null; scale: number | null } | null = null

function setSound(given: Record<string, unknown>): null {
  const all = (given['kind'] === 'output' ? board.sound?.outputs : board.sound?.microphones) ?? []
  const { kind: _, id, ...part } = given
  if (part['main']) for (const one of all) one.main = false
  const one = all.find((d) => d.id === id)
  if (one) Object.assign(one, part as Partial<Device>)
  return null
}

function setScreen(what: string, given: Record<string, unknown>): unknown {
  const picture = board.screen?.picture
  if (!board.screen || !picture) return null
  if (what === 'text') board.screen.text = given['size'] as number
  else if (what === 'night') board.screen.night = given as { on: boolean; warmth: number }
  else if (what === 'try') {
    before = { mode: picture.mode, scale: picture.scale }
    Object.assign(picture, given)
    setTimeout(() => before && Object.assign(picture, before), 23_000)
    return { seconds: 20 }
  } else {
    if (what === 'back') Object.assign(picture, before)
    before = null
  }
  return null
}
const programs = ['Çizim', 'Dosyalar', 'GIMP', 'Google Chrome', 'Hesap Makinesi', 'LibreOffice Impress', 'LibreOffice Writer', 'Metin Düzenleyici', 'Müzik Çalar', 'Pardus Mağaza', 'VLC', 'Xournal++']
let locked = false
let auto: string | null = null
let windows = [
  { id: 1, program: 'Google Chrome', title: 'Eğitim Bilişim Ağı - Google Chrome' },
  { id: 2, program: 'LibreOffice Impress', title: 'Kesirler Sunusu.pptx' },
]
let ticks = 0
const cpu: [number, number] = [0, 0]
const net: [number, number] = [0, 0]
const pc: Pc = { link: 'live', why: '', down: null, strip: null, sound: false, smooth: false, recording: null, held: false, seen: true, board: { id: 'a'.repeat(64), name: 'Benim tahtam' }, boards: [{ id: 'a'.repeat(64), name: 'Benim tahtam', wakes: true, usb: true }, { id: 'b'.repeat(64), name: 'Ek bina ikinci kat 3-B sınıfı', wakes: true }], adding: '', waking: [] }
/** With `?tahtalar=12` in the address this computer manages twelve boards. */
const many = Number(new URLSearchParams(globalThis.location.search).get('tahtalar'))
if (many) pc.boards.length = Math.min(many, pc.boards.length)
for (let i = pc.boards.length; i < many; i++) pc.boards.push({ id: String(10 + i).repeat(32), name: `${1 + (i % 4)}-${'ABC'[i % 3]} sınıfı`, wakes: i % 2 === 0 })
/** What the example boards keep; the eleventh has no room for another scene, the third does not know the switching off. */
const theirs = new Map<number, { scenes: Scene[]; settings: Settings; rules: WebRules }>()
function there(at: number) {
  const { off, ...now } = settings
  const older = { ...now, clean: { ...now.clean, on: false } }
  const full = Array.from({ length: 24 }, (_, i): Scene => ({ name: `Ders ${i + 1}`, steps: [{ do: 'close' }] }))
  const kept = theirs.get(at) ?? {
    scenes: at === 10 ? full : at % 3 ? scenes : scenes.slice(0, 1),
    settings: at === 2 ? older : { ...older, ...(off && { off }) },
    rules: { blocked: [], home: null, marks: [], open: false, forget: false, safe: false },
  }
  theirs.set(at, kept)
  return kept
}
/** The installations on the example boards: a while of each kind, and one fails. */
const begun = new Map<number, { since: number; work: Job['work']; package: string }>()
function jobAt(at: number): Job | null {
  const one = begun.get(at)
  if (!one) return null
  const s = (Date.now() - one.since) / 1000
  const about = { work: one.work, package: one.package }
  if (s < 40) return { ...about, state: 'downloading', part: s / 40 }
  if (s < 80) return { ...about, state: 'installing', part: (s - 40) / 40 }
  return at === 5 ? { ...about, state: 'failed', why: 'dolu' } : { ...about, state: 'done' }
}
/** What the example boards say to the same request: one is away, one is lost, some are locked. */
function passed(id: string, what: RequestName, given: Record<string, unknown>): unknown {
  const at = pc.boards.findIndex((b) => b.id === id)
  if (at === 4) throw new Refused('tahta-ulasilmadi')
  if (at === 6 && what !== 'scene.get') throw new Refused('kesildi')
  if (at % 5 === 3 && what.startsWith('show.')) throw new Refused('ekran-kilitli')
  switch (what) {
    case 'show.message': case 'show.page': case 'power.off': return null
    case 'power.lock': return true
    case 'scene.get': return there(at).scenes
    case 'scene.set': there(at).scenes = given['scenes'] as Scene[]; return null
    case 'tasks.get': return { settings: there(at).settings, running: [], clean: null, prepare: null }
    // One keeps something else than it was given.
    case 'tasks.set': if (at !== 7) there(at).settings = given['settings'] as Settings; return null
    case 'web.get': return { browsers: [], kisit: false, rules: there(at).rules }
    case 'web.set':
      if (at === 8 && given['home']) throw new Refused('istek', 'home')
      there(at).rules = given as WebRules
      return null
    case 'scene.run': return answer(what, given)
    // One does not know a program, one has none of them.
    case 'packages.store': return (answer(what, {}) as Offer[]).filter((o) => at !== 2 || o.package !== 'stellarium').map((o) => ({ ...o, installed: at !== 3 && o.installed }))
    case 'packages.install': case 'packages.upgrade':
      if (at === 7) throw new Refused('kurulum')
      begun.set(at, { since: Date.now(), work: what === 'packages.install' ? 'install' : 'upgrade', package: String(given['package'] ?? '') })
      return null
    case 'packages.seen': begun.delete(at); return null
    default: throw new Refused('bilinmiyor', what)
  }
}
/** How another board is: some well, some full or hot, one away from the start. */
function lookAt(id: string): Look {
  const at = pc.boards.findIndex((b) => b.id === id)
  if (at === 4) throw new Refused('tahta-ulasilmadi')
  const now = status()
  const ill = at % 5 === 3
  const quiet = { ...health, failed: [], heat: [{ chip: null, now: 48, most: 100 }], killed: [], boots: [], start: null }
  return {
    status: { ...now, job: jobAt(at), heat: ill ? 93 : 41 + at, disk: ill ? [118_000_000_000, 4_000_000_000] : [118_000_000_000, 60_000_000_000 + at * 1_300_000_000], desktop: at % 3 ? { state: 'open', user: 'ogretmen' } : { state: at % 2 ? 'locked' : 'out', user: 'ogretmen' } },
    health: at === 6 ? null : ill ? { ...quiet, failed: health.failed.slice(0, 1), heat: [{ chip: null, now: 97, most: 100 }] } : quiet,
    updates: { version: '0.63.9', waiting: at % 4 === 2 ? [{ name: 'firefox-esr', old: '140.5.0', new: '140.6.0' }] : [], checked: day(0, 7), restart: false },
    disks: ill ? disks.map((d) => ({ ...d, health: d.health && { ...d.health, well: false, heat: 74 } })) : [],
  }
}

/** With `?dolu` in the address the board is nearly full and hot, so that every warning can be seen. */
const full = new URLSearchParams(globalThis.location.search).has('dolu')

let job: Job | null = null
function status(): Status {
  const load = 0.22 + 0.14 * Math.sin(ticks / 4) + 0.08 * Math.sin(ticks * 1.7)
  ticks += 1
  cpu[0] += 1200
  cpu[1] += 1200 * (1 - load)
  net[0] += 420_000 + 200_000 * Math.sin(ticks)
  net[1] += 38_000
  return {
    cpu: [...cpu], heat: full ? 86 : 54, memory: [8_200_000_000, full ? 900_000_000 : 4_900_000_000], disk: [118_000_000_000, full ? 3_000_000_000 : 71_000_000_000], up: 15_300, net: [...net],
    desktop: locked ? { state: 'locked', user: 'ogretmen' } : { state: 'open', user: 'ogretmen', windows }, job,
    ...(new URLSearchParams(globalThis.location.search).has('windows') && { pages: Object.keys(PAGES) }),
  }
}

const running: Process[] = [
  ['systemd', '/sbin/init', 'root', 12], ['Xorg', '/usr/lib/xorg/Xorg :0 -seat seat0 -auth /var/run/lightdm/root/:0', 'root', 168], ['cinnamon', 'cinnamon --replace', 'ogretmen', 412],
  ['chrome', '/opt/google/chrome/chrome --type=renderer --lang=tr --enable-features=Uzun,Bir,Liste', 'ogretmen', 640], ['soffice.bin', '/usr/lib/libreoffice/program/soffice.bin --impress Kesirler Sunusu.pptx', 'ogretmen', 388],
  ['tahtapilotd', '/opt/tahtapilot/bin/tahtapilotd', 'tahtapilot', 9], ['kworker/0:1', '', 'root', 0], ['cupsd', '/usr/sbin/cupsd -l', 'root', 14],
].map(([name, command, user, mb], i) => ({ pid: i ? 400 + i * 317 : 1, parent: 1, name: name as string, command: command as string, user: user as string, state: 'S', used: 1000, memory: Number(mb) * 1_048_576, nice: 0, start: 100 + i, system: !command }))
let used = 10_000
const sources: Source[] = [['etap', 'yirmiuc'], ['pardus', 'yirmiuc'], ['pardus', 'yirmiuc-deb'], ['guvenlik', 'yirmiuc-deb']].map(([at, suite]) => ({ file: '/etc/apt/sources.list', text: `${at} ${suite}`, on: true, at: `http://depo.etap.org.tr/${at}`, suite: suite as string, areas: 'main contrib non-free non-free-firmware' }))
const timers: Timer[] = ['tahtapilot-update', 'apt-daily', 'fstrim', 'logrotate', 'systemd-tmpfiles-clean', 'ornek-gorev'].map((name, i) => ({ name: `${name}.timer`, about: 'Example of another timer', start: i === 4 ? 'static' : i === 5 ? 'disabled' : 'enabled', on: i < 5, kept: i === 0, task: i === 3, next: i < 5 ? day(0, 22) : null, last: i < 4 ? day(0, 7) : null, does: `${name}.service` }))
const services: Service[] = [
  ['cups', 'CUPS Yazdırma', 'active', 'running', 'enabled'], ['ssh', 'OpenBSD Secure Shell server', 'active', 'running', 'enabled'], ['lightdm', 'Light Display Manager', 'active', 'running', 'enabled'],
  ['ahenk', 'Starts Ahenk at system startup', 'failed', 'failed', 'enabled'], ['bluetooth', 'Bluetooth service', 'active', 'running', 'enabled'], ['alsa-restore', 'Save/Restore Sound Card State', 'active', 'exited', 'static'],
  ['nfs-blkmap', 'pNFS block layout mapping daemon', 'inactive', 'dead', 'disabled'],
].map(([name, about, active, sub, start]) => ({ name: `${name}.service`, about: about as string, active: active as Service['active'], sub: sub as string, start: start as string, kept: name === 'ssh' }))
let lines = 500
const line = (n: number, at: number): LogLine => ({
  cursor: `c${n}`, at, level: n % 17 === 0 ? 3 : n % 11 === 0 ? 4 : 6, who: ['systemd', 'NetworkManager', 'cinnamon-session', 'kernel'][n % 4] ?? '', unit: 'x.service',
  text: n % 17 === 0 ? 'ahenk.service: Main process exited, code=exited, status=1/FAILURE' : n % 11 === 0 ? 'device (wlp0s20f3): supplicant interface state: disconnected -> scanning' : `Started session-${n}.scope - Session ${n} of User ogretmen.`,
})

const printing: Printers = {
  printers: [
    { id: 'TA_UTAX_P_4532_MFP', name: null, state: 'idle', why: null, main: false, auto: true, at: 'implicitclass://TA_UTAX_P_4532_MFP/' },
    { id: '__retmenler_Odas_', name: 'Öğretmenler Odası', state: 'paused', why: 'Paused', main: true, auto: false, at: 'ipp://192.168.1.50:631/ipp/print' },
  ],
  jobs: [{ id: 'TA_UTAX_P_4532_MFP-4', printer: 'TA_UTAX_P_4532_MFP', user: 'etapadmin', size: 38_912, when: 'Thu Nov 26 15:11:19 2026' }],
}
const radio: Bluetooth = { stopped: false, card: true, on: true, devices: [{ id: 'a', name: 'JBL Go 3', kind: 'audio-headset', paired: true, connected: true, battery: 80 }] }
const system: System = {
  name: 'etap', maker: 'Decenta', model: 'S24-RPLP-OPSC28-C', serial: 'ASB20250600004', firmware: '103', system: 'Pardus ETAP GNU/Linux 23 (yirmiuc)', kernel: '6.12.118',
  processor: '12th Gen Intel(R) Core(TM) i5-12500H', cores: 16, graphics: 'Alder Lake-P Integrated Graphics Controller',
  clock: { zone: 'Europe/Istanbul', auto: true, synced: true, now: 0 }, zones: ['Asia/Baku', 'Europe/Istanbul', 'Europe/London'],
  language: 'tr_TR.UTF-8', languages: ['tr_TR.UTF-8', 'en_US.UTF-8'], keyboard: 'tr',
}
const advanced: Advanced = { user: 'ogretmen', screen: 2700, sleep: 0, button: 'off', buttons: ['ask', 'off', 'sleep', 'nothing'], notices: true, stick: true, usb: true, hours: null }
const tweaks: Record<string, boolean> = { oneriler: true, haberler: false, arama: false, oyun: true, tuslar: true, otomatik: false, uzantilar: false, gizlilik: true, acilis: true }
const ago = (hours: number) => Math.floor(Date.now() / 1000 - hours * 3600)
const health: Health = {
  failed: [{ name: 'ahenk.service', about: 'Starts Ahenk at system startup' }],
  heat: [{ chip: 'acpitz', now: 27, most: null }, { chip: 'coretemp', now: full ? 97 : 51, most: 100 }],
  start: { firmware: 9556, loader: 8479, kernel: 2638, system: 9320, slow: [['NetworkManager-wait-online', 6286], ['tahtapilot-update', 888], ['systemd-journal-flush', 868], ['docker', 810]].map(([n, ms]) => ({ name: `${n}.service`, ms: Number(ms) })) },
  boots: [{ from: ago(4), to: ago(0), now: true, end: null }, { from: ago(30), to: ago(4.1), now: false, end: 'again' }, { from: ago(55), to: ago(31), now: false, end: null }, { from: ago(80), to: ago(56), now: false, end: 'off' }],
  killed: [],
  memory: [{ size: '32 GB', kind: 'DDR4', speed: '3200 MT/s', maker: 'Kimtigo Semiconductor (HK) Limited' }, { size: null, kind: null, speed: null, maker: null }],
  usb: [{ name: 'S30A65N-CM-A1-40P_40_0x1447', maker: 'TOUCH_MODE Device' }, { name: 'Dell AC511 USB SoundBar', maker: 'Dell' }, { name: 'USB 10/100 LAN', maker: 'Realtek' }, { name: 'USB Receiver', maker: 'Logitech' }],
}
const people: Person[] = [
  { user: 'etapadmin', name: 'Etap Yetkili', admin: true, locked: false, bare: false, since: 20233, here: true },
  { user: 'ogretmen', name: 'Öğretmen', admin: false, locked: false, bare: false, since: 20233, here: false },
  { user: 'ogrenci', name: 'Sınırlı Erişim', admin: false, locked: true, bare: false, since: 20233, here: false },
]

const network: Network = {
  trial: null, wifi: true,
  devices: [
    { device: 'enx00e04c360131', kind: 'ethernet', state: 'connected', uuid: 'a', address: ['192.168.1.187/24'], gateway: '192.168.1.1', dns: ['192.168.1.1', '8.8.8.8'], hardware: '00:E0:4C:00:00:01', name: 'RTL8152 Fast Ethernet Adapter' },
    { device: 'wlp0s20f3', kind: 'wifi', state: 'disconnected', uuid: null, address: [], gateway: null, dns: [], hardware: '62:B9:77:00:00:02', name: 'Alder Lake-P PCH CNVi WiFi' },
    { device: 'enp1s0', kind: 'ethernet', state: 'unavailable', uuid: null, address: [], gateway: null, dns: [], hardware: 'A4:17:91:00:00:03', name: 'RTL8111 PCI Express Gigabit Ethernet Controller' },
  ],
  saved: [
    { uuid: 'a', name: 'Kablolu bağlantı 2', kind: 'ethernet', auto: true, active: true, method: 'auto', address: '', gateway: '', dns: ['192.168.1.1', '8.8.8.8'] },
    { uuid: 'b', name: 'Kablolu bağlantı 1', kind: 'ethernet', auto: true, active: false, method: 'auto', address: '', gateway: '', dns: [] },
    { uuid: 'c', name: 'Okul Kablosuz', kind: 'wifi', auto: false, active: false, method: 'manual', address: '10.0.4.20/24', gateway: '10.0.4.1', dns: [] },
  ],
}
const gate = (port: number, kind: Gate['kind'], programs: string[], far: boolean): Gate => ({ port, kind, programs, far, open: false, needed: port === 5353 })
const wall: Wall = {
  on: false, trial: false, dropped: null,
  rows: [gate(22, 'tcp', ['sshd'], false), gate(53, 'tcp', ['dotnet'], true), gate(53, 'udp', ['dotnet'], true), gate(631, 'tcp', ['cupsd'], false), gate(5353, 'udp', ['avahi-daemon'], true), gate(5380, 'tcp', ['dotnet'], true), gate(8080, 'tcp', ['docker-proxy'], true)],
}
const web: Web = {
  browsers: ['Google Chrome', 'Firefox'], kisit: false,
  rules: { blocked: ['oyun.com'], home: null, marks: [{ name: 'EBA', address: 'https://www.eba.gov.tr' }], open: false, forget: false, safe: true },
}
const look: Looks = {
  user: 'ogretmen', silent: false, wallpaper: '/usr/share/backgrounds/eba.webp', style: 'zoom',
  pictures: ['eba', ...Array.from({ length: 23 }, (_, i) => `pardus-${i}`)].map((n) => `/usr/share/backgrounds/${n}.webp`),
  opens: ([['web', 'Google Chrome', 'Firefox'], ['pdf', 'Google Chrome', 'Xournal++'], ['slides', 'ONLYOFFICE', 'LibreOffice Impress'], ['documents', 'LibreOffice Writer', 'ONLYOFFICE'], ['tables', 'LibreOffice Calc', 'ONLYOFFICE'], ['pictures', 'Ristretto', 'GIMP'], ['videos', 'Celluloid', 'VLC'], ['sounds', 'Celluloid', 'VLC'], ['texts', 'Metin Düzenleyici'], ['archives']] as string[][])
    .map(([kind = '', ...all]) => ({ kind, now: all[0] ?? null, all: all.map((name) => ({ id: name, name })) })),
  fonts: [{ file: 'Andika-Regular.ttf', family: 'Andika', style: 'Regular' }, { file: 'TTKB-Dik-Temel.ttf', family: 'TTKB Dik Temel Abece', style: 'Regular' }],
}
/** A wallpaper in small, in a shade of its own. */
const small = (path: string) => {
  const hue = [...path].reduce((sum, c) => sum + c.charCodeAt(0) * 7, 0) % 360
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="hsl(${hue} 35% 45%)"/><path d="M0 150l90-70 60 45 70-85 100 110v30H0z" fill="hsl(${hue} 40% 25%)"/></svg>`)}`
}
const disks: Disk[] = [
  {
    path: '/dev/nvme0n1', size: 1_024_209_543_168, name: 'KT1D0TM28P3PA', serial: 'Q', usb: false, loose: false, fixed: false, health: { well: true, heat: 54, hours: 2358, worn: 0, errors: 0 },
    parts: [
      { path: '/dev/nvme0n1p1', size: 98_566_144, kind: 'vfat', name: null, uuid: '1', at: '/boot/efi', used: 286_720, free: 98_068_480, room: 98_355_200 },
      { path: '/dev/nvme0n1p2', size: 991_895_559_680, kind: 'ext4', name: null, uuid: '2', at: '/', used: full ? 900_000_000_000 : 61_739_802_624, free: full ? 25_000_000_000 : 865_222_643_712, room: 975_173_664_768 },
      { path: '/dev/nvme0n1p3', size: 32_214_351_872, kind: 'vfat', name: null, uuid: '3', at: null, used: null, free: null, room: null },
    ],
  },
  { path: '/dev/sda', size: 15_500_000_000, name: 'DataTraveler 3.0', serial: 'S', usb: true, loose: true, fixed: false, health: null, parts: [{ path: '/dev/sda1', size: 15_499_000_000, kind: 'vfat', name: 'DERS', uuid: 'A', at: '/media/ogretmen/DERS', used: 13_900_000_000, free: 1_500_000_000, room: 15_490_000_000 }] },
]
const opens: Opens[] = ([
  ['tr.org.pardus.eta-help-autostart', 'ETA Yardım', 'Etkileşimli tahta yardımı', true, false, false], ['tr.org.pardus.update-autostart', 'Pardus Güncelleyici', 'Güncellemeleri denetler', true, false, false],
  ['blueman', 'Blueman Uygulaması', 'Blueman Bluetooth Yöneticisi', true, true, false], ['print-applet', 'Baskı Sırası Uygulaması', 'Yazdırma işleri için sistem tepsisi simgesi', false, true, false],
  ['touchegg', 'Touchégg', 'Çok parmaklı dokunma hareketleri', true, true, true],
] as const).map(([id, name, about, on, system, part]) => ({ id: `${id}.desktop`, name, about, command: id, on, system, part }))

const say = (id: unknown, text: string) => receive({ tell: 'term', data: { id, text: btoa(String.fromCharCode(...new TextEncoder().encode(text))) } })
const PROMPT = '\u001b[1;32mroot@tahta\u001b[0m:\u001b[1;34m~\u001b[0m# '
function term(what: string, given: Record<string, unknown>): void {
  const text = given['text'] as string
  if (what === 'term.open') setTimeout(() => say(given['id'], PROMPT), 200)
  else if (what === 'term.write') say(given['id'], text === '\r' ? `\r\nDosyasistemi   Boy  Dolu   Boş Kull%\r\n/dev/nvme0n1p2 909G  103G  760G   12%\r\n${PROMPT}` : text.replace('\u0015', `\r\u001b[K${PROMPT}`))
}

/** By name, as the board does it: one it does not know is refused. */
export function answer(what: RequestName, given: Record<string, unknown>): unknown {
  const path = given['path'] as string
  switch (what) {
    case 'files.places': return {
      own: ['desktop:Masaüstü', 'downloads:İndirilenler', 'documents:Belgeler', 'pictures:Resimler', 'videos:Videolar', 'music:Müzik'].map((p) => ({ kind: p.split(':')[0], path: `${home}/${p.split(':')[1]}` })),
      homes: [{ path: home, name: 'Öğretmen', own: true }, { path: '/home/ogrenci', name: 'Öğrenci', own: false }],
      drives: [{ path: '/media/ogretmen/DERS', name: 'DERS' }],
    }
    case 'files.list': return { path, rows: tree[path] ?? [], more: false, system: !/^\/(home|media|tmp)/.test(path) }
    case 'files.read': return path.endsWith('.txt') ? { kind: 'text', text: 'Pazartesi\n- Kesirlerde toplama\n- Problem çözme', cut: false } : { kind: 'none' }
    case 'files.find': return { rows: (tree[`${home}/Masaüstü/Matematik`] ?? []).map((r) => ({ ...r, in: `${home}/Masaüstü/Matematik` })), more: false }
    case 'files.new': tree[path]?.push(row('Yeni klasör', null, 0)); return 'Yeni klasör'
    case 'files.size': return 18_400_000
    case 'files.text': return { path, text: 'Pazartesi\n- Kesirlerde toplama\n- Problem çözme', stamp: '1', system: !path.startsWith('/home') }
    case 'files.write': return { stamp: '2' }
    case 'files.new-file': tree[path]?.push(row('Yeni metin.txt', 0, 0)); return 'Yeni metin.txt'
    case 'files.rights': return { mode: 0o644, owner: 'ogretmen', group: 'ogretmen', folder: !path.includes('.'), people: [{ user: 'ogretmen', name: 'Öğretmen' }, { user: 'ogrenci', name: 'Öğrenci' }, { user: 'root', name: 'Sistem (root)' }] }
    case 'files.set-rights': return null
    case 'files.pack': case 'files.unpack': return 'Matematik.zip'
    case 'trash.list': return [{ bin: '/b', id: '1', name: 'Eski Sunu.pptx', from: `${home}/Masaüstü`, when: '2026-12-18T11:20:00', folder: false, size: 2_400_000 }, { bin: '/b', id: '2', name: 'Taslaklar', from: `${home}/Belgeler`, when: '2026-12-11T09:05:00', folder: true, size: null }]
    case 'programs.list': return programs.map((name) => ({ id: name === 'Xournal++' ? 'xournalpp.desktop' : name === 'Google Chrome' ? 'google-chrome.desktop' : `${name}.desktop`, name, file: `/usr/share/applications/${name}.desktop`, package: name }))
    case 'packages.store': return ['Audacity:Ses düzenleme', 'GeoGebra:Matematik', 'GIMP:Grafik', 'Inkscape:Grafik', 'Kdenlive:Video düzenleme', 'Scratch:Eğitim', 'Stellarium:Gökbilim', 'VLC:Oynatıcı'].map((o) => ({ package: (o.split(':')[0] ?? '').toLowerCase(), name: o.split(':')[0], kind: o.split(':')[1], installed: /GIMP|VLC/.test(o) }))
    case 'packages.plan': return { goes: [given['package'], 'ortak-dosyalar'], system: null }
    case 'packages.updates': return { version: '0.372', waiting: [{ name: 'firefox-esr', old: '140.5.0', new: '140.6.0' }, { name: 'libssl3', old: '3.5.4-1', new: '3.5.4-2' }], checked: day(0, 7), restart: false }
    case 'tasks.get': return { settings, running: [], clean: { result: 'done', when: '19 12 02.00', asked: false, logs: 210_000_000, caches: 480_000_000, packages: 90_000_000 }, prepare: { result: 'done', when: '18 12 08.10', asked: false, closed: 3, opened: 2, left: [], missing: [] } }
    case 'tasks.set': settings = given["settings"] as Settings; return null
    case 'settings.get': return board
    case 'proc.list': used += 4800; for (const [i, p] of running.entries()) p.used += Math.round((i * 37 + used / 100) % 190); return { total: used, rows: running }
    case 'proc.end': running.splice(running.findIndex((p) => p.pid === given['pid']), 1); return null
    case 'packages.file': return { package: 'ornek', version: '2.0', about: 'Örnek program', from: 'Biri', size: 84_000_000, old: null, older: false, brings: ['libornek1'], goes: [] }
    case 'packages.history': return [
      { when: '2026-12-19 20:39:25', by: null, failed: false, did: [{ what: 'upgrade', packages: [{ name: 'tahtapilot', version: '0.450 → 0.460' }] }] },
      { when: '2026-12-18 10:12:02', by: null, failed: false, did: [{ what: 'install', packages: ['gimp', 'gimp-data', 'libgimp2.0', 'libbabl', 'libgegl', 'libmypaint'].map((name) => ({ name, version: '2.10' })) }, { what: 'remove', packages: [{ name: 'eski-paket', version: '1.4' }] }] },
      { when: '2026-11-02 09:43:08', by: 'etapadmin', failed: true, did: [{ what: 'install', packages: [{ name: 'tahtapilot', version: '0.170' }] }] },
    ]
    case 'sources.list': return sources
    case 'sources.set': { const s = sources.find((one) => one.text === given['text']); if (s) s.on = given['on'] as boolean; return null }
    case 'timers.list': return timers
    case 'timers.run': return null
    case 'timers.set': { const t = timers.find((one) => one.name === given['name']); if (t) { t.on = given['on'] as boolean; t.start = t.on ? 'enabled' : 'disabled' } return null }
    case 'services.list': return services
    case 'services.show': return { text: `● ${given['name'] as string} - Örnek hizmet\n     Loaded: loaded (/lib/systemd/system/${given['name'] as string}; enabled; preset: enabled)\n     Active: active (running) since Sat 2026-12-19 08:56:12 +03; 8h ago\n   Main PID: 716` }
    case 'services.start': case 'services.stop': { const s = services.find((one) => one.name === given['name']); if (s) { s.active = what.endsWith('stop') ? 'inactive' : 'active'; s.sub = what.endsWith('stop') ? 'dead' : 'running' } return null }
    case 'logs.read': {
      const at = (n: number) => Date.now() - (lines - n) * 61_000
      if (given['after']) { lines += 1; return { rows: [line(lines, Date.now())], more: false } }
      const from = given['before'] ? Number((given['before'] as string).slice(1)) - 1 : lines
      return { rows: Array.from({ length: 60 }, (_, i) => line(from - i, at(from - i))), more: from > 200 }
    }
    case 'sound.set': return setSound(given)
    case 'panel.set': if (board.panel) Object.assign(board.panel, { [given['part'] as string]: given['level'] }); return given['level']
    case 'power.profile': if (board.profile) board.profile.now = given['name'] as string; return null
    case 'screen.text': case 'screen.night': case 'screen.try': case 'screen.keep': case 'screen.back': return setScreen(what.slice(7), given)
    case 'net.get': return network
    case 'net.check': return {
      gateway: { at: '192.168.1.1', ms: 1.2 }, names: { ok: true, ms: 4 }, page: { ok: true, code: 302, ms: 58 }, speed: 2_572_045,
      servers: [{ host: 'tahtapilot.example', ok: false, ms: null }, { host: 'edge.example', ok: true, ms: 367 }, { host: 'yedek.example', ok: true, ms: 330 }],
    } satisfies Checked
    case 'pc.boards.ask': return passed(String(given['id']), given['do'] as RequestName, given['with'] as Record<string, unknown>)
    case 'pc.boards.look': return lookAt(String(given['id']))
    case 'pc.boards.find': return [...pc.boards.slice(2).filter((b) => !/^[cdef]/.test(b.id)).map((b, i) => ({ id: b.id, online: i % 4 !== 3, version: '0.63.9', seen: Math.floor(Date.now() / 1000) - 3 * 86_400 })), { id: 'a'.repeat(64), online: true, version: '0.48.8', seen: null }, { id: 'b'.repeat(64), online: false, version: '0.48.8', seen: 1_797_700_000 }, { id: 'c1d2e3f4'.repeat(8), online: true, version: '0.48.8', seen: null }, { id: 'e6'.repeat(32), online: true, version: '0.48.8', seen: null }, { id: 'd5'.repeat(32), online: false, version: '0.48.7', seen: Math.floor(Date.now() / 1000) - 6 * 86_400 }, { id: 'f7'.repeat(32), online: false, version: '0.48.2', seen: 1_780_000_000 }]
    case 'pc.boards.who': return String(given['id']).startsWith('c')
      ? { model: 'ETAP 23', serial: 'ETAP-01', address: '192.0.2.11' }
      : { model: 'ETAP 24', serial: 'ETAP-02', address: '192.0.2.12' }
    case 'pc.boards.show': return null
    case 'pc.boards.add': case 'pc.boards.name': {
      const { id, name } = given as { id: string; name: string }
      pc.boards = pc.boards.some((b) => b.id === id) ? pc.boards.map((b) => (b.id === id ? { ...b, name } : b)) : [...pc.boards, { id, name }]
      if (pc.board.id === id) pc.board = { id, name }
      receive({ tell: 'pc', data: { ...pc } })
      return null
    }
    case 'pc.boards.remove': case 'pc.boards.order': {
      const { id, ids = [] } = given as { id?: string; ids?: string[] }
      const place = (b: { id: string }) => ids.includes(b.id) ? ids.indexOf(b.id) : ids.length
      pc.boards = pc.boards.filter((b) => b.id !== id).toSorted((a, b) => place(a) - place(b))
      receive({ tell: 'pc', data: { ...pc } })
      return null
    }
    case 'pc.shot': return 'Tahta görüntüsü 2026-12-20 00.38.12.jpg'
    case 'net.scan': return [{ name: 'Okul', signal: 82, security: 'WPA2', used: false }, { name: 'Öğretmenler Odası', signal: 61, security: 'WPA2 WPA3', used: false }, { name: 'Misafir', signal: 40, security: '', used: false }]
    case 'net.up': case 'net.down': case 'net.set': case 'net.join': network.trial = { left: 88, ready: true }; return { seconds: 88 }
    case 'net.keep': case 'net.back': network.trial = null; return null
    case 'net.wifi': network.wifi = given['on'] as boolean; return null
    case 'net.forget': network.saved = network.saved.filter((s) => s.uuid !== given['uuid']); return null
    case 'net.auto': for (const s of network.saved) if (s.uuid === given['uuid']) s.auto = given['on'] as boolean; return null
    case 'health.get': return health
    case 'health.clear': health.failed = health.failed.filter((f) => f.name !== given['name']); return null
    case 'look.get': return look
    case 'look.small': return small(path)
    case 'look.wallpaper': look.wallpaper = path; return null
    case 'look.style': look.style = given['style'] as string; return null
    case 'look.open': for (const o of look.opens ?? []) if (o.kind === given['kind']) o.now = given['id'] as string
      return null
    case 'look.font-add': return 'Andika'
    case 'look.font-remove': look.fonts = look.fonts.filter((f) => f.file !== given['file']); return null
    case 'scene.get': return scenes
    case 'scene.set': scenes = given['scenes'] as Scene[]; return null
    case 'scene.now': return [{ do: 'close' }, { do: 'volume', level: 40 }, { do: 'brightness', level: 97 }, { do: 'program', id: 'google-chrome.desktop' }]
    case 'scene.run': return { done: 2, failed: given['name'] === 'Sınav' ? [{ step: 0, error: 'acik-kaldi', detail: 'LibreOffice Writer' }] : [] }
    case 'events.get': return happened(given['from'] as number, given['to'] as number)
    case 'web.get': return structuredClone(web)
    case 'web.set':
      web.rules = given as Web['rules']
      return null
    case 'wall.get': return wall
    case 'wall.set':
      wall.on = given['on'] === true
      wall.dropped = wall.on ? 12 : null
      for (const g of wall.rows) g.open = wall.on && (given[g.kind] as number[]).includes(g.port)
      return null
    case 'wall.keep': return null
    case 'disks.get': return disks
    case 'disks.eject': disks.splice(1, 1); return null
    case 'disks.usage': return path === '/' ? { total: 61_700_000_000, rows: [['opt', 24.3], ['home', 14.8], ['usr', 8.2], ['var', 7.1], ['swapfile', 4]].map(([n, gb]) => ({ path: `/${n}`, size: Number(gb) * 1e9, folder: n !== 'swapfile' })) } : { total: 14_800_000_000, rows: ['ogretmen', 'etapadmin', 'ogrenci'].map((n, i) => ({ path: `${path}/${n}`, size: 9e9 / (i + 1), folder: true })) }
    case 'startup.get': return opens
    case 'startup.set': for (const o of opens) if (o.id === given['id']) o.on = given['on'] as boolean; return null
    case 'startup.remove': opens.splice(opens.findIndex((o) => o.id === given['id']), 1); return null
    case 'printers.get': return printing
    case 'printers.add': printing.printers.push({ id: String(given['name']), name: null, state: 'idle', why: null, main: false, auto: false, at: `ipp://${given['address'] as string}:631/ipp/print` }); return null
    case 'printers.main': for (const p of printing.printers) p.main = p.id === given['id']; return null
    case 'printers.pause': case 'printers.resume': for (const p of printing.printers) if (p.id === given['id']) p.state = what.endsWith('pause') ? 'paused' : 'idle'; return null
    case 'printers.cancel': printing.jobs = []; return null
    case 'printers.delete': printing.printers = printing.printers.filter((p) => p.id !== given['id']); return null
    case 'bluetooth.get': return radio
    case 'bluetooth.power': radio.on = given['on'] as boolean; return null
    case 'bluetooth.find': return [{ id: 'b', name: 'Logitech K380', kind: 'input-keyboard', paired: false, connected: false, battery: null }]
    case 'bluetooth.pair': radio.devices.push({ id: 'b', name: 'Logitech K380', kind: 'input-keyboard', paired: true, connected: true, battery: null }); return null
    case 'bluetooth.connect': case 'bluetooth.disconnect': for (const d of radio.devices) if (d.id === given['id']) d.connected = what.endsWith('.connect'); return null
    case 'bluetooth.forget': radio.devices = radio.devices.filter((d) => d.id !== given['id']); return null
    case 'system.get': system.clock.now = Math.floor(Date.now() / 1000); return system
    case 'system.auto': system.clock.auto = given['on'] as boolean; system.clock.synced = system.clock.auto; return null
    case 'advanced.get': return new URLSearchParams(globalThis.location.search).has('windows') ? { ...advanced, stick: null, usb: null, hours: { from: 8, to: 17, auto: false }, pause: 0 } : advanced
    case 'tweaks.get': return { user: 'ogretmen', all: Object.entries(tweaks).map(([id, on]) => ({ id, on })) }
    case 'tweaks.set': tweaks[String(given['id'])] = given['on'] === true; return null
    case 'advanced.screen': case 'advanced.sleep': Object.assign(advanced, { [what.slice(9)]: given['seconds'] }); return null
    case 'advanced.button': advanced.button = String(given['does']); return null
    case 'advanced.notices': case 'advanced.stick': case 'advanced.usb': Object.assign(advanced, { [what.slice(9)]: given['on'] }); return null
    case 'system.clock': case 'system.sync': case 'advanced.hours': case 'advanced.pause': return null
    case 'system.zone': system.clock.zone = String(given['zone']); return null
    case 'system.name': case 'system.language': case 'system.keyboard': Object.assign(system, given); return what === 'system.keyboard' ? true : null
    case 'users.get': return people
    case 'users.new': people.push({ user: String(given['user']), name: String(given['name']), admin: given['admin'] === true, locked: false, bare: false, since: 20233, here: false }); return null
    case 'users.delete': people.splice(people.findIndex((p) => p.user === given['user']), 1); return null
    case 'users.password': return null
    case 'users.name': case 'users.admin': case 'users.lock': {
      const one = people.find((p) => p.user === given['user'])
      if (one) Object.assign(one, what === 'users.name' ? { name: given['name'] } : what === 'users.admin' ? { admin: given['on'] } : { locked: given['on'] })
      return null
    }
    case 'login.get': return { auto, users: people.map(({ here: _, ...one }) => one) }
    case 'login.set': auto = given['user'] as string | null; return null
    case 'power.lock': locked = true; return true
    case 'power.unlock': locked = false; return null
    case 'window.close': case 'window.kill': windows = windows.filter((w) => w.id !== given['id']); return 1
    case 'files.move': case 'files.copy': case 'files.trash': case 'trash.restore': case 'trash.delete': return { done: 1, failed: [] }
    case 'files.rename': case 'files.open': case 'programs.open': case 'show.message': case 'show.page': case 'sound.test': return null
    case 'packages.install': case 'packages.remove': case 'packages.upgrade': case 'packages.refresh': case 'packages.install-file': {
      const work = what === 'packages.install-file' ? 'install' : what.slice(9) as Job['work']
      job = { work, package: String(given['package'] ?? ''), state: 'installing', part: 0.4 }
      return null
    }
    case 'packages.seen': job = null; return null
    case 'tasks.run': return null
    case 'power.restart': case 'power.off': case 'power.sleep': case 'login.now': case 'login.out': case 'proc.nice': case 'printers.test': return null
    case 'services.enable': case 'services.disable': { const s = services.find((one) => one.name === given['name']); if (s) s.start = `${what.slice(9)}d`; return null }
    case 'startup.add': opens.push({ id: String(given['id']), name: String(given['id']).replace('.desktop', ''), about: null, command: null, on: true, system: false, part: false }); return null
    case 'services.begin': case 'services.restart': return null
    case 'disks.mount': case 'disks.format': case 'pc.boards.wake': case 'term.open': return null
    case 'wake.ready': return [{ mac: '00:00:5E:00:53:01', cable: true, usb: false }]
    case 'wake.send': return 1
    default: throw new Refused('bilinmiyor', what)
  }
}

/** How the board answers, and what it was asked; `panel/bas.mjs` reads and changes it.
    `?gec` in the address: every answer three seconds late. `?cok`: 500 files in each folder and 500 processes. `?red`: every answer a refusal.
    `refuse: 'press'` refuses until a change was refused, but not what the page had asked for by itself (`spare`). */
const query = new URLSearchParams(globalThis.location.search)
const example = { late: query.has('gec') ? 3000 : 120, refuse: query.has('red') as boolean | 'press', spare: [] as string[], open: 0, asked: [] as { do: RequestName; with: object; answered: boolean }[] }

export function install(): void {
  if (query.has('cok')) {
    for (const rows of Object.values(tree)) for (let i = rows.length; i < 510; i++) rows.push(row(`Çalışma kâğıdı ${i}.pdf`, 1000 * i, i))
    const [first] = running
    if (first) for (let i = running.length; i < 510; i++) running.push({ ...first, pid: 20_000 + i, name: `calisan-${i}`, system: false })
  }
  const host = globalThis as unknown as { ipc: { postMessage: (text: string) => void }; mock: (part: Partial<Pc>) => void; example: typeof example }
  host.example = example
  // For trying states by hand: mock({ down: 'Tahta yanıt vermiyor.' })
  host.mock = (part) => receive({ tell: 'pc', data: { ...Object.assign(pc, part) } })
  host.ipc = {
    postMessage: (text) => {
      const asked = JSON.parse(text) as { id?: number; do: RequestName; with: Record<string, unknown> }
      const seen = { do: asked.do, with: asked.with, answered: asked.id === undefined }
      example.asked.push(seen)
      if (asked.do === 'pc.ready') {
        receive({ tell: 'pc', data: { ...pc } })
        for (let i = 0; i < 40; i++) receive({ tell: 'status', data: status() })
        setInterval(() => { if (pc.down === null) receive({ tell: 'status', data: status() }) }, 3000)
      }
      if (asked.do.startsWith('term.')) term(asked.do, asked.with)
      const wakes = asked.do === 'pc.boards.wake'
      // The window answers these itself, at once.
      const local = ['pc.boards.name', 'pc.boards.order', 'pc.boards.remove'].includes(asked.do)
      const wait = wakes && !example.refuse ? 20_000 : local ? 120 : example.late
      if (asked.do === 'pc.boards.add') {
        host.mock({ adding: String(asked.with['id']) })
        setTimeout(() => host.mock({ adding: '' }), wait)
      }
      if (wakes) {
        host.mock({ waking: [asked.with['id'] as string] })
        setTimeout(() => host.mock({ waking: [] }), wait)
      }
      if (asked.id !== undefined) example.open += 1
      if (asked.id !== undefined) setTimeout(() => {
        example.open -= 1
        seen.answered = true
        const own = asked.do.startsWith('pc.')
        const refuse = example.refuse === 'press' ? !example.spare.includes(asked.do) : example.refuse
        if (refuse || (pc.down !== null && !own)) {
          if (example.refuse === 'press' && (requests as Record<string, { changes: boolean }>)[asked.do]?.changes) example.refuse = false
          receive({ id: asked.id ?? 0, error: refuse ? 'olmadi' : 'baglanti' })
          return
        }
        if (asked.do === 'pc.boards.who' && String(asked.with['id']).startsWith('e6') && !silentBoardAsked) {
          silentBoardAsked = true
          receive({ id: asked.id, error: 'tahta-sorulamadi' })
          return
        }
        const id = asked.id ?? 0
        try {
          receive({ id, ok: structuredClone(answer(asked.do, asked.with)) })
          // As the board does: what a click changed is told a moment later.
          if ((requests as Record<string, { changes: boolean }>)[asked.do]?.changes && !own) {
            example.open += 1
            setTimeout(() => {
              example.open -= 1
              if (pc.down === null) receive({ tell: 'status', data: status() })
            }, 300)
          }
        } catch (error) {
          if (!(error instanceof Refused)) throw error
          receive({ id, error: error.code, detail: error.detail })
        }
      }, wait)
    },
  }
}
