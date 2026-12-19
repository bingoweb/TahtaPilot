import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import type { IconName } from '@tahtapilot/assets'
import { strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { ackMessage } from '../feedback.ts'
import type { BagItem } from './bag.ts'
import { displayStem, reopenFromBag } from './bag.ts'
import { UploadError } from './upload.ts'

const icons: Record<BagItem['media'], IconName> = {
  pdf: 'pdf', image: 'gorsel', video: 'video', audio: 'ses',
}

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

  async function reopen(item: BagItem) {
    if (busy) return
    setBusy(item.materialId)
    setError(null)
    setProgress(0)
    try {
      const result = await reopenFromBag(link, item, setProgress)
      onReopen(item, result.materialId)
    } catch (failure) {
      setError(failure instanceof UploadError ? strings.send[failure.code] :
        failure instanceof Error ? ackMessage(failure.message) : strings.send.failedNetwork)
      if (failure instanceof UploadError && failure.code === 'expired') onExpired(item)
    } finally {
      setBusy(null)
    }
  }

  if (items.length === 0 && !error) return null
  return (
    <div className="k-recent">
      {items.length > 0 && <h3 className="k-kicker">{strings.recent.title}</h3>}
      {items.slice(-3).toReversed().map((item, index) => {
        const stem = displayStem(item.displayName)
        const current = currentMaterialId === item.materialId
        return (
          <button key={item.materialId + '-' + index} className="k-recent__item tp-press"
            aria-label={strings.recent.reopen(stem)}
            aria-current={current ? 'true' : undefined}
            disabled={busy !== null || current} onClick={() => void reopen(item)}>
            <span className={'k-badge k-badge--' + item.media}>
              <Icon name={icons[item.media]} size={14} />{item.ext.toUpperCase()}
            </span>
            <span>{stem}</span>
          </button>
        )
      })}
      {busy && <div role="status">{strings.send.uploading(progress)}</div>}
      {error && <p className="k-error" role="alert">{error}</p>}
    </div>
  )
}
