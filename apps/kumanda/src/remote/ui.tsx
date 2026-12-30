import type { ComponentChildren, RefObject } from 'preact'
import { useRef } from 'preact/hooks'
import type { PhoneIntentV2 } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { openSheet, useBeforePaint } from '../motion.ts'

/** Sends one intent; `action` names the button that gets the confirming tick. Resolves to false when it failed. */
export type Send = (action: string, type: PhoneIntentV2, args?: Record<string, unknown>) => Promise<boolean>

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
 * Opens the dialog over the page while it is mounted. The browser keeps the focus inside and closes it
 * with Escape and with Android's back gesture (the `cancel` event); the focus then goes back.
 */
export function useModal(dialog: RefObject<HTMLDialogElement | null>, onOpen?: (element: HTMLDialogElement) => void) {
  useBeforePaint(() => {
    const element = dialog.current
    const before = document.activeElement
    if (element && !element.open) {
      element.showModal()
      onOpen?.(element)
    }
    return () => {
      element?.close()
      if (before instanceof HTMLElement && before.isConnected) before.focus()
    }
  }, [])
}

/**
 * A sheet from the bottom edge: a title strip, a close button and its content. A tap outside closes it,
 * unless `question`: a sheet that opened by itself must not take a tap meant for the page as its answer.
 */
export function Sheet({ title, onClose, question = false, children }: {
  title: string
  onClose: () => void
  question?: boolean
  children?: ComponentChildren
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useModal(dialog, openSheet)
  return (
    <dialog ref={dialog} className="k-sheet" aria-label={title}
      onCancel={(event) => {
        event.preventDefault()
        onClose()
      }}
      onClick={(event) => { if (!question && event.target === event.currentTarget) onClose() }}>
      <div className="k-sheet__inner">
        <div className="k-sheet__head">
          <h2>{title}</h2>
          <button className="k-round tp-press" type="button" aria-label={strings.send.close} onClick={onClose}>
            <Icon name="kapat" size={22} />
          </button>
        </div>
        {children}
      </div>
    </dialog>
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
  useModal(dialog)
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
