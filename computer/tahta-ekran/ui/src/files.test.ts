import { describe, expect, it } from 'vitest'
import { NONE, choose, crumbs, join, kept, kind, left, parent, shortfall, shown, sorted } from './files.ts'
import type { Places, Row } from './types.ts'

const row = (name: string, size: number | null = 1, changed = 0): Row => ({ name, folder: size === null, size, changed, link: false })
const names = (rows: Row[]) => rows.map((r) => r.name)

describe('paths', () => {
  it('go up and down', () => {
    expect([parent('/home/a'), parent('/home'), parent('/')]).toEqual(['/home', '/', null])
    expect([join('/', 'home'), join('/home', 'a')]).toEqual(['/home', '/home/a'])
  })
  it('begin at the nearest place with a name', () => {
    const places: Places = { own: [], homes: [{ path: '/home/ali', name: 'Öğretmen', own: true }], drives: [] }
    expect(crumbs('/home/ali/Belgeler/Ders', places).map((c) => c.name)).toEqual(['Öğretmen', 'Belgeler', 'Ders'])
    expect(crumbs('/home/alice', places).map((c) => c.path)).toEqual(['/', '/home', '/home/alice'])
  })
})

describe('the list', () => {
  it('puts folders first and knows Turkish and numbers', () => {
    const rows = [row('Şiir.txt'), row('Sınav 10.pdf', 9), row('Sınav 2.pdf', 5), row('Zil', null), row('Çizim', null)]
    expect(names(sorted(rows, { by: 'name', down: false }))).toEqual(['Çizim', 'Zil', 'Sınav 2.pdf', 'Sınav 10.pdf', 'Şiir.txt'])
    expect(names(sorted(rows, { by: 'size', down: true }))).toEqual(['Zil', 'Çizim', 'Sınav 10.pdf', 'Sınav 2.pdf', 'Şiir.txt'])
  })
  it('hides dot files and finds without the marks', () => {
    const rows = [row('.gizli'), row('Müzik', null), row('IŞIK.png')]
    expect(names(shown(rows, { filter: '', hidden: false }))).toEqual(['Müzik', 'IŞIK.png'])
    expect(names(shown(rows, { filter: 'muzik', hidden: false }))).toEqual(['Müzik'])
    expect(names(shown(rows, { filter: 'isik', hidden: false }))).toEqual(['IŞIK.png'])
  })
  it('names kinds', () => {
    expect([kind(row('a.PDF')), kind(row('a.xyz')), kind(row('Makefile')), kind(row('a.b', null))].map((k) => k.name))
      .toEqual(['PDF belgesi', 'XYZ dosyası', 'Dosya', 'Klasör'])
  })
})

describe('choosing', () => {
  const all = ['a', 'b', 'c', 'd']
  it('reaches from where it began and adds one by one', () => {
    let now = choose(all, NONE, 'c', {})
    now = choose(all, now, 'a', { reach: true })
    expect([...now.chosen]).toEqual(['a', 'b', 'c'])
    now = choose(all, now, 'd', { reach: true })
    expect([...now.chosen]).toEqual(['c', 'd'])
    now = choose(all, now, 'c', { add: true })
    expect([...now.chosen]).toEqual(['d'])
  })
  it('forgets what is gone', () => {
    const now = choose(all, choose(all, NONE, 'a', {}), 'b', { add: true })
    expect(kept(now, all)).toBe(now)
    expect(kept(now, ['a'])).toEqual({ chosen: new Set(['a']), anchor: null, focus: null })
  })
})

it('keeps what could not be moved to be pasted again', () => {
  const cut = { paths: ['/a/bir.txt', '/a/iki.txt'], cut: true, system: false }
  expect(left(cut, undefined)).toBe(cut)
  expect(left(cut, { done: 2, failed: [] })).toBeNull()
  const failed = (path: string, error: string) => ({ name: 'iki.txt', path, error, detail: '' })
  expect(left(cut, { done: 1, failed: [failed('/a/iki.txt', 'dolu')] })).toEqual({ ...cut, paths: ['/a/iki.txt'] })
  // Of two with one name only the one that stayed.
  const two = { ...cut, paths: ['/a/iki.txt', '/b/iki.txt'] }
  expect(left(two, { done: 1, failed: [failed('/b/iki.txt', 'dolu')] })).toEqual({ ...cut, paths: ['/b/iki.txt'] })
  // Gone, or its copy has arrived: pasted again it would be there twice.
  expect(left(cut, { done: 0, failed: [failed('/a/bir.txt', 'yok'), failed('/a/iki.txt', 'kaynak-kaldi')] })).toBeNull()
  const copied = { ...cut, cut: false }
  expect(left(copied, { done: 2, failed: [] })).toBe(copied)
})

it('says what could not be done', () => {
  expect(shortfall({ done: 2, failed: [] })).toBeNull()
  const failed = [{ name: 'a', error: 'izin', detail: '' }, { name: 'b', error: 'yok', detail: '' }]
  expect(shortfall({ done: 1, failed })).toBe('1 öğe tamamlandı. “a”: Tahta buna izin vermedi. 1 öğe daha yapılamadı.')
})
