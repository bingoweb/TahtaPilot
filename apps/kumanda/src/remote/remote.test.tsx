import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ComponentChildren } from 'preact'
import { renderToStaticMarkup } from 'preact-render-to-string'
import type { BoardStateV2, ProgramKind } from '@tahtapilot/protocol'
import { LAUNCHABLE_APPS, MAX_SET_VOLUME, PROGRAM_KINDS } from '@tahtapilot/protocol'
import { defaultTheme, strings } from '@tahtapilot/theme'
import type { BoardLink } from '../link/BoardLink.ts'
import { App, AwayScreen, awayFor, refusal } from '../App.tsx'
import { APP_GROUPS, appLabel, frontWindow, mediaClock, mediaReport, openPrograms, padFor, playedMs, secondsUntil } from './remote.ts'
import { RemotePad } from './RemotePad.tsx'
import { REST_MS, TRUST_MS, VolumeBar } from './VolumeBar.tsx'
import { TouchView } from './TouchView.tsx'
import { pointedAt } from './ScreenView.tsx'
import { DEAF_MS, STALE_MS } from './touch.ts'
import { WindowsTab } from './WindowsTab.tsx'
import { PowerCountdown, SystemTab } from './SystemTab.tsx'
import { Confirm, Sheet } from './ui.tsx'
import { DataQuestion, SendPanel } from '../send/Send.tsx'
import { elements, press, type Element } from '../testing/tree.ts'

// Components are called as functions here: effects do not run and local
// state starts at its initial value, or at the next value queued in `forced`.
// `sets` and `effects` keep what a component asked for.
const forced = vi.hoisted(() => ({ values: [] as unknown[], sets: [] as unknown[], effects: [] as (() => unknown)[] }))
vi.mock('preact/hooks', async (importOriginal) => {
  const original = await importOriginal<typeof import('preact/hooks')>()
  return {
    ...original,
    useState: <T,>(initial: T | (() => T)) => [
      forced.values.length > 0 ? forced.values.shift() : typeof initial === 'function' ? (initial as () => T)() : initial,
      (next: unknown) => { forced.sets.push(next) },
    ],
    useEffect: (effect: () => unknown) => { forced.effects.push(effect) },
    useRef: <T,>(current: T) => ({ current }),
  }
})
beforeEach(() => {
  forced.values = []
  forced.sets = []
  forced.effects = []
})
/** The confirm sheet in a tree. */
function confirmIn(tree: ComponentChildren) {
  return elements(tree).find((el) => el.type === Confirm)?.props as Parameters<typeof Confirm>[0] | undefined
}

function text(node: ComponentChildren): string {
  return renderToStaticMarkup(<>{node}</>).replaceAll(/<[^>]+>/g, ' ').replaceAll(/\s+/g, ' ')
}
function button(tree: ComponentChildren, label: string): Element | undefined {
  return elements(tree).find((el) => el.type === 'button' &&
    (el.props['aria-label'] === label || text(el.props.children).trim() === label))
}
const tap = (tree: ComponentChildren, label: string) => press(button(tree, label))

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
    const actions = (kind: ProgramKind) => {
      const pad = padFor(kind)
      return [pad.view, pad.more].map((keys) => keys.map((key) => key.action))
    }
    const zoom = ['fullscreen', 'zoomOut', 'zoomIn']
    expect(actions('pdf')).toEqual([zoom, ['first', 'last', 'zoomFit']])
    expect(actions('browser')).toEqual(actions('pdf'))
    expect(actions('slides')).toEqual([zoom, ['first', 'last']])
    expect(actions('image')).toEqual(actions('pdf'))
    expect(actions('document')).toEqual([['fullscreen', 'first', 'last'], []])
    expect(actions('sheet')).toEqual(actions('document'))
    expect(actions('media')).toEqual([['seekBack', 'seekForward', 'fullscreen'], []])
    expect(actions('other')).toEqual([zoom, []])
    for (const kind of PROGRAM_KINDS) {
      const pad = padFor(kind)
      expect(pad.step.map((key) => key.action)).toEqual(['prev', 'next'])
      for (const key of [...pad.step, ...pad.view, ...pad.more]) expect(key.label.length).toBeGreaterThan(0)
      expect(strings.kinds[kind]).toBeTruthy()
    }
    expect(padFor('slides').view[0]?.label).toBe(strings.remote.present)
    expect(padFor('slides', true).view[0]?.label).toBe(strings.remote.presentEnd)
    expect(padFor('pdf', true).view[0]?.label).toBe(strings.remote.fullscreen)
  })

  it('names programs, clocks and the launcher', () => {
    expect(appLabel('DesktopEditors')).toBe(strings.windowApps.desktopeditors)
    expect(appLabel('org.gnome.Calculator')).toBe(strings.apps['org.gnome.Calculator'])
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
    expect(refusal('invalid_state', 'screen.tap')).toBe(strings.touch.busy)
    expect(refusal('unknown_type', 'screen.tap')).toBe(strings.touch.notYet)
    expect(refusal('invalid_state', 'window.focus')).not.toBe(strings.remote.unsupported)
  })
})

describe('RemotePad', () => {
  it('shows the hint with nothing in front', () => {
    expect(text(RemotePad({ state: base, send: vi.fn(), confirmed: new Set() }))).toContain(strings.remote.nothing)
  })

  it('sends program.act for the front program and makes next the primary', async () => {
    const send = vi.fn(async () => true)
    const tree = RemotePad({ state: slides, send, confirmed: new Set() })
    expect(text(tree)).toContain(strings.remote.nowOpen(strings.kinds.slides))
    const next = button(tree, strings.remote.next.slides)
    expect(next?.props.className).toBe('tp-btn tp-press')
    press(next)
    expect(send).toHaveBeenLastCalledWith('next', 'program.act', { action: 'next' })
    tap(tree, strings.remote.present)
    expect(send).toHaveBeenLastCalledWith('fullscreen', 'program.act', { action: 'fullscreen' })
  })

  it('keeps the rarely used keys behind one key', () => {
    const send = vi.fn(async () => true)
    const closed = RemotePad({ state: slides, send, confirmed: new Set() })
    expect(button(closed, strings.remote.first)).toBeUndefined()
    expect(button(closed, strings.remote.more)?.props['aria-expanded']).toBe(false)
    forced.values = [null, true]
    const opened = RemotePad({ state: slides, send, confirmed: new Set() })
    tap(opened, strings.remote.first)
    expect(send).toHaveBeenLastCalledWith('first', 'program.act', { action: 'first' })
  })

  it('plays media and shows its position', () => {
    const send = vi.fn(async () => true)
    const media: BoardStateV2 = {
      ...slides,
      focus: { window: '2e00007', kind: 'media', fullscreen: false },
      media: { status: 'playing', positionMs: 30_000, lengthMs: 120_000 },
    }
    const tree = RemotePad({ state: media, send, confirmed: new Set() })
    expect(text(tree)).toContain(strings.remote.mediaTime('0:30', '2:00'))
    tap(tree, strings.remote.pause)
    expect(send).toHaveBeenLastCalledWith('toggle', 'program.act', { action: 'toggle' })
  })

  it('counts from the report, not from an unrelated change', () => {
    const film = { status: 'playing', positionMs: 30_000, lengthMs: 35_000 } as const
    const first = mediaReport({ report: '', at: 0 }, film, 100)
    expect(first.at).toBe(100)
    expect(mediaReport(first, { ...film }, 900)).toBe(first)
    expect(mediaReport(first, { ...film, positionMs: 34_000 }, 900).at).toBe(900)
    expect(mediaReport(first, null, 900).at).toBe(900)
  })

  it('lets the clock of a playing film run on between two reports', () => {
    const film = { status: 'playing', positionMs: 30_000, lengthMs: 35_000 } as const
    expect(playedMs(film, 4000)).toBe(34_000)
    expect(playedMs(film, 9000)).toBe(35_000)
    expect(playedMs(film, -50)).toBe(30_000)
    expect(playedMs({ ...film, status: 'paused' }, 4000)).toBe(30_000)
    // VLC tells no position at the very start.
    expect(playedMs({ status: 'playing', lengthMs: 35_000 }, 2000)).toBe(2000)
  })

  it('closes the window the question was about, and drops the question when another comes to the front', () => {
    const send = vi.fn(async () => true)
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
  it('lists the front program first, then the newest, minimized ones last', () => {
    const send = vi.fn(async () => true)
    const tree = WindowsTab({ state: slides, send, confirmed: new Set() })
    const rows = elements(tree).filter((el) => el.type === 'li')
    expect(rows.map((row) => row.key)).toEqual(['3a00004', '1c00002', '2e00007'])
    expect(openPrograms(base)).toEqual([])
    expect(rows[0]?.props.className).toBe('k-window is-front')
    expect(text(rows[2])).toContain(strings.windows.minimized)
    const celluloid = appLabel('Celluloid')
    tap(tree, strings.windows.focus(celluloid))
    expect(send).toHaveBeenLastCalledWith('focus-2e00007', 'window.focus', { id: '2e00007' })
    tap(tree, strings.windows.desktop)
    expect(send).toHaveBeenLastCalledWith('desktop', 'desktop.show')
    tap(tree, strings.apps['org.gnome.Calculator'])
    expect(send).toHaveBeenLastCalledWith('app-org.gnome.Calculator', 'app.launch', { app: 'org.gnome.Calculator' })
  })

  it('closes a window only after the question', () => {
    const send = vi.fn(async () => true)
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
  it('offers the lock, power and the lease', () => {
    const send = vi.fn(async () => true)
    const html = renderToStaticMarkup(<SystemTab state={base} pending={null} send={send} confirmed={new Set()} now={0} />)
    expect(html).toContain(strings.system.lock)
    expect(html).toContain(strings.system.leaseEnd)
    expect(html).not.toMatch(/<button[^>]* disabled/)
    expect(html).not.toContain(strings.system.notAllowed)
  })

  it('disables power when the board does not allow it', () => {
    const state = { ...base, power: { canPowerOff: false, canReboot: false, pending: null } }
    const html = renderToStaticMarkup(<SystemTab state={state} pending={null} send={vi.fn()} confirmed={new Set()} now={0} />)
    expect(html.match(/<button[^>]* disabled[ >]/g)?.length).toBeGreaterThanOrEqual(2)
    expect(html).toContain(strings.system.notAllowed)
  })

  it('switches off or restarts only after the question', () => {
    const send = vi.fn(async () => true)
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
    const send = vi.fn(async () => true)
    const pending = { action: 'off' as const, at: 25_000 }
    const tree = PowerCountdown({ pending, now: 1_000, send })
    expect(text(tree)).toContain(strings.system.pendingOff(24))
    tap(tree, strings.system.cancelPower)
    expect(send).toHaveBeenCalledWith('power-cancel', 'power.cancel')
  })
})

describe('VolumeBar', () => {
  beforeEach(() => { vi.useFakeTimers() })
  afterEach(() => { vi.useRealTimers() })
  const audio = { volume: 60, muted: false }
  const bar = (sound: typeof audio, send: Parameters<typeof VolumeBar>[0]['send'], canSend = () => true) =>
    VolumeBar({ audio: sound, send, canSend })

  it('sends a level within the limits, and mute at once', () => {
    const send = vi.fn(async () => true)
    tap(bar(audio, send), strings.system.volumeUp)
    expect(send).not.toHaveBeenCalled()
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: 70 })
    tap(bar({ volume: MAX_SET_VOLUME - 5, muted: false }, send), strings.system.volumeUp)
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: MAX_SET_VOLUME })
    tap(bar(audio, send), strings.system.silent)
    expect(send).toHaveBeenLastCalledWith('mute', 'audio.set', { muted: true })
  })

  it('counts from the chosen level while the board has not answered, in one intent', () => {
    const send = vi.fn(async () => true)
    // The board still says 60; the teacher has already tapped twice.
    forced.values = [{ volume: 80, muted: false }]
    const tree = bar(audio, send)
    expect(text(tree)).toContain(strings.system.volumeValue(80))
    tap(tree, strings.system.volumeUp)
    tap(tree, strings.system.volumeUp)
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenCalledTimes(1)
    expect(send).toHaveBeenCalledWith('volume', 'audio.set', { volume: 90 })
  })

  it('louder makes a silent board heard, quieter keeps it silent', () => {
    const send = vi.fn(async () => true)
    const tree = bar({ volume: 60, muted: true }, send)
    expect(text(tree)).toContain(`${strings.system.muted} ${strings.system.volumeValue(60)}`)
    tap(tree, strings.system.volumeDown)
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: 50 })
    tap(bar({ volume: 60, muted: true }, send), strings.system.volumeUp)
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenLastCalledWith('volume', 'audio.set', { volume: 70, muted: false })
  })

  it('mute follows what the phone shows and takes the waiting level with it', () => {
    const send = vi.fn(async () => true)
    // The board still says muted; the teacher has just made it louder.
    forced.values = [{ volume: 70, muted: false }]
    const tree = bar({ volume: 60, muted: true }, send)
    tap(tree, strings.system.volumeUp)
    tap(tree, strings.system.silent)
    vi.advanceTimersByTime(REST_MS)
    expect(send).toHaveBeenCalledTimes(1)
    expect(send).toHaveBeenCalledWith('mute', 'audio.set', { volume: 80, muted: true })
  })

  it('sends a waiting level when the page goes away, but not to a board that left this phone', () => {
    for (const listens of [true, false]) {
      const send = vi.fn(async () => true)
      forced.effects = []
      tap(bar(audio, send, () => listens), strings.system.volumeUp)
      ;(forced.effects.at(-1)?.() as () => void)()
      vi.advanceTimersByTime(REST_MS)
      expect(send).toHaveBeenCalledTimes(listens ? 1 : 0)
    }
  })

  it('goes back to what the board says when it reports the level or stays silent', () => {
    forced.values = [{ volume: 70, muted: false }]
    bar({ volume: 70, muted: false }, vi.fn(async () => true))
    forced.effects[0]?.()
    expect(forced.sets).toEqual([null])
    tap(bar(audio, vi.fn(async () => true)), strings.system.volumeUp)
    vi.advanceTimersByTime(REST_MS)
    expect(forced.sets.at(-1)).toEqual({ volume: 70, muted: false })
    vi.advanceTimersByTime(TRUST_MS)
    expect(forced.sets.at(-1)).toBeNull()
  })
})

describe('a board that cannot be managed', () => {
  it('says why and offers the way back only when the teacher can take it', () => {
    const back = vi.fn()
    const screen = (away: Parameters<typeof AwayScreen>[0]['away'], reason: Parameters<typeof AwayScreen>[0]['reason'] = null) =>
      AwayScreen({ away, reason, onReconnect: back })
    expect(text(screen('offline'))).toContain(strings.connection.offlineHint)
    expect(text(screen('board-off'))).toContain(strings.connection.boardWaitingHint)
    expect(button(screen('board-off'), strings.connection.reconnect)).toBeUndefined()
    expect(text(screen('standby', 'replaced'))).toContain(strings.connection.replaced)
    expect(text(screen('standby', 'released'))).toContain(strings.system.released)
    tap(screen('standby', 'ended'), strings.connection.reconnect)
    expect(back).toHaveBeenCalledOnce()
  })

  it('takes the place of the keys, and stays while the phone keeps trying', () => {
    expect(awayFor('offline', false, true)).toBeNull()
    expect(awayFor('offline', true, true)).toBe('offline')
    expect(awayFor('connecting', true, true)).toBe('offline')
    expect(awayFor('connecting', false, true)).toBeNull()
    expect(awayFor('connecting', false, false)).toBe('connecting')
    expect(awayFor('board-waiting', false, true)).toBe('board-off')
    expect(awayFor('standby', false, true)).toBe('standby')
    expect(awayFor('board-online', true, true)).toBeNull()
  })
})

describe('App tabs', () => {
  it('has three tabs with role and selection', () => {
    const link = { clockOffsetMs: () => 0 } as BoardLink
    const html = renderToStaticMarkup(<App link={link} theme={defaultTheme} />)
    expect(html).toMatch(/<nav[^>]*role="tablist"/)
    const tabs = html.match(/<button[^>]*role="tab"[^>]*>/g) ?? []
    expect(tabs).toHaveLength(3)
    for (const [index, name] of Object.values(strings.tabs).entries()) {
      expect(tabs[index]).toContain(`aria-label="${name}"`)
      expect(tabs[index]).toContain(`aria-selected="${index === 0}"`)
    }
  })
})

describe('App follows what the teacher does', () => {
  const app = (tab: string, status = 'board-online') => {
    const link = { clockOffsetMs: () => 0, send: vi.fn(async () => ({ ok: true })) } as unknown as BoardLink
    forced.values = [slides, status, 'Tahta', null, false, tab]
    return elements(App({ link, theme: defaultTheme }))
  }
  /** Where the last tab change leads from each tab. */
  const leads = () => {
    const change = forced.sets.findLast((set) => typeof set === 'function' && set('board') === 'board') as (tab: string) => string
    return ['windows', 'system'].map((tab) => change(tab))
  }

  it('goes to the keys of a program it opened, unless the teacher has moved on', async () => {
    const props = app('windows').find((el) => el.type === WindowsTab)?.props as unknown as Parameters<typeof WindowsTab>[0]
    await props.send('app', 'app.launch', { app: 'vlc' })
    expect(leads()).toEqual(['board', 'system'])
  })

  it('goes to the board when a file was sent, but never closes a question in the settings', () => {
    const props = app('windows').find((el) => el.type === SendPanel)?.props as unknown as Parameters<typeof SendPanel>[0]
    props.onActive('A'.repeat(22))
    expect(leads()).toEqual(['board', 'system'])
  })

  it('shows no keys while another phone has the board', () => {
    for (const tab of ['board', 'windows', 'system']) {
      const tree = app(tab, 'standby')
      expect(tree.some((el) => el.type === AwayScreen)).toBe(true)
      expect(tree.some((el) => el.type === RemotePad || el.type === WindowsTab || el.type === SystemTab)).toBe(false)
    }
  })
})

describe('Sheet', () => {
  it('closes with the back gesture and a tap outside; a question only takes an answer', () => {
    const here = {}
    const outside = { target: here, currentTarget: here }
    const dialog = (props: Parameters<typeof Sheet>[0]) => elements(Sheet(props))[0]?.props as unknown as {
      onClick: (event: unknown) => void
      onCancel: (event: unknown) => void
    }
    const onClose = vi.fn()
    dialog({ title: '?', onClose }).onClick({ target: {}, currentTarget: here })
    dialog({ title: '?', onClose, question: true }).onClick(outside)
    expect(onClose).not.toHaveBeenCalled()
    dialog({ title: '?', onClose }).onClick(outside)
    const preventDefault = vi.fn()
    dialog({ title: '?', onClose, question: true }).onCancel({ preventDefault })
    expect(preventDefault).toHaveBeenCalledOnce()
    expect(onClose).toHaveBeenCalledTimes(2)
  })

  it('asks about mobile data with a visible way out', () => {
    const onAnswer = vi.fn()
    const tree = DataQuestion({ mb: 40, onAnswer })
    expect(elements(tree)[0]?.props.question).toBe(true)
    tap(tree, strings.send.confirm)
    tap(tree, strings.send.cancel)
    expect(onAnswer.mock.calls).toEqual([[true], [false]])
  })
})

describe('the question before something that cannot be taken back', () => {
  it('opens with the focus on the button that gives it up', () => {
    const html = renderToStaticMarkup(<Confirm title="?" yes="Evet" no="Vazgeç" onYes={() => {}} onNo={() => {}} />)
    expect(html).toMatch(/<button[^>]* autofocus[^>]*>Vazgeç</)
    expect(html.match(/autofocus/g)).toHaveLength(1)
  })
})

describe('touching the board picture', () => {
  beforeEach(() => { vi.useFakeTimers() })
  afterEach(() => { vi.useRealTimers() })

  // The whole picture of 320 × 180 lies 20 pixels under the top of the stage.
  const size = { w: 320, h: 220 }
  const whole = { scale: 1, x: 0, y: 20 }
  const view = ({ age = 0, notice = null, old = null, answer = true, openFor = DEAF_MS }: {
    age?: number; notice?: string | null; old?: number | null; answer?: boolean; openFor?: number
  } = {}) => {
    const send = vi.fn(async () => answer)
    forced.values = [size, whole, null, old]
    const tree = TouchView({
      link: {} as BoardLink, state: slides, frame: { seq: 1, url: 'blob:x', at: Date.now() - age }, place: null, aspect: 16 / 9,
      send, confirmed: new Set<string>(), notice, onClose: () => {},
    })
    vi.advanceTimersByTime(openFor)
    const stage = elements(tree).find((el) => el.props.className === 'k-touch__stage')
    const touch = (clientX: number, clientY: number, mouseButton = 0) => {
      const event = {
        pointerId: 1, button: mouseButton, clientX, clientY,
        currentTarget: { getBoundingClientRect: () => ({ left: 0, top: 100 }), setPointerCapture: () => {} },
      }
      for (const handler of ['onPointerDown', 'onPointerUp']) (stage?.props[handler] as (event: unknown) => void)(event)
    }
    return { tree, send, touch }
  }

  it('clicks at the same place on the board', () => {
    const { send, touch } = view()
    touch(80, 100 + 20 + 90)
    expect(send).toHaveBeenCalledExactlyOnceWith('tap', 'screen.tap', { x: 2500, y: 5000 })
  })

  it('clicks nothing beside the picture or with another mouse button', () => {
    const { send, touch } = view()
    touch(80, 105)
    touch(80, 210, 2)
    expect(send).not.toHaveBeenCalled()
  })

  it('does not take the second tap of a double tap on the small picture', () => {
    const { send, touch } = view({ openFor: DEAF_MS - 1 })
    touch(80, 210)
    expect(send).not.toHaveBeenCalled()
  })

  it('renews an old picture instead of clicking what may be gone', async () => {
    const { send, touch } = view({ age: STALE_MS })
    touch(80, 210)
    expect(send).toHaveBeenCalledExactlyOnceWith('view', 'screen.view', { live: false })
    await vi.advanceTimersByTimeAsync(0)
    expect(forced.sets).toEqual([null, 1])
  })

  it('takes the message back when the board refuses to renew it', async () => {
    const { touch } = view({ age: STALE_MS, answer: false })
    touch(80, 210)
    await vi.advanceTimersByTimeAsync(0)
    expect(forced.sets).toEqual([null, 1, null])
  })

  it('says that the picture is renewed only when the new one is there', () => {
    expect(text(view({ old: 1 }).tree)).toContain(strings.touch.renewing)
    expect(text(view({ old: 0 }).tree)).toContain(strings.touch.renewed)
    expect(text(view().tree)).toContain(strings.touch.hint)
  })

  it('has the keys of the program in front and says what went wrong', () => {
    const { tree, send } = view({ notice: strings.touch.busy })
    expect(text(tree)).toContain(strings.touch.busy)
    expect(text(tree)).not.toContain(strings.touch.hint)
    tap(tree, strings.remote.next.slides)
    expect(send).toHaveBeenCalledExactlyOnceWith('next', 'program.act', { action: 'next' })
  })

  it('knows the place on the small picture, beside its dark edges too', () => {
    // 360 × 150: the picture is 267 wide and lies 47 from the left.
    const image = { naturalWidth: 960, naturalHeight: 540, getBoundingClientRect: () => ({ left: 10, top: 50, width: 360, height: 150 }) }
    const at = (clientX: number, clientY: number, detail = 1) =>
      pointedAt({ clientX, clientY, detail } as MouseEvent, image as unknown as HTMLImageElement)
    expect(at(190, 125)?.x).toBeCloseTo(.5)
    expect(at(190, 125)?.y).toBeCloseTo(.5)
    expect(at(12, 50)).toEqual({ x: 0, y: 0 })
    expect(at(0, 0, 0)).toBeNull()
  })
})
