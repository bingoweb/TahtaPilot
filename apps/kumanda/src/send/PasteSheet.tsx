import { useEffect, useRef, type ClipboardEvent } from 'react'
import { strings } from '@tahtapilot/theme'
import { copiedFromPaste, type Copied } from './clipboard.ts'

export function PasteSheet({ onCopied, onClose }: {
  onCopied: (copied: Copied) => void
  onClose: () => void
}) {
  const field = useRef<HTMLDivElement>(null)

  useEffect(() => {
    field.current?.focus()
  }, [])

  function paste(event: ClipboardEvent<HTMLDivElement>) {
    event.preventDefault()
    onCopied(copiedFromPaste(event.clipboardData))
  }

  return (
    <div className="k-send-confirm" role="dialog" aria-modal="true" aria-label={strings.send.pasteTitle}>
      <div className="k-send-sheet k-paste-sheet">
        <span>{strings.send.pasteTitle}</span>
        <div ref={field} className="k-field k-paste-field" contentEditable role="textbox" aria-multiline="true"
          aria-label={strings.send.pasteTitle} data-hint={strings.send.pasteHint} suppressContentEditableWarning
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
