import { afterEach, describe, expect, it, vi } from 'vitest'
import { Refused, type ask } from './bridge.ts'
import { atMost, due, EVERY, keptNow, lookAtAll, sentence, whole, wrongNow, type Counted, type Look } from './others.ts'
import type { Status } from './types.ts'

const status: Status = { cpu: [0, 0], heat: 50, memory: [8, 4], disk: [100, 60, 40], up: 1, net: [0, 0], desktop: { state: 'out' }, job: null }
const well: Look = { status, health: { failed: [], heat: [], start: null, boots: [], killed: [], memory: [], usb: [] }, updates: null, disks: [] }
const settle = () => new Promise((done) => setTimeout(done))

/** Boards that answer when they are told to. */
function boards(online: string[], offline: string[] = []) {
  const open = new Map<string, PromiseWithResolvers<unknown>>()
  const asked: string[] = []
  const ask_ = ((what: string, { id = '' }: { id?: string }) => {
    asked.push(id || what)
    if (what === 'pc.boards.find') return Promise.resolve([...online.map((one) => ({ id: one, online: true })), ...offline.map((one) => ({ id: one, online: false }))])
    const answer = Promise.withResolvers<unknown>()
    open.set(id, answer)
    return answer.promise
  }) as unknown as typeof ask
  return { ask: ask_, asked, open }
}

afterEach(() => vi.useRealTimers())

describe('looking at the boards', () => {
  it('asks four at a time, and one that is slow or fails holds no other back', async () => {
    const ids = ['a1', 'a2', 'a3', 'a4', 'a5', 'a6']
    const { ask, asked, open } = boards(ids, ['a7'])
    const all = lookAtAll([...ids, 'a7'], new AbortController().signal, ask)
    await settle()
    expect(asked).toEqual(['pc.boards.find', 'a1', 'a2', 'a3', 'a4'])
    open.get('a2')?.reject(new Refused('tahta-ulasilmadi'))
    await settle()
    expect(asked.slice(5)).toEqual(['a5'])
    expect(keptNow().pictures['a2']?.wrong).toBe('Tahtaya ulaşılamadı.')
    open.get('a5')?.resolve(well)
    await settle()
    expect(asked.slice(6)).toEqual(['a6'])
    expect(keptNow().pictures['a5']?.look).toBe(well)
    // The first one still thinks.
    expect(keptNow().busy).toBe(true)
    for (const id of ['a1', 'a3', 'a4', 'a6']) open.get(id)?.resolve(well)
    await all
    expect(keptNow().busy).toBe(false)
    expect(asked).not.toContain('a7')
  })

  it('keeps the last picture of a board that fails, with its time', async () => {
    const first = boards(['b1'])
    const one = lookAtAll(['b1'], new AbortController().signal, first.ask)
    await settle()
    first.open.get('b1')?.resolve(well)
    await one
    const before = keptNow().pictures['b1']
    const second = boards(['b1'])
    const two = lookAtAll(['b1'], new AbortController().signal, second.ask)
    await settle()
    second.open.get('b1')?.reject(new Refused('tahta-ulasilmadi'))
    await two
    expect(keptNow().pictures['b1']).toEqual({ ...before, wrong: 'Tahtaya ulaşılamadı.' })
  })

  it('looks at none when the list cannot be had, and keeps what is known', async () => {
    const found = keptNow().found
    const ask_ = (() => Promise.reject(new Refused('gecikti'))) as unknown as typeof ask
    await lookAtAll(['b1'], new AbortController().signal, ask_)
    expect(keptNow()).toMatchObject({ busy: false, found })
    expect(keptNow().wrong).not.toBe('')
    expect(keptNow().pictures['b1']?.look).toBe(well)
  })

  it('asks nothing more once the page is closed, and nothing twice when it is opened again', async () => {
    const ids = ['c1', 'c2', 'c3', 'c4', 'c5']
    const { ask, asked, open } = boards(ids)
    const closed = new AbortController()
    const one = lookAtAll(ids, closed.signal, ask)
    await settle()
    closed.abort()
    const two = lookAtAll(['c1', 'c2'], new AbortController().signal, ask)
    await settle()
    for (const id of ['c1', 'c2', 'c3', 'c4']) open.get(id)?.resolve(well)
    await Promise.all([one, two])
    expect(asked.toSorted()).toEqual(['c1', 'c2', 'c3', 'c4', 'pc.boards.find', 'pc.boards.find'])
    expect(keptNow().busy).toBe(false)
  })

  it('takes the newer list when two were on their way', async () => {
    const lists = [Promise.withResolvers<unknown>(), Promise.withResolvers<unknown>()]
    let n = 0
    const ask_ = (() => lists[n++]?.promise) as unknown as typeof ask
    const one = lookAtAll([], new AbortController().signal, ask_)
    const two = lookAtAll([], new AbortController().signal, ask_)
    lists[1]?.resolve([{ id: 'd1', online: true }])
    await two
    lists[0]?.resolve([{ id: 'd1', online: false }])
    await one
    expect(keptNow()).toMatchObject({ busy: false, found: [{ id: 'd1', online: true }] })
  })

  it('is due again five minutes after it was begun', async () => {
    const { ask } = boards([])
    await lookAtAll([], new AbortController().signal, ask)
    const { at } = keptNow()
    expect([due(at + EVERY - 1), due(at + EVERY)]).toEqual([false, true])
  })

  it('gives a place free after a failure too', async () => {
    const one = atMost(1)
    await expect(one(() => Promise.reject(new Error('x')))).rejects.toThrow('x')
    expect(await one(() => Promise.resolve(2))).toBe(2)
  })
})

describe('what is said of all boards', () => {
  const board = (part: Partial<Counted> = {}): Counted => ({ online: true, reached: true, whole: true, warnings: 0, ...part })
  const [good, off, bad, away] = [board(), board({ online: false }), board({ warnings: 2 }), board({ reached: false })]
  it.each<[Counted[], string]>([
    [[good, good, good], '3 tahtanın tümü açık, sorun yok.'],
    [[good, off, bad], '3 tahtadan 2 tanesi açık; 1 tanesinde uyarı var.'],
    [[good, off], '2 tahtadan 1 tanesi açık; uyarı yok.'],
    [[good, away], '2 tahtadan 2 tanesi açık; uyarı yok. 1 tanesine ulaşılamadı.'],
    [[bad, away, away, off], '4 tahtadan 3 tanesi açık; 1 tanesinde uyarı var. 2 tanesine ulaşılamadı.'],
    // Not all of it is known, so it is not said that nothing is wrong.
    [[good, board({ whole: false })], '2 tahtadan 2 tanesi açık; uyarı yok.'],
    [[good], 'Tahta açık, sorun yok.'],
    [[bad], 'Tahta açık; uyarı var.'],
    [[board({ whole: false })], 'Tahta açık; uyarı yok.'],
    [[off], 'Tahta kapalı ya da internete bağlı değil.'],
    [[away], 'Tahtaya ulaşılamadı.'],
    [[good, board({ online: undefined, reached: false })], '2 tahtadan 1 tanesi açık; uyarı yok. 1 tanesine ulaşılamadı.'],
    // Its warnings are old.
    [[good, board({ reached: false, warnings: 2 })], '2 tahtadan 2 tanesi açık; uyarı yok. 1 tanesine ulaşılamadı.'],
  ])('%#: %s', (all, said) => expect(sentence(all)).toBe(said))

  it('warns of what is known, also when the board did not say everything', () => {
    const full: Look = { ...well, health: null, status: { ...status, disk: [100, 2, 98] } }
    expect(wrongNow(full).map((p) => p.title)).toEqual(['Diskte az yer kaldı'])
    expect([whole(full), whole(well)]).toEqual([false, true])
  })

  it('leaves out what has passed', () => {
    const killed = { ...well, health: { ...well.health!, killed: [{ name: 'chrome', when: 1 }], failed: [{ name: 'cups.service', about: null }] } }
    expect(wrongNow(killed)).toHaveLength(1)
  })
})
