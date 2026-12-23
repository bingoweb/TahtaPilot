import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { ackMessage } from '../feedback.ts'
import type { BagItem } from './bag.ts'
import { bagWhen, displayStem, reopenFromBag } from './bag.ts'
import { UploadError } from './upload.ts'

const icons: Record<BagItem['media'], IconName> = {
  pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses',
}

/** This many are shown at first; the rest open with one tap. */
const FIRST = 3

/** The files of the last seven days, newest first: a tap opens one on the board again. */
export function RecentStrip({ items, link, currentMaterialId, onReopen, onExpired }: {
  items: readonly BagItem[]
  link: BoardLink
  currentMaterialId: string | null
  onReopen: (item: BagItem, materialId: string) => void
  onExpired: (item: BagItem) => void
}) {
  const [busy, setBusy] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [progress, setProgress] = useState(0)
  const [all, setAll] = useState(false)

  async function reopen(item: BagItem) {
    if (busy) return
    setBusy(item.materialId)
    setError(null)
    setProgress(0)
    try {
      const result = await reopenFromBag(link, item, setProgress)
      onReopen(item, result.materialId)
    } catch (failure) {
      setError(failure instanceof UploadError && failure.code !== 'declined' ? strings.send[failure.code] :
        failure instanceof Error ? ackMessage(failure.message) : strings.send.failedNetwork)
      if (failure instanceof UploadError && failure.code === 'expired') onExpired(item)
    } finally {
      setBusy(null)
    }
  }

  if (items.length === 0 && !error) return null
  const shown = all ? items : items.slice(-FIRST)
  return (
    <div className="k-recent">
      {items.length > 0 && <h3 className="k-title">{strings.recent.title}</h3>}
      {shown.toReversed().map((item, index) => {
        const stem = displayStem(item.displayName)
        const current = currentMaterialId === item.materialId
        return (
          <button key={item.materialId + '-' + index} className="k-recent__item tp-press"
            aria-label={strings.recent.reopen(stem)}
            aria-current={current ? 'true' : undefined}
            disabled={busy !== null} onClick={() => void reopen(item)}>
            <Icon name={busy === item.materialId ? 'yukleniyor' : icons[item.media]} size={24}
              className={busy === item.materialId ? 'tp-spin' : undefined} />
            <span className="k-recent__text">
              <strong>{stem}</strong>
              <span>{current ? strings.recent.current : `${item.ext.toUpperCase()} · ${bagWhen(item.sentAt)}`}</span>
            </span>
          </button>
        )
      })}
      {items.length > FIRST && !all && (
        <button className="k-recent__all tp-press" onClick={() => setAll(true)}>{strings.recent.all(items.length)}</button>
      )}
      {busy && progress > 0 && <div role="status">{strings.send.uploading(progress)}</div>}
      {error && <p className="k-error" role="alert">{error}</p>}
    </div>
  )
}
