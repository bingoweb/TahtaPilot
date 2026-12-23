import type { ComponentChildren } from 'preact'
import { useEffect, useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { appLabel, frontWindow, mediaClock, padFor, playedMs, type Media, type PadKey } from './remote.ts'

/** Runs on between the board's reports, which come every ten seconds. */
function Progress({ media, length, toldAt }: { media: Media; length: number; toldAt: number }) {
  const [, tick] = useState(0)
  const playing = media.status === 'playing'
  useEffect(() => {
    if (!playing) return
    const timer = setInterval(() => tick((n) => n + 1), 1000)
    return () => clearInterval(timer)
  }, [playing])
  const at = playedMs(media, Date.now() - toldAt)
  const time = strings.remote.mediaTime(mediaClock(at), mediaClock(length))
  return (
    <div className="k-pad__progress">
      <div role="progressbar" aria-label={strings.content.progressLabel}
        aria-valuemin={0} aria-valuemax={length} aria-valuenow={at} aria-valuetext={time}>
        <div style={{ width: `${(at / length) * 100}%` }} />
      </div>
      <span>{time}</span>
    </div>
  )
}

/** The remote control for whatever program is in front on the board. */
export function RemotePad({ state, mediaAt = Date.now(), send, confirmed, children }: {
  state: BoardStateV2 | null
  /** When the board told `state.media` (this phone's clock). */
  mediaAt?: number
  send: Send
  confirmed: ReadonlySet<string>
  /** What can be done when no program is in front. */
  children?: ComponentChildren
}) {
  // The window the question is about: if another program comes to the front, the question goes away.
  const [closing, setClosing] = useState<string | null>(null)
  const [more, setMore] = useState(false)
  const front = frontWindow(state)
  if (!front) {
    return (
      <section className="k-pad k-pad--empty" aria-label={strings.remote.nothing} data-reveal>
        <p className="k-pad__title">{strings.remote.nothing}</p>
        <p className="k-hint">{strings.remote.nothingHint}</p>
        {children}
      </section>
    )
  }
  const pad = padFor(front.kind, front.fullscreen)
  const kind = strings.kinds[front.kind]
  const media = front.kind === 'media' ? state?.media ?? null : null
  const playing = media?.status === 'playing'
  const act = (key: string) => () => void send(key, 'program.act', { action: key })
  const small = (key: PadKey) => (
    <button key={key.action} className="k-pad__key tp-press" onClick={act(key.action)}
      aria-pressed={key.action === 'fullscreen' && front.kind !== 'slides' ? front.fullscreen : undefined}>
      <ActionIcon name={key.icon} done={confirmed.has(key.action)} />
      <span>{key.label}</span>
    </button>
  )
  const skip = (key: PadKey) => (
    <button key={key.action} className="tp-btn tp-btn--quiet tp-press" aria-label={key.label} onClick={act(key.action)}>
      <ActionIcon name={key.icon} done={confirmed.has(key.action)} size={28} />
    </button>
  )
  return (
    <section className="k-pad" aria-label={strings.remote.nowOpen(kind)}>
      <header className="k-pad__head" data-reveal>
        <span className="k-sr">{strings.remote.nowOpen(kind)}</span>
        <h2 className="k-pad__kind" aria-hidden="true">{kind}</h2>
        {front.app && <span className="k-pad__app">{appLabel(front.app)}</span>}
        <button className="k-pad__close tp-press" aria-label={strings.remote.close} onClick={() => setClosing(front.window)}>
          <Icon name="kapat" size={18} />{strings.windows.close}
        </button>
      </header>
      {front.kind === 'media' ? (
        <div className="k-pad__media" data-reveal>
          <div className="k-pad__transport">
            {pad.step.slice(0, 1).map(skip)}
            <button className="tp-btn tp-press k-pad__play" onClick={act('toggle')}>
              <ActionIcon name={playing ? 'duraklat' : 'devam'} done={confirmed.has('toggle')} size={28} />
              {playing ? strings.remote.pause : strings.remote.play}
            </button>
            {pad.step.slice(1).map(skip)}
          </div>
          {media?.lengthMs !== undefined && media.lengthMs > 0 && <Progress media={media} length={media.lengthMs} toldAt={mediaAt} />}
        </div>
      ) : (
        <div className="k-pad__step" data-reveal>
          {pad.step.map((key, index) => (
            <button key={key.action} className={index === 1 ? 'tp-btn tp-press' : 'tp-btn tp-btn--quiet tp-press'} onClick={act(key.action)}>
              {index === 0 && <ActionIcon name={key.icon} done={confirmed.has(key.action)} />}
              <span>{key.label}</span>
              {index === 1 && <ActionIcon name={key.icon} done={confirmed.has(key.action)} />}
            </button>
          ))}
        </div>
      )}
      <div className={pad.more.length > 0 ? 'k-pad__view k-pad__view--four' : 'k-pad__view'} data-reveal>
        {pad.view.map(small)}
        {pad.more.length > 0 && (
          <button className="k-pad__key k-pad__more tp-press" aria-expanded={more} onClick={() => setMore(!more)}>
            <Icon name="yukari" size={24} />
            <span>{more ? strings.remote.less : strings.remote.more}</span>
          </button>
        )}
      </div>
      {more && pad.more.length > 0 && <div className="k-pad__view">{pad.more.map(small)}</div>}
      {closing === front.window && (
        <Confirm title={strings.remote.closeConfirm} body={strings.remote.closeBody} yes={strings.remote.closeYes} no={strings.remote.cancel}
          onYes={() => {
            setClosing(null)
            void send('close', 'window.close', { id: front.window })
          }}
          onNo={() => setClosing(null)} />
      )}
    </section>
  )
}
