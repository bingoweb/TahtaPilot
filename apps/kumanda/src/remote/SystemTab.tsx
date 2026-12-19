import type { ComponentChildren } from 'preact'
import { useEffect, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { MAX_SET_VOLUME } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { secondsUntil } from './remote.ts'

const STEP = 10

/** Volume, lock, power and the lease: the board as a machine. */
export function SystemTab({ state, pending, send, confirmed, now, children }: {
  state: BoardStateV2 | null
  /** The running countdown, or null when there is none worth showing (App decides). */
  pending: NonNullable<BoardStateV2['power']['pending']> | null
  send: Send
  confirmed: ReadonlySet<string>
  now: number
  children?: ComponentChildren
}) {
  const s = strings.system
  const audio = state?.audio ?? null
  const power = state?.power ?? null
  const [asking, setAsking] = useState<'off' | 'reboot' | null>(null)
  const [dragging, setDragging] = useState<number | null>(null)
  const volume = dragging ?? Math.min(audio?.volume ?? 0, MAX_SET_VOLUME)
  useEffect(() => {
    if (pending) setAsking(null)
  }, [pending])
  const setVolume = (value: number) => {
    setDragging(null)
    void send('volume', 'audio.set', { volume: Math.max(0, Math.min(MAX_SET_VOLUME, value)) })
  }
  return (
    <div className="k-system">
      <section className="k-card" data-reveal aria-label={s.volumeTitle}>
        <h2 className="k-title">{s.volumeTitle}</h2>
        {audio ? (
          <>
            <div className="k-volume">
              <button className="k-volume__step tp-press" aria-label={s.volumeDown} disabled={volume <= 0}
                onClick={() => setVolume(volume - STEP)}>−</button>
              <output className={audio.muted ? 'k-volume__value is-muted' : 'k-volume__value'}>
                {audio.muted ? s.muted : s.volumeValue(audio.volume)}
              </output>
              <button className="k-volume__step tp-press" aria-label={s.volumeUp} disabled={volume >= MAX_SET_VOLUME}
                onClick={() => setVolume(volume + STEP)}>+</button>
            </div>
            <input className="k-volume__range" type="range" min={0} max={MAX_SET_VOLUME} step={5} value={volume}
              style={{ '--k-fill': `${(volume / MAX_SET_VOLUME) * 100}%` }}
              aria-label={s.volumeLabel}
              onInput={(event) => setDragging(Number(event.currentTarget.value))}
              onPointerUp={(event) => setVolume(Number(event.currentTarget.value))}
              onKeyUp={(event) => setVolume(Number(event.currentTarget.value))}
              onPointerCancel={() => setDragging(null)} />
            <button role="switch" aria-checked={audio.muted} className="k-switch tp-press"
              onClick={() => void send('mute', 'audio.set', { muted: !audio.muted })}>
              <Icon name={audio.muted ? 'sessiz' : 'ses'} size={28} />
              <span><strong>{s.silent}</strong></span>
              <span className="k-switch__track" aria-hidden="true"><span className="k-switch__knob" /></span>
            </button>
          </>
        ) : <p className="k-pad__hint">{s.noAudio}</p>}
      </section>

      <section className="k-card" data-reveal aria-label={s.screenTitle}>
        <h2 className="k-title">{s.screenTitle}</h2>
        <button className="tp-btn tp-btn--quiet tp-press" onClick={() => void send('lock', 'screen.lock')}>
          <ActionIcon name="kilit" done={confirmed.has('lock')} />{s.lock}
        </button>
      </section>

      <section className="k-card" data-reveal aria-label={s.powerTitle}>
        <h2 className="k-title">{s.powerTitle}</h2>
        {pending ? (
          <PowerCountdown pending={pending} now={now} send={send} />
        ) : asking ? (
          <Confirm title={asking === 'off' ? s.offConfirm : s.rebootConfirm} body={s.confirmBody}
            yes={asking === 'off' ? s.offYes : s.rebootYes} no={s.cancel}
            onYes={() => {
              const action = asking
              setAsking(null)
              void send(action, action === 'off' ? 'power.off' : 'power.reboot')
            }}
            onNo={() => setAsking(null)} />
        ) : (
          <div className="k-power">
            <button className="tp-btn tp-btn--danger tp-press" disabled={!power?.canPowerOff} onClick={() => setAsking('off')}>
              <Icon name="guc" size={24} />{s.off}
            </button>
            <button className="tp-btn tp-btn--danger tp-press" disabled={!power?.canReboot} onClick={() => setAsking('reboot')}>
              <Icon name="sifirla" size={24} />{s.reboot}
            </button>
            {power && !power.canPowerOff && !power.canReboot && <p className="k-pad__hint">{s.notAllowed}</p>}
          </div>
        )}
      </section>

      <section className="k-card" data-reveal aria-label={s.leaseTitle}>
        <h2 className="k-title">{s.leaseTitle}</h2>
        <button className="tp-btn tp-btn--quiet tp-press" onClick={() => void send('lease', 'lease.end')}>
          <ActionIcon name="telefon" done={confirmed.has('lease')} />{s.leaseEnd}
        </button>
        <p className="k-pad__hint">{s.leaseHint}</p>
      </section>
      {children}
    </div>
  )
}

/** The board's 30-second countdown, cancellable from the phone too. */
export function PowerCountdown({ pending, now, send, compact = false }: {
  pending: NonNullable<BoardStateV2['power']['pending']>
  now: number
  send: Send
  compact?: boolean
}) {
  const seconds = secondsUntil(pending.at, now)
  const text = pending.action === 'off' ? strings.system.pendingOff(seconds) : strings.system.pendingReboot(seconds)
  return (
    <div className={compact ? 'k-countdown k-countdown--banner' : 'k-countdown'} role="timer" aria-live="polite">
      <Icon name="guc" size={compact ? 22 : 28} />
      <strong>{text}</strong>
      <button className="tp-btn tp-press" onClick={() => void send('power-cancel', 'power.cancel')}>
        {strings.system.cancelPower}
      </button>
    </div>
  )
}
