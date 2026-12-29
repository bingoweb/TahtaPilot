import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import type { BagItem } from './bag.ts'
import { displayStem } from './bag.ts'

export type SheetFile = { name: string; ext: string; media: BagItem['media'] }
export type SheetPhase = 'preparing' | 'uploading' | 'waiting' | 'opened'

export const MEDIA_ICONS: Record<BagItem['media'], IconName> = {
  pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses',
}

export function SendingSheet({ file, phase, progress }: {
  file: SheetFile
  phase: SheetPhase
  progress: number
}) {
  return (
    <div className={'k-sending' + (phase === 'opened' ? ' is-sent' : '')} data-phase={phase}>
      <Icon name={MEDIA_ICONS[file.media]} size={24} />
      <strong className="k-sending__name">{displayStem(file.name)}</strong>
      <span className="k-sending__bar"
        style={{ '--tp-progress': progress / 100 }} aria-hidden="true" />
    </div>
  )
}
