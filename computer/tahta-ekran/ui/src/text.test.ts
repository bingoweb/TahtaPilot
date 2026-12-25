import { afterEach, expect, it, vi } from 'vitest'
import { cleaned, prepared } from './tasks.ts'
import { date, duration, refusal, since, size, there, waits } from './text.ts'

it('tells the time of a board whose zone no browser knows', () => {
  const noon = Date.UTC(2026, 11, 23, 9, 0)
  for (const [zone, offset] of [['Europe/Istanbul', undefined], ['Turkey Standard Time', 180], ['Turkey Standard Time', undefined], [null, undefined]] as const) {
    expect(there(noon, zone, offset), `${zone}`).toContain('12:00:00')
  }
  expect(there(noon, 'GMT Standard Time', 0)).toContain('09:00:00')
})

it('says how long something waits', () => {
  expect([600, 2700, 3600, 5400, 14_400].map(waits)).toEqual(['10 dakika', '45 dakika', '1 saat', '1,5 saat', '4 saat'])
})

it('writes sizes, times and dates in Turkish', () => {
  expect([0, 900, 1536, 5_000_000, 3 * 2 ** 30].map(size)).toEqual(['0 bayt', '900 bayt', '1,5 KB', '4,8 MB', '3 GB'])
  expect([30, 3600, 15_300, 180_000].map(since)).toEqual(['0 dakikadır', '1 saattir', '4 saat 15 dakikadır', '2 gün 2 saattir'])
  expect([0, 888, 9556, 59_960, 66_286, 120_000].map(duration)).toEqual(['0 sn', '0,9 sn', '9,6 sn', '1 dk', '1 dk 6 sn', '2 dk'])
  const now = new Date(2026, 11, 19, 9, 0)
  expect(date(new Date(2026, 11, 19, 8, 5), now)).toBe('Bugün 08.05')
  expect(date(new Date(2026, 11, 18, 23, 59), now)).toBe('Dün 23.59')
  expect(date(new Date(2026, 10, 3, 7, 0), now)).toBe('3 Kasım 2026 07.00')
  expect(date(new Date('abc'), now)).toBe('')
})

it('shows the board’s own words only where they help', () => {
  expect(refusal('olmadi', 'ilk\nNo such device')).toBe('İşlem tamamlanamadı. (No such device)')
  expect(refusal('izin', 'Permission denied')).toBe('Tahta buna izin vermedi.')
})

it('tells what came of the tasks', () => {
  expect(cleaned(null)).toBe('Henüz çalışmadı.')
  expect(cleaned({ result: 'done', when: '18 12 02.00', asked: false, logs: 5 * 2 ** 20 })).toBe('Son çalışma: 18 Aralık 02.00. 5 MB yer açıldı.')
  expect(prepared({ result: 'done', when: '18 12 08.10', asked: true, closed: 2, opened: 1, missing: ['a.desktop'] }, { 'a.desktop': 'Çizim' }))
    .toBe('Son çalışma: 18 Aralık 08.10, elle. 2 pencere kapatıldı, 1 program hazır. Tahtada bulunamayan: Çizim.')
})

afterEach(() => vi.unstubAllGlobals())
it('answers come to who asked, and a lost connection ends the waiting', async () => {
  const sent: { id: number }[] = []
  vi.stubGlobal('ipc', { postMessage: (text: string) => sent.push(JSON.parse(text) as { id: number }) })
  vi.resetModules()
  const { ask, forget, receive } = await import('./bridge.ts')
  const [first, second, third, own] = [ask('net.get'), ask('proc.list'), ask('disks.get'), ask('pc.boards.add')]
  receive({ id: sent[1]?.id ?? 0, ok: 'iki' })
  receive({ id: sent[0]?.id ?? 0, error: 'yok', detail: 'x' })
  forget()
  expect(await second).toBe('iki')
  await expect(first).rejects.toMatchObject({ code: 'yok', detail: 'x' })
  await expect(third).rejects.toMatchObject({ code: 'kesildi' })
  // The window itself still answers.
  receive({ id: sent[3]?.id ?? 0, ok: 'hazır' })
  expect(await own).toBe('hazır')
})
