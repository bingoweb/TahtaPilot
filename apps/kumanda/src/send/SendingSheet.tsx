import type { CSSProperties } from 'react'
import { Icon } from '@tahtapilot/assets/react'
import type { IconName } from '@tahtapilot/assets'
import type { BagItem } from './bag.ts'
import { displayStem } from './bag.ts'

export type SheetFile = { name: string; ext: string; media: BagItem['media'] }
export type SheetPhase = 'preparing' | 'uploading' | 'waiting' | 'opened'

const icons: Record<BagItem['media'], IconName> = {
  pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses',
}

export function SendingSheet({ file, phase, progress }: {
  file: SheetFile
  phase: SheetPhase
  progress: number
}) {
  return (
    <div className={'k-sending' + (phase === 'opened' ? ' is-sent' : '')} data-phase={phase}>
      <span className="k-sending__icon" aria-hidden="true"><Icon name="gonder" size={20} /></span>
      <span className={'k-badge k-badge--' + file.media}>
        <Icon name={icons[file.media]} size={14} />{file.ext.toUpperCase()}
      </span>
      <strong className="k-sending__name">{displayStem(file.name)}</strong>
      <span className="k-sending__bar"
        style={{ '--tp-progress': progress / 100 } as CSSProperties} aria-hidden="true" />
    </div>
  )
}
