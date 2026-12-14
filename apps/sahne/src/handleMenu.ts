import type { BoardState, IntentType } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'

export function extraHandleItems(state: BoardState | null): { lab: string; label: string; type: IntentType; args: Record<string, unknown> }[] {
  if ((state?.overlays.screen ?? null) === null) return []
  return [{ lab: 'handle.screen-show', label: strings.screen.show, type: 'screen.show', args: {} }]
}
