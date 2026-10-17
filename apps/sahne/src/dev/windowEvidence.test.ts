import { expect, it } from 'vitest'
import { windowEvidencePassed } from './windowEvidence.ts'

it('requires actual touch delivery, a visible stage, the five-second close and collapsed native handle size', () => {
  const touch = { pointer: 'touch', trusted: true, visible: true, alwaysOnTop: true }
  const through = { pointer: 'touch', trusted: true, stageVisible: true, stageOnTop: true }
  const handle = { passed: true, snapshot: { windows: [{ label: 'handle', visible: true, alwaysOnTop: true, scale: 1.5, size: [72, 240] }] } }
  expect(windowEvidencePassed(touch, through, 'good', handle)).toBe(true)
  expect(windowEvidencePassed({ ...touch, pointer: 'mouse' }, through, 'good', handle)).toBe(false)
  expect(windowEvidencePassed(touch, { ...through, stageVisible: false }, 'good', handle)).toBe(false)
  expect(windowEvidencePassed(touch, through, 'unknown', handle)).toBe(false)
  expect(windowEvidencePassed(touch, through, 'good', { ...handle, passed: false })).toBe(false)
  expect(windowEvidencePassed(touch, through, 'good', { passed: true, snapshot: { windows: [] } })).toBe(false)
})
