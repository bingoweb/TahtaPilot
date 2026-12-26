import { describe, expect, it } from 'vitest'
import { Refused } from './bridge.ts'
import { copyRules, copyScenes, copyTasks, joined, same } from './copy.ts'
import type { Steps } from './others.ts'
import type { Scene, Settings, WebRules } from './types.ts'

const scene = (name: string, level = 40): Scene => ({ name, steps: [{ do: 'volume', level }] })

/** Answers in turn, and keeps what was asked. */
async function told(steps: Steps, ...answers: unknown[]) {
  const asked: [string, unknown][] = []
  const ask = <T,>(what: string, given: object): Promise<T> => {
    asked.push([what, given])
    const answer = answers.shift()
    return answer instanceof Refused ? Promise.reject(answer) : Promise.resolve(answer as T)
  }
  const { done, text } = await steps(ask, 'b')
  return { said: done ? null : text, text, asked }
}

describe('scenes for another board', () => {
  const [a, b, c, newer] = [scene('A'), scene('B'), scene('C'), scene('A', 70)]

  it('replaces one of the same name where it stands, and leaves the rest', () => {
    expect(joined([a, b], [c, newer])).toEqual([newer, b, c])
    expect(joined([], [a])).toEqual([a])
  })

  it('gives the list that was read, and reads it again afterwards', async () => {
    const { said, asked } = await told(copyScenes([newer]), [a, b], null, [newer, b])
    expect(said).toBeNull()
    expect(asked).toEqual([['scene.get', {}], ['scene.set', { was: [a, b], scenes: [newer, b] }], ['scene.get', {}]])
  })

  it('sends nothing to a board without room, but replaces on a full one', async () => {
    const full = Array.from({ length: 24 }, (_, i) => scene(`${i}`))
    const { said, asked } = await told(copyScenes([a]), full)
    expect(said).toBe('Tahtada en çok 24 senaryo olabilir.')
    expect(asked.length).toBe(1)
    const over = scene('3', 90)
    expect((await told(copyScenes([over]), full, null, full.with(3, over))).said).toBeNull()
  })

  it('tries once more when the list was changed meanwhile, not for ever', async () => {
    const late = new Refused('senaryo-degisti')
    const { said, asked } = await told(copyScenes([a]), [], late, [b], null, [b, a])
    expect(said).toBeNull()
    expect(asked[3]).toEqual(['scene.set', { was: [b], scenes: [b, a] }])
    await expect(told(copyScenes([a]), [], late, [b], late)).rejects.toBe(late)
  })

  it('says it when the board has something else afterwards, or cannot do a step', async () => {
    expect((await told(copyScenes([a]), [], null, [newer])).said).toMatch(/başka çıktı/)
    expect((await told(copyScenes([a]), [], new Refused('istek', 'steps'))).said).toMatch(/bir adımı bu tahta yapamıyor/)
  })
})

describe('the tasks for another board', () => {
  const plan = { on: true, at: '02:00', days: 'all' } as const
  const older: Settings = { clean: plan, prepare: { ...plan, volume: null, programs: [] } }
  const now: Settings = { ...older, off: plan, changed: 5 }

  it('sends all three plans without the time they were changed', async () => {
    const there = { settings: { ...older, off: { ...plan, on: false }, changed: 1 } }
    const { said, asked } = await told(copyTasks(now), there, null, { settings: { ...now, changed: 9 } })
    expect(said).toBeNull()
    expect(asked[1]).toEqual(['tasks.set', { settings: { ...older, off: plan } }])
    expect((await told(copyTasks(now), there, null, there)).said).toMatch(/başka çıktı/)
  })

  it('leaves the switching off out when one of the two does not know it', async () => {
    const to = await told(copyTasks(now), { settings: older }, null, { settings: older })
    expect(to).toEqual({ said: null, text: 'Otomatik görevler kopyalandı; akşam kapanması bu tahtanın sürümünde yok.', asked: [['tasks.get', {}], ['tasks.set', { settings: older }], ['tasks.get', {}]] })
    const from = await told(copyTasks({ ...older, changed: 5 }), null, { settings: now })
    expect(from).toEqual({ said: null, text: 'Otomatik görevler kopyalandı.', asked: [['tasks.set', { settings: older }], ['tasks.get', {}]] })
  })

  it('blames the programs only when the board did', async () => {
    const there = { settings: { ...older, off: plan } }
    for (const no of [new Refused('istek', 'settings'), new Refused('program', 'tahtapilot-gorev: wrong programs')]) {
      expect((await told(copyTasks(now), there, no)).said).toMatch(/hiçbiri değişmedi/)
    }
    const other = new Refused('program', 'systemctl: Failed to restart')
    await expect(told(copyTasks(now), there, other)).rejects.toBe(other)
  })
})

describe('the rules of the browsers for another board', () => {
  const rules: WebRules = { blocked: ['oyun.com'], home: 'https://www.eba.gov.tr', marks: [{ name: 'EBA', address: 'https://www.eba.gov.tr' }], open: false, forget: false, safe: true }

  it('gives the whole of them, and compares them whatever their order', async () => {
    const back = { safe: true, forget: false, open: false, marks: [{ address: 'https://www.eba.gov.tr', name: 'EBA' }], home: 'https://www.eba.gov.tr', blocked: ['oyun.com'] }
    expect(await told(copyRules(rules, true), null, { rules: back })).toEqual({ said: null, text: 'Tarayıcı kuralları kopyalandı.', asked: [['web.set', rules], ['web.get', {}]] })
    expect((await told(copyRules(rules, true), null, { rules: { ...back, safe: false } })).said).toMatch(/başka çıktı/)
    expect((await told(copyRules(rules, true), new Refused('istek', 'home'))).said).toMatch(/açılış sayfası ayarlanamıyor/)
    const other = new Refused('istek', 'marks')
    await expect(told(copyRules(rules, true), other)).rejects.toBe(other)
    expect([same([1], [1, 2]), same([], {}), same({ a: null }, { b: null }), same(null, {})]).toEqual([false, false, false, false])
  })

  it('leaves the first page of the other alone when this board has none to give', async () => {
    const given = { ...rules, home: 'https://okul.example' }
    const { said, asked } = await told(copyRules({ ...rules, home: null }, false), { rules: given }, null, { rules: given })
    expect(said).toBeNull()
    expect(asked[1]).toEqual(['web.set', given])
  })
})
