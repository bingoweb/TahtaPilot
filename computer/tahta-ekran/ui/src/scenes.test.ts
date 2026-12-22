import { describe, expect, it } from 'vitest'
import { detail, filePath, free, KINDS, missed, READY, ready, readyFor } from './scenes.ts'
import type { Scene } from './types.ts'

describe('a step', () => {
  it('says what it is done with', () => {
    const names = { 'chrome.desktop': 'Google Chrome' }
    expect(detail({ do: 'program', id: 'chrome.desktop' }, names)).toBe('Google Chrome')
    expect(detail({ do: 'program', id: 'vlc.desktop' }, names)).toBe('vlc')
    expect(detail({ do: 'page', address: 'https://www.eba.gov.tr/' }, names)).toBe('eba.gov.tr')
    expect(detail({ do: 'file', path: '/home/a/Ders Sunusu.pptx' }, names)).toBe('Ders Sunusu.pptx')
    expect(detail({ do: 'volume', level: 40 }, names)).toBe('%40')
    expect(detail({ do: 'lock' }, names)).toBe('')
  })

  it('goes to the board whole, or not at all', () => {
    expect(ready({ do: 'page', address: ' eba.gov.tr' })).toEqual({ do: 'page', address: 'https://eba.gov.tr' })
    expect(ready({ do: 'message', text: ' a\tb ', stays: true })).toEqual({ do: 'message', text: 'a b', stays: true })
    expect(ready({ do: 'message', text: 'ş'.repeat(301), stays: true })).toBeNull()
    for (const kind of ['program', 'page', 'file', 'message'] as const) expect(ready(KINDS[kind].blank), kind).toBeNull()
  })
})

it('the ready ones need nothing more', () => {
  for (const scene of READY) for (const step of scene.steps) expect(ready(step), scene.name).toEqual(step)
})

it('a name is used once', () => {
  const all: Scene[] = [{ name: 'Sınav', steps: [] }, { name: 'Sınav 2', steps: [] }]
  expect(free('Sınav', all)).toBe('Sınav 3')
  expect(free('Sunum', all)).toBe('Sunum')
})

it('tells which step did not work, and why', () => {
  const scene: Scene = { name: 'Sınav', steps: [{ do: 'close' }, { do: 'mute' }] }
  expect(missed(scene, { done: 2, failed: [] }, {})).toBeNull()
  const said = missed(scene, { done: 1, failed: [{ step: 0, error: 'acik-kaldi', detail: 'LibreOffice Writer' }] }, {})
  expect(said).toBe('“Sınav” çalıştı ama 1 adım yapılamadı. Açık pencereleri kapat: Kaydedilmemiş çalışma olabileceği için açık kalan var. (LibreOffice Writer)')
})

it('takes a path as Windows copies it', () => {
  expect(filePath('"C:\\Users\\a\\Sunu.pptx"')).toBe('C:/Users/a/Sunu.pptx')
  expect(filePath(' /home/a/b\\c ')).toBe('/home/a/b\\c')
  expect(ready({ do: 'file', path: 'C:\\a.pdf' })).toEqual({ do: 'file', path: 'C:/a.pdf' })
  expect(ready({ do: 'file', path: 'a.pdf' })).toBeNull()
})

it('offers only the steps the board does', () => {
  const some = readyFor((request) => request === 'step.close' || request === 'step.mute')
  expect(some.every((s) => s.steps.every((step) => step.do === 'close' || step.do === 'mute'))).toBe(true)
  expect(readyFor(() => true)).toEqual(READY)
  expect(readyFor(() => false)).toEqual([])
})
