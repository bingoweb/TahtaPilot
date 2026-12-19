import { beforeEach, describe, expect, it, vi } from 'vitest'
import { isValidElement, type VNode, type ComponentChildren } from 'preact'
import { renderToStaticMarkup } from 'preact-render-to-string'
import type { BoardStateV2, ProgramKind } from '@tahtapilot/protocol'
import { LAUNCHABLE_APPS, MAX_SET_VOLUME, PROGRAM_KINDS } from '@tahtapilot/protocol'
import { defaultTheme, strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { App, refusal } from '../App.tsx'
import { APP_GROUPS, appLabel, frontWindow, mediaClock, padFor, secondsUntil } from './remote.ts'
import { RemotePad } from './RemotePad.tsx'
import { WindowsTab } from './WindowsTab.tsx'
import { PowerCountdown, SystemTab } from './SystemTab.tsx'
import { Confirm } from './ui.tsx'

// Components are called as functions here: effects do not run and local
// state starts at its initial value, or at the next value queued in `forced`.
const forced = vi.hoisted(() => ({ values: [] as unknown[] }))
vi.mock('preact/hooks', async (importOriginal) => {
  const original = await importOriginal<typeof import('preact/hooks')>()
  return {
    ...original,
    useState: <T,>(initial: T | (() => T)) => [
      forced.values.length > 0 ? forced.values.shift() : typeof initial === 'function' ? (initial as () => T)() : initial,
      () => {},
    ],
    useEffect: () => {},
    useRef: <T,>(current: T) => ({ current }),
  }
})
beforeEach(() => { forced.values = [] })
/** The confirm sheet in a tree. */
function confirmIn(tree: ComponentChildren) {
  return elements(tree).find((el) => el.type === Confirm)?.props as Parameters<typeof Confirm>[0] | undefined
}

type Element = VNode<{ children?: ComponentChildren; [key: string]: unknown }>
/** Walks the tree, calling function components (no hooks after the top) so their output is visible. */
function elements(node: ComponentChildren): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}
function text(node: ComponentChildren): string {
  return renderToStaticMarkup(<>{node}</>).replaceAll(/<[^>]+>/g, ' ').replaceAll(/\s+/g, ' ')
}
function button(tree: ComponentChildren, label: string): Element | undefined {
  return elements(tree).find((el) => el.type === 'button' &&
    (el.props['aria-label'] === label || text(el.props.children).trim() === label))
}

const base: BoardStateV2 = {
  model: 2, rev: 3, controller: null, incoming: null, open: null, focus: null, windows: [],
  media: null, audio: { volume: 60, muted: false }, screen: null,
  power: { canPowerOff: true, canReboot: true, pending: null },
}
const slides: BoardStateV2 = {
  ...base,
  focus: { window: '3a00004', kind: 'slides', fullscreen: false },
  windows: [
    { id: '1c00002', kind: 'browser', app: 'Google-chrome', minimized: false },
    { id: '3a00004', kind: 'slides', app: 'DesktopEditors', minimized: false },
    { id: '2e00007', kind: 'media', app: 'Celluloid', minimized: true },
  ],
}

describe('remote pad map', () => {
  it('offers only what the agent does for each kind', () => {
    const actions = (kind: ProgramKind) => padFor(kind).view.map((key) => key.action)
    expect(actions('pdf')).toEqual(['first', 'last', 'zoomOut', 'zoomFit', 'zoomIn', 'fullscreen'])
    expect(actions('browser')).toEqual(actions('pdf'))
    expect(actions('slides')).toEqual(['first', 'last', 'zoomOut', 'zoomIn', 'fullscreen'])
    expect(actions('document')).toEqual(['first', 'last', 'fullscreen'])
    expect(actions('sheet')).toEqual(['first', 'last', 'fullscreen'])
    expect(actions('media')).toEqual(['seekBack', 'seekForward', 'fullscreen'])
    expect(actions('other')).toEqual(['zoomOut', 'zoomIn', 'fullscreen'])
    for (const kind of PROGRAM_KINDS) {
      const pad = padFor(kind)
      expect(pad.step.map((key) => key.action)).toEqual(['prev', 'next'])
      for (const key of [...pad.step, ...pad.view]) expect(key.label.length).toBeGreaterThan(0)
      expect(strings.kinds[kind]).toBeTruthy()
    }
    expect(padFor('slides').view.at(-1)?.label).toBe(strings.remote.present)
  })

  it('names programs, clocks and the launcher', () => {
    expect(appLabel('DesktopEditors')).toBe(strings.windowApps.desktopeditors)
    expect(appLabel('Bilinmeyen')).toBe('Bilinmeyen')
    expect(mediaClock(62_500)).toBe('1:02')
    expect(mediaClock(3_725_000)).toBe('1:02:05')
    expect(mediaClock(-5)).toBe('0:00')
    expect(secondsUntil(10_400, 10_000)).toBe(1)
    expect(secondsUntil(9_000, 10_000)).toBe(0)
    const grouped = APP_GROUPS.flatMap((group) => group.apps)
    expect(new Set(grouped).size).toBe(grouped.length)
    expect(grouped.toSorted()).toEqual(LAUNCHABLE_APPS.toSorted())
    expect(frontWindow(slides)?.app).toBe('DesktopEditors')
    expect(frontWindow(base)).toBeNull()
  })

  it('explains a refused intent by what was asked', () => {
    expect(refusal('invalid_state', 'app.launch')).toBe(strings.windows.notInstalled)
    expect(refusal('invalid_state', 'program.act')).toBe(strings.remote.unsupported)
    expect(refusal('invalid_state', 'power.off')).toBe(strings.system.powerBusy)
    expect(refusal('invalid_state', 'power.reboot')).toBe(strings.system.powerBusy)
    expect(refusal('invalid_state', 'window.focus')).not.toBe(strings.remote.unsupported)
  })
})

describe('RemotePad', () => {
  it('shows the hint with nothing in front', () => {
    expect(text(RemotePad({ state: base, send: vi.fn(), confirmed: new Set() }))).toContain(strings.remote.nothing)
  })

  it('sends program.act for the front program and makes next the primary', async () => {
    const send = vi.fn(async () => {})
    const tree = RemotePad({ state: slides, send, confirmed: new Set() })
    expect(text(tree)).toContain(strings.remote.nowOpen(strings.kinds.slides))
    const next = button(tree, strings.remote.next.slides)
    expect(next?.props.className).toBe('tp-btn tp-press')
    ;(next?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('next', 'program.act', { action: 'next' })
    ;(button(tree, strings.remote.present)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('fullscreen', 'program.act', { action: 'fullscreen' })
  })

  it('plays media and shows its position', () => {
    const send = vi.fn(async () => {})
    const media: BoardStateV2 = {
      ...slides,
      focus: { window: '2e00007', kind: 'media', fullscreen: false },
      media: { status: 'playing', positionMs: 30_000, lengthMs: 120_000 },
    }
    const tree = RemotePad({ state: media, send, confirmed: new Set() })
    expect(text(tree)).toContain(strings.remote.mediaTime('0:30', '2:00'))
    ;(button(tree, strings.remote.pause)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('toggle', 'program.act', { action: 'toggle' })
  })

  it('closes the window the question was about, and drops the question when another comes to the front', () => {
    const send = vi.fn(async () => {})
    forced.values = ['3a00004']
    const asked = confirmIn(RemotePad({ state: slides, send, confirmed: new Set() }))
    expect(asked?.title).toBe(strings.remote.closeConfirm)
    asked?.onYes()
    expect(send).toHaveBeenCalledWith('close', 'window.close', { id: '3a00004' })
    forced.values = ['1c00002']
    expect(confirmIn(RemotePad({ state: slides, send, confirmed: new Set() }))).toBeUndefined()
  })
})

describe('WindowsTab', () => {
  it('lists the newest window first and marks the front one', () => {
    const send = vi.fn(async () => {})
    const tree = WindowsTab({ state: slides, send, confirmed: new Set() })
    const rows = elements(tree).filter((el) => el.type === 'li')
    expect(rows.map((row) => row.key)).toEqual(['2e00007', '3a00004', '1c00002'])
    expect(rows[1]?.props.className).toBe('k-window is-front')
    expect(text(rows[0])).toContain(strings.windows.minimized)
    const celluloid = appLabel('Celluloid')
    ;(button(tree, strings.windows.focus(celluloid))?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('focus-2e00007', 'window.focus', { id: '2e00007' })
    ;(button(tree, strings.windows.desktop)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('desktop', 'desktop.show')
    ;(button(tree, strings.apps['org.gnome.Calculator'])?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('app-org.gnome.Calculator', 'app.launch', { app: 'org.gnome.Calculator' })
  })

  it('closes a window only after the question', () => {
    const send = vi.fn(async () => {})
    const chrome = slides.windows[0]
    forced.values = [chrome]
    const tree = WindowsTab({ state: slides, send, confirmed: new Set() })
    const asked = confirmIn(tree)
    expect(asked?.title).toBe(strings.windows.closeConfirm(appLabel('Google-chrome')))
    expect(send).not.toHaveBeenCalled()
    asked?.onYes()
    expect(send).toHaveBeenCalledWith('close-1c00002', 'window.close', { id: '1c00002' })
  })
})

describe('SystemTab', () => {
  it('sets volume, mute, lock and the lease', () => {
    const send = vi.fn(async () => {})
    const html = renderToStaticMarkup(<SystemTab state={base} pending={null} send={send} confirmed={new Set()} now={0} />)
    expect(html).toContain(strings.system.volumeValue(60))
    expect(html).toContain('role="switch"')
    expect(html).toContain('aria-checked="false"')
    expect(html).toContain(strings.system.lock)
    expect(html).toContain(strings.system.leaseEnd)
    expect(html).not.toContain(strings.system.notAllowed)
  })

  it('disables power when the board does not allow it', () => {
    const state = { ...base, power: { canPowerOff: false, canReboot: false, pending: null } }
    const html = renderToStaticMarkup(<SystemTab state={state} pending={null} send={vi.fn()} confirmed={new Set()} now={0} />)
    expect(html.match(/<button[^>]* disabled[ >]/g)?.length).toBeGreaterThanOrEqual(2)
    expect(html).toContain(strings.system.notAllowed)
  })

  it('sends volume within the limit and mute', () => {
    const send = vi.fn(async () => {})
    const tree = SystemTab({ state: base, pending: null, send, confirmed: new Set(), now: 0 })
    ;(button(tree, strings.system.volumeUp)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: 70 })
    ;(button(tree, strings.system.volumeDown)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: 50 })
    const loud = SystemTab({ state: { ...base, audio: { volume: MAX_SET_VOLUME - 5, muted: false } }, pending: null, send, confirmed: new Set(), now: 0 })
    ;(button(loud, strings.system.volumeUp)?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: MAX_SET_VOLUME })
    const mute = elements(tree).find((el) => el.props.role === 'switch')
    ;(mute?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('mute', 'audio.set', { muted: true })
  })

  it('switches off or restarts only after the question', () => {
    const send = vi.fn(async () => {})
    for (const [asking, type] of [['off', 'power.off'], ['reboot', 'power.reboot']] as const) {
      forced.values = [asking]
      const asked = confirmIn(SystemTab({ state: base, pending: null, send, confirmed: new Set(), now: 0 }))
      expect(asked?.body).toBe(strings.system.confirmBody)
      asked?.onYes()
      expect(send).toHaveBeenLastCalledWith(asking, type)
    }
    // A running countdown replaces the question.
    forced.values = ['off']
    const tree = SystemTab({ state: base, pending: { action: 'off', at: 9_000 }, send, confirmed: new Set(), now: 0 })
    expect(confirmIn(tree)).toBeUndefined()
  })

  it('counts down a pending power-off and cancels it', () => {
    const send = vi.fn(async () => {})
    const pending = { action: 'off' as const, at: 25_000 }
    const tree = PowerCountdown({ pending, now: 1_000, send })
    expect(text(tree)).toContain(strings.system.pendingOff(24))
    ;(button(tree, strings.system.cancelPower)?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('power-cancel', 'power.cancel')
  })
})

describe('App tabs', () => {
  it('has four tabs with role and selection', () => {
    const link = { clockOffsetMs: () => 0 } as BoardLink
    const html = renderToStaticMarkup(<App link={link} theme={defaultTheme} />)
    expect(html).toMatch(/<nav[^>]*role="tablist"/)
    const tabs = html.match(/<button[^>]*role="tab"[^>]*>/g) ?? []
    expect(tabs).toHaveLength(4)
    for (const [index, name] of Object.values(strings.tabs).entries()) {
      expect(tabs[index]).toContain(`aria-label="${name}"`)
      expect(tabs[index]).toContain(`aria-selected="${index === 0}"`)
    }
  })
})

describe('the question before something that cannot be taken back', () => {
  it('opens with the focus on the button that gives it up', () => {
    const html = renderToStaticMarkup(<Confirm title="?" yes="Evet" no="Vazgeç" onYes={() => {}} onNo={() => {}} />)
    expect(html).toMatch(/<button[^>]* autofocus[^>]*>Vazgeç</)
    expect(html.match(/autofocus/g)).toHaveLength(1)
  })
})
