import { expect, it } from 'vitest'
import { filled, problems } from './health.ts'
import type { Disk, Health, Status } from './types.ts'

const now = 1_000_000_000_000
const well: Health = {
  failed: [], killed: [], memory: [], usb: [],
  heat: [{ chip: 'coretemp', now: 89, most: 100 }, { chip: 'acpitz', now: 84, most: null }],
  start: { firmware: 30_000, loader: 20_000, kernel: 20_000, system: 20_000, slow: [] },
  boots: [{ from: 1, to: now / 1000, now: true, end: null }, { from: 1, to: now / 1000 - 8 * 86_400, now: false, end: null }, { from: 1, to: now / 1000, now: false, end: 'again' }],
}
const status = { memory: [100, 10], disk: [100, 10] } as unknown as Status
const disk = (ok: boolean) => ({ name: 'KT1', path: '/dev/a', health: { well: ok } }) as unknown as Disk
const titles = (health: Partial<Health>, s: Status | null = status, disks: Disk[] = [disk(true)]) => problems({ ...well, ...health }, s, disks, now).map((p) => p.title)

it('says nothing of a board that is well', () => {
  expect(titles({})).toEqual([])
  expect(titles({ heat: [], start: null, boots: [] }, null, [])).toEqual([])
})

it('names each trouble, the worst first', () => {
  const full = { memory: [100, 9], disk: [100, 9] } as unknown as Status
  const last = { from: 1, to: now / 1000 - 86_400, now: false, end: null }
  expect(titles({ failed: [{ name: 'ahenk.service', about: null }], killed: [{ name: 'chrome', when: 1 }, { name: 'chrome', when: 2 }], boots: [last] }, full, [disk(false)])).toEqual([
    'Disk arıza bildiriyor', '“ahenk” hata verdi', 'Diskte az yer kaldı', 'Bellek dolmak üzere',
    'Bellek dolduğu için program kapatıldı', 'Tahta düzgün kapatılmadan durdu',
  ])
  expect(problems({ ...well, killed: [{ name: 'chrome', when: 1 }, { name: 'chrome', when: 2 }] }, null, [], now)[0]?.text).toBe('Son yedi günde 2 kez: “chrome”.')
  expect(titles({ heat: [{ chip: 'x', now: 90, most: 100 }] })).toEqual(['Tahta çok ısınmış'])
  expect(titles({ heat: [{ chip: 'x', now: 85, most: null }] })).toEqual(['Tahta çok ısınmış'])
  expect(titles({ start: { firmware: 90_001, loader: 0, kernel: 0, system: 0, slow: [] } })).toEqual(['Tahta yavaş açılıyor'])
  const warm = { name: null, path: '/dev/a', health: { well: true, heat: 70 } } as unknown as Disk
  expect(problems(well, status, [warm], now)[0]).toMatchObject({ title: 'Disk çok ısınmış', text: '/dev/a: 70 °C. Tahtanın havalandırma deliklerine bakın.' })
  expect(problems(well, status, [{ ...warm, health: null }], now)).toEqual([])
  // Over already: the overview does not count these.
  expect(problems({ ...well, boots: [last], killed: [{ name: 'a', when: 1 }] }, status, [], now).map((p) => p.past)).toEqual([true, true])
  // Nearly full is red, not only amber.
  expect(problems(well, { memory: [0, 0], disk: [100, 4] } as unknown as Status, [], now)[0]?.bad).toBe(true)
})

it('says how full a disk is as the board itself does', () => {
  // The board's own: df says 7 %, and a twentieth is kept for the system.
  expect(Math.round(100 * filled(61_664_411_648, 865_298_034_688, 975_173_664_768))).toBe(7)
  // An older board does not say what is used; a disk that says nothing is not full.
  expect(filled(undefined, 25, 100)).toBe(0.75)
  expect(filled(0, 0, 0)).toBe(0)
  expect(titles({}, { memory: [100, 50], disk: [100, 4, 40] } as unknown as Status)).toContain('Diskte az yer kaldı')
})
