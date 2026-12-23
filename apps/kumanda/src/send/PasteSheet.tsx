import type { TargetedClipboardEvent } from 'preact'
import { strings } from '@tahtapilot/theme'
import { Sheet } from '../remote/ui.tsx'
import { copiedFromPaste, type Copied } from './clipboard.ts'

export function PasteSheet({ onCopied, onClose }: {
  onCopied: (copied: Copied) => void
  onClose: () => void
}) {
  function paste(event: TargetedClipboardEvent<HTMLDivElement>) {
    event.preventDefault()
    if (event.clipboardData) onCopied(copiedFromPaste(event.clipboardData))
  }

  return (
    <Sheet title={strings.send.pasteTitle} onClose={onClose}>
      <div className="k-sheet__body">
        <div className="k-field k-paste-field" contentEditable autofocus role="textbox" aria-multiline="true"
          aria-label={strings.send.pasteTitle} data-hint={strings.send.pasteHint}
          onPaste={paste} onBeforeInput={(event) => event.preventDefault()}
          onInput={(event) => { event.currentTarget.textContent = '' }} />
      </div>
    </Sheet>
  )
}
