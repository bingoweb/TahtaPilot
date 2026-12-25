import { beforeAll, describe, expect, it, vi } from 'vitest'
import list from '../../../../contracts/yonetim-istekler.json'
import { WINDOWS } from './pages.ts'
import type { RequestName } from './requests.ts'

type One = { by: string[]; changes: boolean; with: Record<string, unknown>; ok?: unknown }
const all = Object.entries(list as Record<string, One>) as [RequestName, One][]
// The window and the terminal want no answer to some.
const answered = all.filter(([, one]) => 'ok' in one)

let answer: typeof import('./mock.ts').answer
beforeAll(async () => {
  vi.stubGlobal('location', { search: '' })
  answer = (await import('./mock.ts')).answer
})

/** Where the example board says something the real one does not. */
function differs(said: unknown, listed: unknown, at: string): string[] {
  // What may be missing is null on one side.
  if (said === null || listed === null) return []
  if (Array.isArray(said) !== Array.isArray(listed) || typeof said !== typeof listed) return [at]
  if (Array.isArray(said)) return listed instanceof Array && listed.length ? said.flatMap((one) => differs(one, listed[0], `${at}[]`)) : []
  if (typeof said !== 'object') return []
  const known = listed as Record<string, unknown>
  return Object.entries(said as object).flatMap(([key, value]) => key in known ? differs(value, known[key], `${at}.${key}`) : [`${at}.${key}`])
}

describe('the list of requests', () => {
  it.each(answered)('%s is answered by the example board, in the shape of the real one', (what, one) => {
    const said = answer(what, structuredClone(one.with))
    expect(said === null).toBe(one.ok === null)
    // The steps of a scene have a shape for each kind.
    if (!what.startsWith('scene.')) expect(differs(said, one.ok, what)).toEqual([])
  })

  it('has no name the example board makes up an answer for', () => {
    expect(() => answer('files.yok' as RequestName, {})).toThrow('bilinmiyor')
  })

  it('knows what only Windows answers', () => {
    const only = all.filter(([, one]) => one.by.join() === 'windows').map(([what]) => what)
    expect([...WINDOWS].filter((what) => what.includes('.')).toSorted()).toEqual(only.toSorted())
  })
})
