import { useEffect, useRef } from 'react'
import type { PhoneIntentV2 } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { Icon } from '@tahtapilot/assets/react'
import { MarkerLine } from '@tahtapilot/scenes'

/** Sends one intent; `action` names the button that gets the confirming tick. */
export type Send = (action: string, type: PhoneIntentV2, args?: Record<string, unknown>) => Promise<void>

/** 1.11v: an action icon that turns into the teacher's red tick for 900 ms after a confirmed ack. */
export function ActionIcon({ name, done, size = 24 }: { name: IconName; done: boolean; size?: number }) {
  if (!done) return <Icon name={name} size={size} />
  return <MarkerLine className="k-tick" d="M5 13 L10 18 L20 5" color="#C8302A" width={3.5} viewBox="0 0 24 24" w={size} h={size} />
}

/**
 * A question asked on a torn-out sheet before something that cannot be taken
 * back from the phone (closing a program, switching the board off).
 */
export function Confirm({ title, body, yes, no, onYes, onNo }: {
  title: string
  body?: string
  yes: string
  no: string
  onYes: () => void
  onNo: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const element = dialog.current
    const before = document.activeElement
    if (element && !element.open) element.showModal()
    return () => {
      element?.close()
      if (before instanceof HTMLElement && before.isConnected) before.focus()
    }
  }, [])
  return (
    <dialog ref={dialog} className="k-confirm" role="alertdialog" aria-label={title}
      onCancel={(event) => {
        event.preventDefault()
        onNo()
      }}>
      <strong>{title}</strong>
      {body && <p>{body}</p>}
      <div className="k-confirm__row">
        <button className="tp-btn tp-btn--danger tp-press" onClick={onYes}>{yes}</button>
        <button className="tp-btn tp-btn--quiet tp-press" autoFocus onClick={onNo}>{no}</button>
      </div>
    </dialog>
  )
}
