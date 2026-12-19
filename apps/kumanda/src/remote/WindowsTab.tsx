import { useState } from 'preact/hooks'
import type { BoardStateV2, ProgramKind, WindowInfo } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { APP_GROUPS, APP_NAMES, appLabel } from './remote.ts'

export const KIND_ICONS: Record<ProgramKind, IconName> = {
  pdf: 'pdf', slides: 'tahta', document: 'pencere', sheet: 'pencere',
  image: 'gorsel', media: 'video', browser: 'baglanti', other: 'pencere',
}

/** The board's windows (newest first) and the fixed program launcher. */
export function WindowsTab({ state, send, confirmed }: {
  state: BoardStateV2 | null
  send: Send
  confirmed: ReadonlySet<string>
}) {
  const [closing, setClosing] = useState<WindowInfo | null>(null)
  const windows = (state?.windows ?? []).toReversed()
  const front = state?.focus?.window ?? null
  return (
    <div className="k-windows">
      <h2 className="k-title">{strings.windows.title}</h2>
      {windows.length === 0 && <p className="k-pad__hint">{strings.windows.empty}</p>}
      <ul className="k-window-list" data-reveal>
        {windows.map((w) => {
          const name = appLabel(w.app)
          return (
            <li key={w.id} className={w.id === front ? 'k-window is-front' : 'k-window'}>
              <button className="k-window__main tp-press" aria-label={strings.windows.focus(name)}
                onClick={() => void send(`focus-${w.id}`, 'window.focus', { id: w.id })}>
                <ActionIcon name={KIND_ICONS[w.kind]} done={confirmed.has(`focus-${w.id}`)} />
                <span className="k-window__text">
                  <strong>{name}</strong>
                  <span>
                    {strings.kinds[w.kind]}
                    {w.id === front && <em className="k-window__front"> · {strings.windows.front}</em>}
                    {w.minimized && <> · {strings.windows.minimized}</>}
                  </span>
                </span>
              </button>
              {!w.minimized && (
                <button className="k-window__btn tp-press" onClick={() => void send(`min-${w.id}`, 'window.minimize', { id: w.id })}>
                  {strings.windows.minimize}
                </button>
              )}
              <button className="k-window__btn k-window__btn--close tp-press" aria-label={`${name}: ${strings.windows.close}`}
                onClick={() => setClosing(w)}><Icon name="kapat" size={20} /></button>
            </li>
          )
        })}
      </ul>
      {closing && (
        <Confirm title={strings.windows.closeConfirm(appLabel(closing.app))} body={strings.remote.closeBody}
          yes={strings.windows.closeYes} no={strings.windows.cancel}
          onYes={() => {
            const w = closing
            setClosing(null)
            void send(`close-${w.id}`, 'window.close', { id: w.id })
          }}
          onNo={() => setClosing(null)} />
      )}
      <button data-reveal className="tp-btn tp-btn--quiet tp-press k-windows__desktop"
        onClick={() => void send('desktop', 'desktop.show')}>
        <ActionIcon name="masaustu" done={confirmed.has('desktop')} />{strings.windows.desktop}
      </button>
      <h2 className="k-title">{strings.windows.launchTitle}</h2>
      {APP_GROUPS.map((group) => (
        <section key={group.key} className="k-launch" data-reveal aria-label={strings.windows.groups[group.key]}>
          <h3>{strings.windows.groups[group.key]}</h3>
          <div className="k-launch__grid">
            {group.apps.map((app) => (
              <button key={app} className="k-launch__app tp-press" onClick={() => void send(`app-${app}`, 'app.launch', { app })}>
                <ActionIcon name="pencere" done={confirmed.has(`app-${app}`)} size={20} />
                {APP_NAMES[app]}
              </button>
            ))}
          </div>
        </section>
      ))}
    </div>
  )
}
