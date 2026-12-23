import { useEffect, useRef, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { MAX_SET_VOLUME } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import type { Send } from './ui.tsx'

const STEP = 10
/** Taps in a row become one intent, sent when the finger rests. */
export const REST_MS = 250
/** How long the chosen sound is shown while the board has not reported it. */
export const TRUST_MS = 3_000

type Audio = { volume: number; muted: boolean }

/** The board's sound on the main page: mute, quieter, louder. */
export function VolumeBar({ audio, send, canSend }: {
  audio: NonNullable<BoardStateV2['audio']>
  send: Send
  /** Whether the board still listens to this phone; asked when the page goes away with a level still waiting. */
  canSend: () => boolean
}) {
  const s = strings.system
  const [chosen, setChosen] = useState<Audio | null>(null)
  const waiting = useRef<{ timer: ReturnType<typeof setTimeout>; args: Partial<Audio>; run: () => void } | null>(null)
  const trust = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const volume = chosen?.volume ?? Math.min(audio.volume, MAX_SET_VOLUME)
  const muted = chosen?.muted ?? audio.muted

  useEffect(() => {
    if (audio.volume === chosen?.volume && audio.muted === chosen.muted && !waiting.current) setChosen(null)
  }, [audio.volume, audio.muted])
  // Another tab: a level that was still waiting is sent. A board that left this phone gets nothing,
  // because any intent would take it back from the phone that has it now.
  useEffect(() => () => {
    const last = waiting.current
    if (last) {
      clearTimeout(last.timer)
      waiting.current = null
      if (canSend()) last.run()
    }
    clearTimeout(trust.current)
  }, [])

  const change = (action: string, part: Partial<Audio>, rest: number) => {
    const args = { ...waiting.current?.args, ...part }
    if (waiting.current) clearTimeout(waiting.current.timer)
    waiting.current = null
    clearTimeout(trust.current)
    setChosen({ volume, muted, ...part })
    const run = () => {
      waiting.current = null
      trust.current = setTimeout(() => setChosen(null), TRUST_MS)
      void send(action, 'audio.set', args)
    }
    if (rest > 0) waiting.current = { timer: setTimeout(run, rest), args, run }
    else run()
  }
  const step = (by: number) => {
    const next = Math.max(0, Math.min(MAX_SET_VOLUME, volume + by))
    // Louder on a silent board means it should be heard; quieter keeps it silent.
    change('volume', by > 0 && muted ? { volume: next, muted: false } : { volume: next }, REST_MS)
  }

  return (
    <section className="k-volume" aria-label={s.volumeTitle} data-reveal>
      <button role="switch" aria-checked={muted} aria-label={s.silent} className="k-volume__key k-volume__mute tp-press"
        onClick={() => change('mute', { muted: !muted }, 0)}>
        <Icon name={muted ? 'sessiz' : 'ses'} size={24} />
      </button>
      <output className="k-volume__value">{muted ? s.muted : s.volumeTitle} <strong>{s.volumeValue(volume)}</strong></output>
      <button className="k-volume__key tp-press" aria-label={s.volumeDown} disabled={volume <= 0}
        onClick={() => step(-STEP)}>−</button>
      <button className="k-volume__key tp-press" aria-label={s.volumeUp} disabled={volume >= MAX_SET_VOLUME && !muted}
        onClick={() => step(STEP)}>+</button>
    </section>
  )
}
