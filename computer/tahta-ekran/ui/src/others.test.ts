import { afterEach, describe, expect, it, vi } from 'vitest'
import { Refused, type ask } from './bridge.ts'
import { aimOf, atMost, begin, behindOf, BEGUN, doOn, due, EVERY, forgetResults, jobSeen, keptNow, lookAtAll, offersOf, offQuestion, outcome, patience, scenesOf, sentence, switchOff, whole, wrongNow, type Counted, type Look } from './others.ts'
import type { BoardName, Job, Scene, Status } from './types.ts'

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
    const all = switchOff([a, b], [a, b], '', null, async (question) => {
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
    await switchOff([a], [a, b], '', null, async (question) => { text = question.text; return false }, ask)
    expect(text).toContain('Açık tahta kalmıyor')
    await switchOff([a], [a, b, name('l3')], '', null, async (question) => { text = question.text; return false }, ask)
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
    expect(await switchOff(two, two, '', null, async () => false, ask)).toBeNull()
    expect(asked).toEqual([])
    const all = switchOff(two, two, '', null, async (question) => question.text.endsWith('yeniden açılamaz.'), ask)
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

describe('an installation on several boards', () => {
  const name = (id: string): BoardName => ({ id, name: id.toUpperCase(), wakes: true })
  const job = (part: Partial<Job> = {}): Job => ({ work: 'install', package: 'vlc', state: 'downloading', ...part })
  const half = 30_000
  /** Boards that say what they were told to: `begins` to the request, `now` to every look. */
  function shop(begins: Record<string, unknown> = {}) {
    const now: Record<string, Job | null | Refused> = {}
    /** Seconds since each board's start; long ago when nothing is said. */
    const up: Record<string, number> = {}
    const asked: string[] = []
    const say = (answer: unknown) => (answer instanceof Refused ? Promise.reject(answer) : Promise.resolve(answer))
    const ask_ = ((what: string, given: { id: string; do?: string }) => {
      asked.push(`${given.id ?? 'own'} ${given.do ?? what}`)
      if (what !== 'pc.boards.look') return say(begins[given.id] ?? null)
      const said = now[given.id]
      return say(said instanceof Refused ? said : { ...well, status: { ...status, up: up[given.id] ?? 1e6, job: said ?? null } })
    }) as unknown as typeof ask
    const looks = (id: string) => asked.filter((a) => a === `${id} pc.boards.look`).length
    const start = (ids: string[], own = '', without: string[] = []) => doOn(ids.map(name), own, begin('packages.install', own, Object.fromEntries(ids.map((id) => [id, 'vlc'])), Object.fromEntries(without.map((id) => [id, 'Listesinde yok.'])), ask_), ask_, [], BEGUN)
    return { ask: ask_, asked, now, up, looks, start }
  }
  const later = (ms: number) => vi.advanceTimersByTimeAsync(ms)
  const seen = (id: string) => keptNow().jobs[id]?.job
  /** The page is opened, and looks at them once. */
  const open = async (ids: string[], ask_: typeof ask) => {
    const { ask: list } = boards(ids)
    const look = lookAtAll(ids, new AbortController().signal, ((what: 'pc.boards.find', given: object) => (what === 'pc.boards.find' ? list : ask_)(what, given)) as typeof ask)
    await later(1)
    await look
  }

  it('begins on each, and tells of one that is done, one that failed and one that is busy', async () => {
    vi.useFakeTimers()
    const { now, start, looks, ask } = shop({ p3: new Refused('kurulum') })
    expect(await start(['p1', 'p2', 'p3', 'p4'], '', ['p4'])).toEqual({ text: '2 tahtada kurulum başladı, 2 tahtada yapılamadı: P3, P4.', well: false })
    expect(keptNow().results['p1']).toBeUndefined()
    expect(keptNow().jobs['p1']?.job).toEqual(job({ state: 'starting' }))
    expect(keptNow().results['p3']?.text).toMatch(/bir kurulum sürüyor/)
    expect(keptNow().results['p4']?.text).toBe('Listesinde yok.')
    now['p1'] = job({ part: 0.4 })
    now['p2'] = job()
    await later(half)
    expect(seen('p1')).toEqual(job({ part: 0.4 }))
    now['p1'] = job({ state: 'done' })
    now['p2'] = job({ state: 'failed', why: 'dolu' })
    await later(half)
    expect([seen('p1')?.state, seen('p2')?.why]).toEqual(['done', 'dolu'])
    // Nothing more is asked, nor is the end put away by itself.
    await later(10 * half)
    expect([looks('p1'), looks('p2'), looks('p3')]).toEqual([2, 2, 0])
    await jobSeen('p2', '', ask)
    expect([seen('p1')?.state, keptNow().jobs['p2']]).toEqual(['done', undefined])
  })

  it('says so when the installation was put away elsewhere', async () => {
    vi.useFakeTimers()
    const { now, start, looks } = shop()
    await start(['q1'])
    now['q1'] = job()
    await later(half)
    now['q1'] = null
    await later(half)
    expect(keptNow().jobs['q1']?.text).toBe('Kurulum bitti; sonucunu tahtanın “Güncellemeler” sayfasında görebilirsiniz.')
    await later(10 * half)
    expect(looks('q1')).toBe(2)
    forgetResults()
    expect(keptNow().jobs['q1']).toBeUndefined()
  })

  it('asks for an hour and not longer, also when it is found going on afterwards', async () => {
    vi.useFakeTimers()
    const { now, start, looks, ask } = shop()
    now['r1'] = job()
    now['r2'] = new Refused('tahta-ulasilmadi')
    await start(['r1', 'r2'])
    await later(60 * 60_000 + half)
    expect(keptNow().jobs['r1']?.text).toBe('Kurulum hâlâ sürüyor; sonucu tahtanın “Güncellemeler” sayfasında görebilirsiniz.')
    expect(keptNow().jobs['r2']?.text).toBe('Kurulumun sonucu alınamadı; tahtanın “Güncellemeler” sayfasında görebilirsiniz.')
    expect(looks('r1')).toBe(120)
    await open(['r1'], ask)
    await later(4 * half)
    expect(looks('r1')).toBe(121)
    // What was heard last says more than that nobody looked.
    expect(keptNow().jobs['r1']).toMatchObject({ late: true, job: job() })
    expect(keptNow().jobs['r1']?.text).toBeUndefined()
    now['r1'] = job({ state: 'done' })
    await open(['r1'], ask)
    expect([seen('r1')?.state, keptNow().jobs['r1']?.late]).toEqual(['done', undefined])
  })

  it('takes up one that it finds going on, and one that may have begun', async () => {
    vi.useFakeTimers()
    const { now, start, looks } = shop({ s1: new Refused('kesildi'), s2: new Refused('kesildi') })
    now['s1'] = job()
    expect((await start(['s1', 's2'])).text).toBe('2 tahtada sonuç bilinmiyor: S1, S2.')
    await later(2 * half)
    // The other had nothing going on: no end is told of it.
    expect([looks('s1'), looks('s2'), keptNow().jobs['s2']]).toEqual([3, 1, undefined])
  })

  it('does not take a look from before it began for its end, and leaves the own board to the window', async () => {
    vi.useFakeTimers()
    const { start, looks, ask, now } = shop()
    const slow = Promise.withResolvers<unknown>()
    const old = lookAtAll(['t1'], new AbortController().signal, ((what: string) => (what === 'pc.boards.find' ? Promise.resolve([{ id: 't1', online: true }]) : slow.promise)) as unknown as typeof ask)
    await later(5)
    await start(['t1', 't2'], 't2')
    slow.resolve({ ...well, status: { ...status, job: null } })
    await old
    expect(keptNow().jobs['t1']?.job?.state).toBe('starting')
    now['t1'] = job({ state: 'done' })
    await later(half)
    expect([seen('t1')?.state, looks('t2'), keptNow().jobs['t2']]).toEqual(['done', 0, undefined])
  })

  it('keeps an end that nobody has read, also when the board was off meanwhile', async () => {
    vi.useFakeTimers()
    const { now, up, start, ask } = shop({})
    await start(['u1', 'u2', 'u3'])
    now['u1'] = job({ state: 'failed', why: 'dolu' })
    now['u2'] = job({ state: 'done' })
    now['u3'] = job()
    await later(half)
    // The first and the third start anew and know nothing any more; the second was put away in another window.
    Object.assign(now, { u1: null, u2: null, u3: null })
    Object.assign(up, { u1: 5, u3: 5 })
    await later(half)
    await open(['u1', 'u2', 'u3'], ask)
    expect([seen('u1')?.why, keptNow().jobs['u2']]).toEqual(['dolu', undefined])
    expect(keptNow().jobs['u3']?.text).toBe('Tahta kurulum sırasında yeniden başlamış; kurulum yarım kalmış olabilir. Sonucuna tahtanın “Güncellemeler” sayfasında bakın.')
    // One that is off now is put away here all the same, but not when it said no.
    const says = (code: string) => (() => Promise.reject(new Refused(code))) as unknown as typeof ask
    await expect(jobSeen('u1', '', says('izin'))).rejects.toThrow()
    expect(seen('u1')?.why).toBe('dolu')
    await jobSeen('u1', '', says('tahta-ulasilmadi'))
    expect(keptNow().jobs['u1']).toBeUndefined()
  })

  it('keeps an end that a Windows board forgot without a restart, and follows another begun after the hour', async () => {
    vi.useFakeTimers()
    const { now, start, looks, ask } = shop()
    const windows = ((what: 'pc.boards.look', given: { id: string }) => (ask(what, given) as unknown as Promise<Look>).then((got) => (got?.status ? { ...got, status: { ...got.status, os: 'windows' } } : got))) as unknown as typeof ask
    await start(['w1', 'w2'])
    now['w1'] = job({ state: 'failed', why: 'dolu' })
    now['w2'] = job()
    await later(half)
    now['w1'] = null
    await open(['w1'], windows)
    expect(seen('w1')?.why).toBe('dolu')
    await later(60 * 60_000)
    expect(keptNow().jobs['w2']?.late).toBe(true)
    now['w2'] = job({ package: 'gimp' })
    await open(['w2'], ask)
    expect(keptNow().jobs['w2']?.late).toBeUndefined()
    const before = looks('w2')
    await later(2 * half)
    expect(looks('w2')).toBe(before + 2)
  })

  it('switches no board off that installs something', async () => {
    vi.useFakeTimers()
    const { now, start, ask, asked } = shop()
    await start(['x1', 'x2'])
    now['x1'] = job({ state: 'done' })
    now['x2'] = job()
    await later(half)
    const four = ['x1', 'x2', 'x3', 'x4'].map(name)
    const said = await switchOff(four, four, 'x4', job(), async (question) => question.list.join() === 'X1,X3', ask)
    expect(said).toEqual({ text: '2 tahtada yapıldı, 2 tahtada önceki iş sürdüğü için yapılmadı: X2, X4.', well: false })
    expect(asked.filter((a) => a.endsWith('power.off'))).toEqual(['x1 power.off', 'x3 power.off'])
  })

  it('follows a new installation by a round of its own', async () => {
    vi.useFakeTimers()
    const { now, start, looks } = shop()
    now['v1'] = job()
    await start(['v1'])
    await later(half / 2)
    await start(['v1'])
    await later(half / 2)
    expect(looks('v1')).toBe(0)
    await later(half / 2)
    expect(looks('v1')).toBe(1)
    await later(half)
    expect(looks('v1')).toBe(2)
  })

  const offer = (pack: string, installed = false, called = pack.toUpperCase()) => ({ package: pack, name: called, kind: 'Grafik', installed })

  const pardus = <T,>(list: T) => ({ ...list, windows: false })

  it('joins the lists of the boards, each program once', () => {
    expect(offersOf([{ id: 'a', offers: [offer('vlc', true), offer('gimp')] }, { id: 'b', offers: [offer('gimp', true)] }, { id: 'c', offers: [offer('kdenlive'), offer('vlc')] }].map(pardus))).toEqual([
      { name: 'VLC', kind: 'Grafik', packages: { a: 'vlc', c: 'vlc' }, installed: ['a'] },
      { name: 'GIMP', kind: 'Grafik', packages: { a: 'gimp', b: 'gimp' }, installed: ['b'] },
      { name: 'KDENLIVE', kind: 'Grafik', packages: { c: 'kdenlive' }, installed: [] },
    ])
    expect(patience('packages.store')).toBe(180_000)
  })

  it('knows a program by its name where the boards call its package otherwise', () => {
    const lists = [{ id: 'a', windows: true, offers: [offer('Mozilla.Firefox', true, 'Firefox')] }, { id: 'b', windows: true, offers: [offer('Mozilla.Firefox.tr', false, 'Firefox')] }]
    expect(offersOf(lists)).toEqual([{ name: 'Firefox', kind: 'Grafik', packages: { a: 'Mozilla.Firefox', b: 'Mozilla.Firefox.tr' }, installed: ['a'] }])
    // The package decides wherever it is known, whichever comes first; two of one name on one board stay two.
    const two = [{ id: 'a', windows: true, offers: [offer('x1', false, 'X')] }, { id: 'b', windows: true, offers: [offer('y1', true, 'X'), offer('x1', false, 'X')] }]
    const rows = [{ a: 'x1', b: 'x1' }, { b: 'y1' }]
    expect(offersOf(two).map((o) => o.packages)).toEqual(rows)
    expect(offersOf(two).map((o) => o.installed)).toEqual([[], ['b']])
    // Two Pardus programs of one name are two programs.
    const other = [{ id: 'a', offers: [offer('x1', false, 'X')] }, { id: 'b', offers: [offer('y1', false, 'X')] }].map(pardus)
    expect(offersOf(other)).toHaveLength(2)
  })

  it('installs only where it is missing and can be had, and leaves no chosen board unsaid', () => {
    const [a, b, c, d] = [name('a'), name('b'), name('c'), name('d')]
    const one = { name: 'VLC', kind: '', packages: { a: 'vlc', b: 'vlc', x: 'vlc' }, installed: ['a'] }
    expect(aimOf(one, [a, b, c, d], ['a', 'b', 'c'])).toEqual({ to: [b], none: [c], lost: [d] })
  })

  it('updates the chosen boards that have something waiting and are at nothing', () => {
    const of = (id: string, count: number, at: Job | null = null) => ({ board: name(id), job: at, look: { ...well, updates: { version: '1', waiting: Array.from({ length: count }, () => ({ name: 'a', old: null, new: '1' })), checked: null, restart: false } } })
    const all = [of('a', 1), of('b', 0), of('c', 2, job()), of('d', 2, job({ state: 'done' })), of('e', 1), { ...of('f', 1), look: well }]
    expect(behindOf(all, ['a', 'b', 'c', 'd', 'f'].map(name)).map((o) => o.board.id)).toEqual(['a', 'd'])
  })
})
