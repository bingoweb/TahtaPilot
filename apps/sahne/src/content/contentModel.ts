import type { BoardState, Media, Scene } from '@tahtapilot/protocol'
import { formatClock } from '@tahtapilot/scenes'

/** D105: elapsed/total for the board's progress line; null while the length is unknown. */
export function mediaProgress(currentS: number, durationS: number): { fraction: number; text: string } | null {
  if (!Number.isFinite(durationS) || durationS <= 0) return null
  const current = Math.min(Math.max(Number.isFinite(currentS) ? currentS : 0, 0), durationS)
  return { fraction: current / durationS, text: `${formatClock(Math.floor(current) * 1000)} / ${formatClock(Math.floor(durationS) * 1000)}` }
}

export function playFailure(error: unknown): 'pause' | 'broken' {
  return error instanceof DOMException && (error.name === 'NotAllowedError' || error.name === 'AbortError') ? 'pause' : 'broken'
}

export function fitToStage(width: number, height: number, stageWidth: number, stageHeight: number) {
  const scale = Math.min(stageWidth / width, stageHeight / height)
  return { width: width * scale, height: height * scale }
}

export function clampPan(x: number, y: number, width: number, height: number, zoom: number, stageWidth: number, stageHeight: number) {
  const maxX = Math.max(0, (width * zoom - stageWidth) / 2)
  const maxY = Math.max(0, (height * zoom - stageHeight) / 2)
  return { x: maxX === 0 ? 0 : Math.max(-maxX, Math.min(maxX, x)), y: maxY === 0 ? 0 : Math.max(-maxY, Math.min(maxY, y)) }
}

export function contentButtons(media: Media, playing: boolean) {
  if (media === 'pdf') return ['close', 'previous', 'next'] as const
  if (media === 'image') return ['close'] as const
  return ['close', playing ? 'pause' : 'play'] as const
}

export function hasBoardOverlay(state: BoardState): boolean {
  return Object.entries(state.overlays).some(([key, value]) => key !== 'timer' && key !== 'ink' && value != null)
}

export function displayedScene(state: BoardState): Scene {
  const screen = state.overlays.screen ?? null
  return screen?.mode === 'freeze' ? screen.scene : state.scene
}

export function needsInput(state: BoardState): boolean {
  return state.scene.kind !== 'idle' || state.overlays.timer !== null || hasBoardOverlay(state)
}
