import { useRef } from 'preact/hooks'
import type { PhoneIntentV2 } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { Icon } from '@tahtapilot/assets/preact'
import { useBeforePaint } from '../motion.ts'

/** Sends one intent; `action` names the button that gets the confirming tick. */
export type Send = (action: string, type: PhoneIntentV2, args?: Record<string, unknown>) => Promise<void>

/** An action icon that turns into a green tick for 900 ms after a confirmed ack (docs/DESIGN.md §6). */
export function ActionIcon({ name, done, size = 24 }: { name: IconName; done: boolean; size?: number }) {
  if (!done) return <Icon name={name} size={size} />
  return (
    <svg className="k-tick" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path d="M5 13 L10 18 L20 5" pathLength={1} fill="none" stroke="currentColor" stroke-width={3.2}
        stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  )
}

/**
 * A question asked before something that cannot be taken back from the
 * phone (closing a program, switching the board off).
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
  useBeforePaint(() => {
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
      <span className="k-confirm__mark" aria-hidden="true">!</span>
      <strong>{title}</strong>
      {body && <p>{body}</p>}
      <div className="k-confirm__row">
        <button className="tp-btn tp-btn--danger tp-press" onClick={onYes}>{yes}</button>
        <button className="tp-btn tp-btn--quiet tp-press" autofocus onClick={onNo}>{no}</button>
      </div>
    </dialog>
  )
}
