import { record } from './fieldModel.ts'

export function windowEvidencePassed(touch: unknown, through: unknown, observation: string, handle: unknown): boolean {
  if (!record(touch) || !record(through) || !record(handle) || !record(handle.snapshot) || !Array.isArray(handle.snapshot.windows)) return false
  const win: unknown = handle.snapshot.windows.find((window: unknown) => record(window) && window.label === 'handle')
  if (!record(win) || typeof win.scale !== 'number' || !Array.isArray(win.size) || typeof win.size[0] !== 'number' || typeof win.size[1] !== 'number') return false
  const collapsed = Math.abs(win.size[0] - 48 * win.scale) <= 1 && Math.abs(win.size[1] - 160 * win.scale) <= 1
  return touch.pointer === 'touch' && touch.trusted === true && touch.visible === true && touch.alwaysOnTop === true && through.pointer === 'touch' && through.trusted === true && through.stageVisible === true && through.stageOnTop === true && observation === 'good' && handle.passed === true && win.visible === true && win.alwaysOnTop === true && collapsed
}
