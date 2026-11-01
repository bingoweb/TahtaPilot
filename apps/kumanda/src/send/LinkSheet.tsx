import { useState, type FormEvent } from 'react'
import { strings } from '@tahtapilot/theme'
import { normalizeUrl } from './linkInput.ts'

export function LinkSheet({ onClose, onSend, initialUrl = '' }: {
  onClose: () => void
  onSend: (url: string) => Promise<void>
  initialUrl?: string
}) {
  const [text, setText] = useState(initialUrl)
  const [confirmed, setConfirmed] = useState<URL | null>(null)
  const [invalid, setInvalid] = useState(false)
  const [sending, setSending] = useState(false)

  function prepare(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const url = normalizeUrl(text)
    if (!url) {
      setInvalid(true)
      return
    }
    setInvalid(false)
    setConfirmed(url)
  }

  async function paste() {
    try {
      const value = await navigator.clipboard?.readText()
      if (value !== undefined) {
        setText(value)
        setInvalid(false)
      }
    } catch {
      // Clipboard permission is optional.
    }
  }

  async function confirm() {
    if (!confirmed || sending) return
    setSending(true)
    try {
      await onSend(confirmed.href)
      onClose()
    } catch {
      // The phone's send handler reports failed intents.
    } finally {
      setSending(false)
    }
  }

  return (
    <div role="dialog" aria-modal="true" aria-label={strings.link.label}>
      {confirmed ? (
        <div className="k-send-confirm">
          <p>{strings.link.confirm}</p>
          <div className="k-send-sheet"><strong>{confirmed.hostname}</strong></div>
          <div className="k-sheet-actions">
            <button className="tp-btn tp-press" type="button" disabled={sending}
              onClick={() => void confirm()}>{strings.send.confirm}</button>
            <div className="k-sheet-actions__row">
              <button className="tp-btn tp-btn--quiet tp-press" type="button" disabled={sending}
                onClick={onClose}>{strings.send.cancel}</button>
            </div>
          </div>
        </div>
      ) : (
        <form className="k-send-confirm" onSubmit={prepare}>
          <label className="k-send-sheet" htmlFor="tp-web-address">
            {strings.link.label}
            <input id="tp-web-address" type="text" inputMode="url" autoFocus enterKeyHint="go"
              autoCapitalize="off" autoCorrect="off" spellCheck={false}
              placeholder={strings.link.placeholder} className="k-field" value={text}
              onChange={(event) => { setText(event.target.value); setInvalid(false) }} />
          </label>
          {invalid && <p role="alert">{strings.link.invalid}</p>}
          <div className="k-sheet-actions">
            <button className="tp-btn tp-press" type="submit">{strings.link.send}</button>
            <div className="k-sheet-actions__row">
              <button className="tp-btn tp-btn--quiet tp-press" type="button"
                onClick={() => void paste()}>{strings.link.paste}</button>
              <button className="tp-btn tp-btn--quiet tp-press" type="button"
                onClick={onClose}>{strings.send.cancel}</button>
            </div>
          </div>
        </form>
      )}
    </div>
  )
}
