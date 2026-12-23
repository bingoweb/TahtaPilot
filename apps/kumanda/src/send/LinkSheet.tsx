import type { TargetedSubmitEvent } from 'preact'
import { useEffect, useRef, useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { Sheet } from '../remote/ui.tsx'
import { normalizeUrl } from './linkInput.ts'

/** A web address for the board's browser: one field, one button. A shared or copied address is filled in. */
export function LinkSheet({ onClose, onSend, initialUrl = '' }: {
  onClose: () => void
  /** Resolves to false when the board did not open it; the address then stays in the field. */
  onSend: (url: string) => Promise<boolean>
  initialUrl?: string
}) {
  const [text, setText] = useState(initialUrl)
  const [problem, setProblem] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const closed = useRef(false)
  useEffect(() => () => { closed.current = true }, [])

  async function submit(event: TargetedSubmitEvent<HTMLFormElement>) {
    event.preventDefault()
    if (sending) return
    const url = normalizeUrl(text)
    if (!url) {
      setProblem(strings.link.invalid)
      return
    }
    setProblem(null)
    setSending(true)
    const opened = await onSend(url.href)
    // Closed while the board was answering: another sheet may be open by now.
    if (closed.current) return
    setSending(false)
    if (opened) onClose()
    else setProblem(strings.link.failed)
  }

  async function paste() {
    try {
      const value = await navigator.clipboard?.readText()
      if (value !== undefined) {
        setText(value.trim())
        setProblem(null)
      }
    } catch {
      // Clipboard permission is optional.
    }
  }

  return (
    <Sheet title={strings.link.title} onClose={onClose}>
      <form className="k-sheet__body" onSubmit={(event) => { void submit(event) }}>
        <label className="k-field-label" htmlFor="tp-web-address">
          {strings.link.label}
          <input id="tp-web-address" type="text" inputMode="url" autofocus enterKeyHint="go"
            autoCapitalize="off" autoCorrect="off" spellcheck={false}
            placeholder={strings.link.placeholder} className="k-field" value={text}
            onInput={(event) => { setText(event.currentTarget.value); setProblem(null) }} />
        </label>
        {problem && <p className="k-error" role="alert"><Icon name="uyari" size={20} />{problem}</p>}
        <div className="k-sheet-actions">
          <button className="tp-btn tp-btn--quiet tp-press" type="button"
            onClick={() => void paste()}>{strings.link.paste}</button>
          <button className="tp-btn tp-press" type="submit" disabled={sending}>
            {sending ? strings.link.opening : strings.link.send}
          </button>
        </div>
      </form>
    </Sheet>
  )
}
