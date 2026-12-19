import type { TargetedClipboardEvent } from 'preact'
import { useRef } from 'preact/hooks'
import { strings } from '@tahtapilot/theme'
import { useBeforePaint } from '../motion.ts'
import { copiedFromPaste, type Copied } from './clipboard.ts'

export function PasteSheet({ onCopied, onClose }: {
  onCopied: (copied: Copied) => void
  onClose: () => void
}) {
  const field = useRef<HTMLDivElement>(null)

  useBeforePaint(() => {
    field.current?.focus()
  }, [])

  function paste(event: TargetedClipboardEvent<HTMLDivElement>) {
    event.preventDefault()
    if (event.clipboardData) onCopied(copiedFromPaste(event.clipboardData))
  }

  return (
    <div className="k-sheet" role="dialog" aria-modal="true" aria-label={strings.send.pasteTitle}>
      <div className="k-sheet__body k-paste-sheet">
        <span className="k-field-label">{strings.send.pasteTitle}</span>
        <div ref={field} className="k-field k-paste-field" contentEditable role="textbox" aria-multiline="true"
          aria-label={strings.send.pasteTitle} data-hint={strings.send.pasteHint}
          onPaste={paste} onBeforeInput={(event) => event.preventDefault()}
          onInput={(event) => { event.currentTarget.textContent = '' }} />
      </div>
      <div className="k-sheet-actions">
        <button className="tp-btn tp-btn--quiet tp-press" type="button"
          onClick={onClose}>{strings.send.cancel}</button>
      </div>
    </div>
  )
}
