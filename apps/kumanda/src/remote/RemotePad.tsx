import { useState } from 'preact/hooks'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { appLabel, frontWindow, mediaClock, padFor } from './remote.ts'

/** The remote control for whatever program is in front on the board. */
export function RemotePad({ state, send, confirmed }: {
  state: BoardStateV2 | null
  send: Send
  confirmed: ReadonlySet<string>
}) {
  // The window the question is about: if another program comes to the front, the question goes away.
  const [closing, setClosing] = useState<string | null>(null)
  const front = frontWindow(state)
  if (!front) {
    return (
      <section className="k-pad k-pad--empty" aria-label={strings.remote.nothing} data-reveal>
        <p className="k-pad__title">{strings.remote.nothing}</p>
        <p className="k-pad__hint">{strings.remote.nothingHint}</p>
      </section>
    )
  }
  const pad = padFor(front.kind)
  const kind = strings.kinds[front.kind]
  const media = front.kind === 'media' ? state?.media ?? null : null
  const playing = media?.status === 'playing'
  const act = (key: string) => () => void send(key, 'program.act', { action: key })
  return (
    <section className="k-pad" aria-label={strings.remote.nowOpen(kind)}>
      <header className="k-pad__head" data-reveal>
        <span className="k-sr">{strings.remote.nowOpen(kind)}</span>
        <span className="k-kicker" aria-hidden="true">{strings.remote.front}</span>
        <h2 className="k-pad__kind" aria-hidden="true">{kind}</h2>
        {front.app && <span className="k-pad__app">{appLabel(front.app)}</span>}
      </header>
      {front.kind === 'media' && (
        <div className="k-pad__media" data-reveal>
          <button className="tp-btn tp-press k-pad__play" onClick={act('toggle')}>
            <ActionIcon name={playing ? 'duraklat' : 'devam'} done={confirmed.has('toggle')} size={28} />
            {playing ? strings.remote.pause : strings.remote.play}
          </button>
          {media?.lengthMs !== undefined && media.lengthMs > 0 && (
            <div className="k-pad__progress">
              <div role="progressbar" aria-label={strings.content.progressLabel}
                aria-valuemin={0} aria-valuemax={media.lengthMs} aria-valuenow={media.positionMs ?? 0}
                aria-valuetext={strings.remote.mediaTime(mediaClock(media.positionMs ?? 0), mediaClock(media.lengthMs))}>
                <div style={{ width: `${Math.min(100, ((media.positionMs ?? 0) / media.lengthMs) * 100)}%` }} />
              </div>
              <span>{strings.remote.mediaTime(mediaClock(media.positionMs ?? 0), mediaClock(media.lengthMs))}</span>
            </div>
          )}
        </div>
      )}
      <div className="k-pad__step" data-reveal>
        {pad.step.map((key, index) => (
          <button key={key.action} className={index === 1 && front.kind !== 'media' ? 'tp-btn tp-press' : 'tp-btn tp-btn--quiet tp-press'}
            onClick={act(key.action)}>
            {index === 0 && <ActionIcon name={key.icon} done={confirmed.has(key.action)} size={28} />}
            <span>{key.label}</span>
            {index === 1 && <ActionIcon name={key.icon} done={confirmed.has(key.action)} size={28} />}
          </button>
        ))}
      </div>
      <div className="k-pad__view" data-reveal>
        {pad.view.map((key) => (
          <button key={key.action} className="k-pad__key tp-press" onClick={act(key.action)}
            aria-pressed={key.action === 'fullscreen' ? front.fullscreen : undefined}>
            <ActionIcon name={key.icon} done={confirmed.has(key.action)} />
            <span>{key.label}</span>
          </button>
        ))}
      </div>
      {closing === front.window ? (
        <Confirm title={strings.remote.closeConfirm} body={strings.remote.closeBody} yes={strings.remote.closeYes} no={strings.remote.cancel}
          onYes={() => {
            setClosing(null)
            void send('close', 'window.close', { id: front.window })
          }}
          onNo={() => setClosing(null)} />
      ) : (
        <button className="tp-btn tp-btn--danger tp-press k-pad__close" onClick={() => setClosing(front.window)}>{strings.remote.close}</button>
      )}
    </section>
  )
}
