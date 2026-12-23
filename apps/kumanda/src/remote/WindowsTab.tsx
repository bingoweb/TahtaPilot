import { useState } from 'preact/hooks'
import type { BoardStateV2, ProgramKind, WindowInfo } from '@tahtapilot/protocol'
import type { IconName } from '@tahtapilot/assets'
import { Icon } from '@tahtapilot/assets/preact'
import { strings } from '@tahtapilot/theme'
import { ActionIcon, Confirm, type Send } from './ui.tsx'
import { APP_GROUPS, APP_NAMES, appLabel, openPrograms } from './remote.ts'

export const KIND_ICONS: Record<ProgramKind, IconName> = {
  pdf: 'pdf', slides: 'tahta', document: 'dosya', sheet: 'dosya',
  image: 'gorsel', media: 'video', browser: 'dunya', other: 'pencere',
}

/** The programs open on the board (a tap brings one to the front) and the launcher. */
export function WindowsTab({ state, send, confirmed }: {
  state: BoardStateV2 | null
  send: Send
  confirmed: ReadonlySet<string>
}) {
  const [closing, setClosing] = useState<WindowInfo | null>(null)
  const windows = openPrograms(state)
  const front = state?.focus?.window ?? null
  return (
    <div className="k-page">
      <section className="k-card" data-reveal aria-label={strings.windows.title}>
        <h2 className="k-title">{strings.windows.title}</h2>
        {windows.length === 0 && <p className="k-hint k-card__text">{strings.windows.empty}</p>}
        <ul className="k-window-list">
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
                <button className="k-window__close tp-press" aria-label={`${name}: ${strings.windows.close}`}
                  onClick={() => setClosing(w)}><Icon name="kapat" size={20} /></button>
              </li>
            )
          })}
        </ul>
        {windows.length > 0 && (
          <button className="k-row tp-press" onClick={() => void send('desktop', 'desktop.show')}>
            <ActionIcon name="masaustu" done={confirmed.has('desktop')} />
            <span className="k-row__text"><strong>{strings.windows.desktop}</strong></span>
          </button>
        )}
      </section>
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
      <section className="k-card" data-reveal aria-label={strings.windows.launchTitle}>
        <h2 className="k-title">{strings.windows.launchTitle}</h2>
        {APP_GROUPS.map((group, index) => (
          <details key={group.key} className="k-launch" open={index === 0}>
            <summary>{strings.windows.groups[group.key]}<Icon name="sonraki" size={20} /></summary>
            <div className="k-launch__grid">
              {group.apps.map((app) => (
                <button key={app} className="k-launch__app tp-press" onClick={() => void send(`app-${app}`, 'app.launch', { app })}>
                  {APP_NAMES[app]}
                </button>
              ))}
            </div>
          </details>
        ))}
      </section>
    </div>
  )
}
