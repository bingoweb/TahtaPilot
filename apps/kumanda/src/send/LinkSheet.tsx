import type { TargetedSubmitEvent } from 'preact'
import { useState } from 'preact/hooks'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { focusOnMount } from '../motion.ts'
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

  function prepare(event: TargetedSubmitEvent<HTMLFormElement>) {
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
    <div className="k-sheet" role="dialog" aria-modal="true" aria-label={strings.link.label}>
      {confirmed ? (
        <div className="k-sheet__body">
          <p className="k-sheet__question">{strings.link.confirm}</p>
          <div className="k-send-file"><Icon name="baglanti" size={26} /><strong>{confirmed.hostname}</strong></div>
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
        <form className="k-sheet__body" onSubmit={prepare}>
          <label className="k-field-label" htmlFor="tp-web-address">
            {strings.link.label}
            <input id="tp-web-address" type="text" inputMode="url" ref={focusOnMount} enterKeyHint="go"
              autoCapitalize="off" autoCorrect="off" spellcheck={false}
              placeholder={strings.link.placeholder} className="k-field" value={text}
              onInput={(event) => { setText(event.currentTarget.value); setInvalid(false) }} />
          </label>
          {invalid && <p className="k-error" role="alert">{strings.link.invalid}</p>}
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
