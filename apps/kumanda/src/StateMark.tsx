import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'

/**
 * The mark above an empty or waiting state (ADR 0022): one plain icon in a neutral square,
 * no scene and no motion. The text under it says what happened and what to do.
 */
export type StateMarkKind = 'offline' | 'board-off' | 'standby' | 'connecting'

const ICONS: Record<StateMarkKind, IconName> = { offline: 'uyari', 'board-off': 'tahta', standby: 'telefon', connecting: 'yukleniyor' }

export function StateMark({ kind }: { kind: StateMarkKind }) {
  return (
    <span className={`k-state-mark k-state-mark--${kind}`} aria-hidden="true">
      <Icon name={ICONS[kind]} size={30} className={kind === 'connecting' ? 'tp-spin' : undefined} />
    </span>
  )
}
