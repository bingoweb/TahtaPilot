import { describe, expect, it } from 'vitest'
import { cleaned, coming, prepared } from './tasks.ts'
import type { Settings } from './types.ts'

const settings = (off: boolean): Settings => ({
  clean: { on: true, at: '03:30', days: 'all' },
  prepare: { on: true, at: '07:45', days: 'weekdays', volume: null, programs: [] },
  off: { on: off, at: '18:00', days: 'weekdays' },
})

it('tells what came of the tasks', () => {
  expect(cleaned(null)).toBe('Henüz çalışmadı.')
  expect(cleaned({ result: 'done', when: '18 12 02.00', asked: false, logs: 5 * 2 ** 20 })).toBe('Son çalışma: 18 Aralık 02.00. 5 MB yer açıldı.')
  expect(prepared({ result: 'done', when: '18 12 08.10', asked: true, closed: 2, opened: 1, missing: ['a.desktop'] }, { 'a.desktop': 'Çizim' }))
    .toBe('Son çalışma: 18 Aralık 08.10, elle. 2 pencere kapatıldı, 1 program hazır. Tahtada bulunamayan: Çizim.')
})

describe('what the board does next', () => {
  it('passes over the weekend where it is asked to', () => {
    // A Friday.
    const now = new Date(2026, 11, 18, 12)
    expect(coming(settings(true), now)).toEqual([
      { name: 'Akşam kapanması', at: '18:00', day: 'Bugün' },
      { name: 'Gece temizliği', at: '03:30', day: 'Yarın' },
      { name: 'Sabah hazırlığı', at: '07:45', day: 'Pazartesi' },
    ])
  })

  it('names only what is switched on', () => {
    const now = new Date(2026, 11, 21, 3, 30)
    expect(coming(settings(false), now)).toEqual([
      { name: 'Sabah hazırlığı', at: '07:45', day: 'Bugün' },
      { name: 'Gece temizliği', at: '03:30', day: 'Yarın' },
    ])
  })
})
