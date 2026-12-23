import { useEffect, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { secondsUntil } from './remote.ts'

/** What is needed now and then: lock, restart, switch off, let the board go. */
export function SystemTab({ state, pending, send, confirmed, now }: {
  state: BoardStateV2 | null
  /** The running countdown, or null when there is none worth showing (App decides). */
  pending: NonNullable<BoardStateV2['power']['pending']> | null
  send: Send
  confirmed: ReadonlySet<string>
  now: number
}) {
  const s = strings.system
  const power = state?.power ?? null
  const [asking, setAsking] = useState<'off' | 'reboot' | null>(null)
  useEffect(() => {
    if (pending) setAsking(null)
  }, [pending])
  return (
    <div className="k-page">
      {pending && <PowerCountdown pending={pending} now={now} send={send} />}
      <section className="k-card" data-reveal aria-label={s.boardTitle}>
        <h2 className="k-title">{s.boardTitle}</h2>
        <button className="k-row tp-press" onClick={() => void send('lock', 'screen.lock')}>
          <ActionIcon name="kilit" done={confirmed.has('lock')} />
          <span className="k-row__text"><strong>{s.lock}</strong></span>
        </button>
        <button className="k-row tp-press" disabled={!power?.canReboot || pending !== null} onClick={() => setAsking('reboot')}>
          <Icon name="sifirla" size={24} />
          <span className="k-row__text"><strong>{s.reboot}</strong></span>
        </button>
        <button className="k-row k-row--danger tp-press" disabled={!power?.canPowerOff || pending !== null} onClick={() => setAsking('off')}>
          <Icon name="guc" size={24} />
          <span className="k-row__text"><strong>{s.off}</strong></span>
        </button>
        {power && !power.canPowerOff && !power.canReboot && <p className="k-hint k-card__text">{s.notAllowed}</p>}
      </section>
      {asking && !pending && (
        <Confirm title={asking === 'off' ? s.offConfirm : s.rebootConfirm} body={s.confirmBody}
          yes={asking === 'off' ? s.offYes : s.rebootYes} no={s.cancel}
          onYes={() => {
            const action = asking
            setAsking(null)
            void send(action, action === 'off' ? 'power.off' : 'power.reboot')
          }}
          onNo={() => setAsking(null)} />
      )}
      <section className="k-card" data-reveal aria-label={s.leaseTitle}>
        <h2 className="k-title">{s.leaseTitle}</h2>
        <button className="k-row tp-press" onClick={() => void send('lease', 'lease.end')}>
          <ActionIcon name="telefon" done={confirmed.has('lease')} />
          <span className="k-row__text"><strong>{s.leaseEnd}</strong><span>{s.leaseHint}</span></span>
        </button>
      </section>
    </div>
  )
}

/** The board's 30-second countdown, cancellable from the phone too. */
export function PowerCountdown({ pending, now, send }: {
  pending: NonNullable<BoardStateV2['power']['pending']>
  now: number
  send: Send
}) {
  const seconds = secondsUntil(pending.at, now)
  const text = pending.action === 'off' ? strings.system.pendingOff(seconds) : strings.system.pendingReboot(seconds)
  return (
    <div className="k-countdown" role="timer" aria-live="polite">
      <Icon name="guc" size={24} />
      <strong>{text}</strong>
      <button className="tp-btn tp-press" onClick={() => void send('power-cancel', 'power.cancel')}>
        {strings.system.cancelPower}
      </button>
    </div>
  )
}
