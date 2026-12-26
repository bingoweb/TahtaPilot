// What is wrong with the board, in words, the worst first.
import { percent } from './text.ts'
import type { Disk, Health, Status } from './types.ts'

export type Problem = {
  bad: boolean
  /** It happened, and is over: no reason to look at the board now. */
  past?: boolean
  title: string
  text: string
  /** Where something can be done about it. */
  go?: 'disks' | 'processes'
  /** The unit that failed. */
  unit?: string
}

/** How full a disk is. What is kept for the system is neither used nor free, so it does not count. */
export function filled(used: number | null | undefined, free: number | null, whole: number): number {
  if (used == null || free === null) return whole ? ((used ?? whole - (free ?? whole)) / whole) : 0
  return used + free > 0 ? used / (used + free) : 0
}

const WEEK = 7 * 86_400
export const total = (start: NonNullable<Health['start']>) => start.firmware + start.loader + start.kernel + start.system
/** Near enough to the end of what the chip takes; a chip that names none is hot at 85. */
export const hot = (h: { now: number; most: number | null }) => h.now >= (h.most === null ? 85 : h.most - 10)

/** A disk's own heat, in °C. */
export const tooHot = (heat: number) => heat >= 70

export function problems(health: Health, status: Status | null, disks: Disk[] = [], now = Date.now()): Problem[] {
  const all: Problem[] = []
  for (const d of disks) {
    if (d.health && !d.health.well) all.push({ bad: true, go: 'disks', title: 'Disk arıza bildiriyor', text: `${d.name ?? d.path}: önemli dosyaları yedekleyin, diski değiştirtin.` })
    if (d.health?.heat != null && tooHot(d.health.heat)) all.push({ bad: true, go: 'disks', title: 'Disk çok ısınmış', text: `${d.name ?? d.path}: ${d.health.heat} °C. Tahtanın havalandırma deliklerine bakın.` })
  }
  for (const u of health.failed) all.push({ bad: true, unit: u.name, title: `“${u.name.replace(/\.service$/, '')}” hata verdi`, text: u.about ?? 'Tahtanın arka planda çalışan bir parçası.' })
  if (health.heat.some(hot)) all.push({ bad: true, go: 'processes', title: 'Tahta çok ısınmış', text: 'Havalandırma deliklerinin kapalı olmadığına bakın; çok çalışan programı kapatın.' })
  if (status?.disk) {
    const full = filled(status.disk[2], status.disk[1], status.disk[0])
    if (full > 0.9) all.push({ bad: full > 0.95, go: 'disks', title: 'Diskte az yer kaldı', text: `Diskin ${percent(1 - full)} kadarı boş. Yer kaplayanlara bakın.` })
  }
  if (status && status.memory[0] > 0 && status.memory[1] / status.memory[0] < 0.1) {
    all.push({ bad: false, go: 'processes', title: 'Bellek dolmak üzere', text: 'En çok bellek kullanan programı kapatın.' })
  }
  if (health.killed.length) {
    const names = [...new Set(health.killed.map((k) => k.name))]
    all.push({ bad: false, past: true, go: 'processes', title: 'Bellek dolduğu için program kapatıldı', text: `Son yedi günde ${health.killed.length} kez: ${names.map((n) => `“${n}”`).join(', ')}.` })
  }
  const cut = health.boots.filter((b) => !b.now && !b.end && b.to !== null && now / 1000 - b.to < WEEK).length
  if (cut) all.push({ bad: false, past: true, title: 'Tahta düzgün kapatılmadan durdu', text: `Son yedi günde ${cut} kez. Elektrik kesilmiş, fişi çekilmiş ya da tahta donmuş olabilir.` })
  if (health.start && total(health.start) > 90_000) all.push({ bad: false, title: 'Tahta yavaş açılıyor', text: 'Açılışı uzatanlar “Sağlık ve donanım” sayfasında yazar.' })
  return all.toSorted((a, b) => Number(b.bad) - Number(a.bad))
}
