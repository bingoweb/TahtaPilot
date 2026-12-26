import { afterEach, describe, expect, it, vi } from 'vitest'
import { Refused, type ask } from './bridge.ts'
import { atMost, doOn, due, EVERY, forgetResults, keptNow, lookAtAll, offQuestion, outcome, patience, scenesOf, sentence, switchOff, whole, wrongNow, type Counted, type Look } from './others.ts'
import type { BoardName, Scene, Status } from './types.ts'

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

describe('one thing done on several boards', () => {
  const name = (id: string, part: Partial<BoardName> = {}): BoardName => ({ id, name: id.toUpperCase(), wakes: true, ...part })
  const work = { what: 'show.message', with: { text: 'a' }, done: 'Mesaj gösterildi.' } as const
  /** Boards that answer when they are told to; the own one is asked without `pc.boards.ask`. */
  function answers() {
    const open = new Map<string, PromiseWithResolvers<unknown>>()
    const asked: string[] = []
    const ask_ = ((what: string, given: { id?: string }) => {
      const id = what === 'pc.boards.ask' ? given.id ?? '' : 'own'
      asked.push(id)
      const answer = Promise.withResolvers<unknown>()
      open.set(id, answer)
      return answer.promise
    }) as unknown as typeof ask
    return { ask: ask_, asked, open }
  }

  it('says of each what came of it, and of all in one sentence', async () => {
    const { ask, open, asked } = answers()
    const all = doOn([name('own'), name('e1'), name('e2')], 'own', work, ask)
    await settle()
    expect(asked).toEqual(['own', 'e1', 'e2'])
    expect(keptNow().results['e1']).toEqual({ state: 'busy', text: '' })
    open.get('own')?.resolve(null)
    open.get('e1')?.reject(new Refused('ekran-kilitli'))
    open.get('e2')?.resolve(null)
    expect(await all).toEqual({ text: '2 tahtada yapıldı, 1 tahtada yapılamadı: E1.', well: false })
    expect(keptNow().results['e1']).toEqual({ state: 'failed', text: 'Tahtanın ekranı kilitli; şu anda bir şey gösterilemez. Önce kilidi açın.' })
    expect(keptNow().results['e2']).toEqual({ state: 'done', text: 'Mesaj gösterildi.' })
    expect([outcome({ done: 3 }), outcome({ done: 0, failed: ['A', 'B'] }), outcome({ done: 1, failed: ['A'], unknown: ['B'] })])
      .toEqual(['3 tahtada yapıldı.', '2 tahtada yapılamadı: A, B.', '1 tahtada yapıldı; 1 tahtada yapılamadı: A; 1 tahtada sonuç bilinmiyor: B.'])
  })

  it('does nothing on a board that is still at the last thing, and four at most at once', async () => {
    const { ask, open, asked } = answers()
    const ids = ['f1', 'f2', 'f3', 'f4', 'f5']
    const one = doOn(ids.map((id) => name(id)), '', work, ask)
    await settle()
    expect(asked).toEqual(['f1', 'f2', 'f3', 'f4'])
    expect(await doOn([name('f1'), name('f5')], '', work, ask)).toEqual({ text: '2 tahtada önceki iş sürdüğü için yapılmadı: F1, F5.', well: false })
    const two = doOn([name('f1'), name('f6')], '', work, ask)
    await settle()
    expect(asked.slice(4)).toEqual(['f6'])
    open.get('f6')?.resolve(null)
    expect((await two).text).toBe('1 tahtada yapıldı, 1 tahtada önceki iş sürdüğü için yapılmadı: F1.')
    forgetResults()
    expect(Object.keys(keptNow().results).toSorted()).toEqual(ids)
    for (const id of ids.slice(0, 4)) open.get(id)?.resolve(null)
    await settle()
    open.get('f5')?.resolve(null)
    expect((await one).well).toBe(true)
  })

  it('counts as not done what a board did only in part', async () => {
    const { ask, open } = answers()
    const all = doOn([name('g1')], '', { ...work, missed: (answer) => (answer === 1 ? 'Bir adım yapılamadı.' : null) }, ask)
    await settle()
    open.get('g1')?.resolve(1)
    expect((await all).well).toBe(false)
    expect(keptNow().results['g1']?.text).toBe('Bir adım yapılamadı.')
  })

  it('does not call undone what may have been done', async () => {
    for (const code of ['gecikti', 'kesildi']) {
      const { ask, open } = answers()
      const all = doOn([name('i1')], '', work, ask)
      await settle()
      open.get('i1')?.reject(new Refused(code))
      expect(await all).toEqual({ text: '1 tahtada sonuç bilinmiyor: I1.', well: false })
      expect(keptNow().results['i1']?.state).toBe('unknown')
    }
    expect([patience('scene.run'), patience('power.lock')]).toEqual([21 * 60_000 + 10_000, 70_000])
  })

  it('knows of several requests whether something was changed', async () => {
    const went = async (said: Record<string, unknown>) => {
      const ask_ = ((_: string, given: { do: string }) => {
        const answer = said[given.do]
        return answer instanceof Refused ? Promise.reject(answer) : Promise.resolve(answer)
      }) as unknown as typeof ask
      await doOn([name('n1')], '', async (via) => {
        await via('web.get', {})
        await via('web.set', {})
        return (await via('tasks.get', {})) ? { done: true, text: 'Oldu.' } : { done: false, text: 'Başka çıktı.' }
      }, ask_)
      return keptNow().results['n1']
    }
    expect(await went({ 'tasks.get': 1 })).toEqual({ state: 'done', text: 'Oldu.' })
    expect(await went({})).toEqual({ state: 'failed', text: 'Başka çıktı.' })
    // A question that was lost has changed nothing.
    expect(await went({ 'web.get': new Refused('gecikti') })).toEqual({ state: 'failed', text: 'Tahtadan yanıt gelmedi; hiçbir şey değiştirilmedi.' })
    expect((await went({ 'web.set': new Refused('istek') }))?.state).toBe('failed')
    expect((await went({ 'web.set': new Refused('kesildi') }))?.state).toBe('unknown')
    expect((await went({ 'tasks.get': new Refused('tahta-ulasilmadi') }))?.state).toBe('unknown')
  })

  it('tells the window while there is work, also what waits its turn', async () => {
    const told: unknown[] = []
    vi.stubGlobal('ipc', { postMessage: (text: string) => told.push(JSON.parse(text)) })
    const { ask, open } = answers()
    const ids = ['k1', 'k2', 'k3', 'k4', 'k5']
    const all = doOn(ids.map((id) => name(id)), '', work, ask)
    await settle()
    for (const id of ids.slice(0, 4)) open.get(id)?.resolve(null)
    await settle()
    expect(told).toEqual([{ do: 'pc.boards.doing', with: { on: true } }])
    open.get('k5')?.resolve(null)
    await all
    expect(told.at(-1)).toEqual({ do: 'pc.boards.doing', with: { on: false } })
    vi.unstubAllGlobals()
  })

  it('leaves a busy board out of the question, and does not switch it off later either', async () => {
    const { ask, open, asked } = answers()
    const [a, b] = [name('l1'), name('l2')]
    const scene = doOn([a], '', work, ask)
    await settle()
    let list: string[] = []
    const all = switchOff([a, b], [a, b], '', async (question) => {
      list = question.list
      expect(question.text).toBe('Kaydedilmemiş çalışmalar kaybolur.')
      open.get('l1')?.resolve(null)
      await scene
      return true
    }, ask)
    await settle()
    open.get('l2')?.resolve(null)
    expect(await all).toEqual({ text: '1 tahtada yapıldı, 1 tahtada önceki iş sürdüğü için yapılmadı: L1.', well: false })
    expect([list, asked]).toEqual([['L2'], ['l1', 'l2']])
    // The last one: the other has just been switched off, whatever the list says.
    let text = ''
    await switchOff([a], [a, b], '', async (question) => { text = question.text; return false }, ask)
    expect(text).toContain('Açık tahta kalmıyor')
    await switchOff([a], [a, b, name('l3')], '', async (question) => { text = question.text; return false }, ask)
    expect(text).not.toContain('Açık tahta kalmıyor')
  })

  it('lists the scenes with the boards that have them', () => {
    const scene = (of: string): Scene => ({ name: of, steps: [] })
    expect(scenesOf([{ id: 'a', scenes: [scene('Sınav'), scene('Derse başla')] }, { id: 'b', scenes: [scene('Derse başla')] }, { id: 'c', scenes: [] }]))
      .toEqual([{ name: 'Derse başla', on: ['a', 'b'] }, { name: 'Sınav', on: ['a'] }])
  })

  it('switches nothing off when the user changes their mind', async () => {
    const { ask, open, asked } = answers()
    const two = [name('h1'), name('h2')]
    expect(await switchOff(two, two, '', async () => false, ask)).toBeNull()
    expect(asked).toEqual([])
    const all = switchOff(two, two, '', async (question) => question.text.endsWith('yeniden açılamaz.'), ask)
    await settle()
    expect(asked).toEqual(['h1', 'h2'])
    for (const id of asked) open.get(id)?.resolve(null)
    expect((await all)?.text).toBe('2 tahtada yapıldı.')
  })

  it('asks before boards are switched off, and says which cannot be called back', () => {
    const [well, usb, none] = [name('a'), name('b', { usb: true }), name('c', { wakes: false })]
    expect(offQuestion([well], 1)).toMatchObject({ title: '1 tahta kapatılsın mı?', text: 'Kaydedilmemiş çalışmalar kaybolur.', list: ['A'], yes: 'Kapat', danger: true })
    const marked = offQuestion([well, usb, none], 1)
    expect(marked.list).toEqual(['A', 'B (uzaktan açılmayabilir)', 'C (uzaktan açılamaz)'])
    expect(marked.text).toBe('Kaydedilmemiş çalışmalar kaybolur. İşaretli tahtaları yeniden açmak için başına gitmeniz gerekebilir.')
    expect(offQuestion([well], 0).text).toBe('Kaydedilmemiş çalışmalar kaybolur. Açık tahta kalmıyor; bu durumda hiçbiri buradan yeniden açılamaz.')
  })
})
