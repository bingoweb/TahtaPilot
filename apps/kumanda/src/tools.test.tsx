import { describe, expect, it, vi } from 'vitest'
import { isValidElement, type ReactElement, type ReactNode } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import type { BoardState } from '@tahtapilot/protocol'
import { defaultTheme, strings } from '@tahtapilot/theme'
import type { BoardLink } from './link/BoardLink.ts'
import { App, ToolsTab } from './App.tsx'

type Element = ReactElement<{ children?: ReactNode; [key: string]: unknown }>
function elements(node: ReactNode): Element[] {
  if (Array.isArray(node)) return node.flatMap(elements)
  if (!isValidElement(node)) return []
  const element = node as Element
  return [element, ...elements(element.props.children)]
}

const idle: BoardState = {
  rev: 0, scene: { kind: 'idle' }, overlays: { timer: null },
  controller: null, approval: null, incoming: null,
}
const attention: BoardState = {
  ...idle, scene: { kind: 'attention', message: defaultTheme.attentionMessage },
}
const send = vi.fn(async () => {})
function tools(state: BoardState | null, now = 1_000_000) {
  return ToolsTab({
    state, theme: defaultTheme, now, confirmed: new Set(), send,
    installPrompt: null, onInstallUsed: vi.fn(),
  })
}
function buttons(tree: ReactNode, className: string) {
  return elements(tree).filter((element) =>
    element.type === 'button' && element.props.className === className)
}
function attentionSwitch(tree: ReactNode) {
  return buttons(tree, 'k-switch tp-press')[0]
}

describe('Tools tab', () => {
  it('sends blank and freeze, with the active button changing to show', () => {
    send.mockClear()
    const click = (state: BoardState, label: string) => {
      const button = elements(tools(state)).find((el) => el.type === 'button' && el.props.className === 'k-screen-btn tp-press'
        && elements(el.props.children).some((child) => child.type === 'span' && child.props.children === label))
      expect(button).toBeDefined()
      ;(button?.props.onClick as () => void)()
    }
    click(idle, 'Karart')
    expect(send).toHaveBeenLastCalledWith('screen-blank', 'screen.blank')
    click(idle, 'Dondur')
    expect(send).toHaveBeenLastCalledWith('screen-freeze', 'screen.freeze')
    for (const screen of [{ mode: 'blank' }, { mode: 'freeze', scene: { kind: 'idle' } }] as const) {
      const tree = tools({ ...idle, overlays: { ...idle.overlays, screen } })
      expect(buttons(tree, 'k-screen-btn tp-press').map((b) => b.props['aria-pressed'])).toEqual([screen.mode === 'blank', screen.mode === 'freeze'])
      click({ ...idle, overlays: { ...idle.overlays, screen } }, 'Ekranı aç')
      expect(send).toHaveBeenLastCalledWith('screen-show', 'screen.show')
    }
  })

  it('switch reflects attention scene', () => {
    const off = tools(idle)
    expect(attentionSwitch(off)?.props).toMatchObject({
      role: 'switch', 'aria-checked': false,
    })
    expect(elements(off).some((element) =>
      element.props.children === strings.tools.attentionHint)).toBe(true)
    const on = tools(attention)
    expect(attentionSwitch(on)?.props['aria-checked']).toBe(true)
    expect(elements(on).some((element) =>
      element.props.children === strings.tools.attentionOn(defaultTheme.attentionMessage))).toBe(true)
    expect(elements(on).some((element) => element.props.className === 'k-switch__track')).toBe(true)
    expect(elements(on).some((element) => element.props.className === 'k-switch__knob')).toBe(true)
  })

  it('switch sends show then hide', () => {
    send.mockClear()
    const off = attentionSwitch(tools(idle))
    ;(off?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('attention', 'attention.show')
    expect(attentionSwitch(tools(idle))?.props['aria-checked']).toBe(false)
    const on = attentionSwitch(tools(attention))
    ;(on?.props.onClick as () => void)()
    expect(send).toHaveBeenLastCalledWith('lesson', 'attention.hide')
  })

  it('minute row starts 1 3 5 10', () => {
    send.mockClear()
    const minutes = buttons(tools(idle), 'k-minute tp-press')
    expect(minutes.map((element) => element.props.children)).toEqual(
      [1, 3, 5, 10].map((minute) => strings.tools.minutes(minute)))
    expect(minutes.map((element) => element.props['aria-label'])).toEqual(
      [1, 3, 5, 10].map((minute) => strings.tools.timerQuick(minute)))
    for (const element of minutes) (element.props.onClick as () => void)()
    expect(send.mock.calls).toEqual([
      ['timer-1', 'timer.start', { durationMs: 60_000 }],
      ['timer-3', 'timer.start', { durationMs: 180_000 }],
      ['timer-5', 'timer.start', { durationMs: 300_000 }],
      ['timer-10', 'timer.start', { durationMs: 600_000 }],
    ])
  })

  it('running timer line shows m:ss', () => {
    send.mockClear()
    const running: BoardState = {
      ...idle, overlays: { timer: { status: 'running', durationMs: 300_000, endsAt: 1_062_000 } },
    }
    const tree = tools(running)
    expect(elements(tree).some((element) =>
      element.props.children === strings.tools.timerRunning('1:02'))).toBe(true)
    const pause = elements(tree).find((element) =>
      element.type === 'button' && element.props.children instanceof Array &&
      element.props.children.includes(strings.tools.timerPause))
    ;(pause?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('pause', 'timer.pause')
    const paused: BoardState = {
      ...idle, overlays: { timer: { status: 'paused', durationMs: 300_000, remainingMs: 62_000 } },
    }
    const pausedTree = tools(paused)
    const resume = elements(pausedTree).find((element) =>
      element.type === 'button' && element.props.children instanceof Array &&
      element.props.children.includes(strings.tools.timerResume))
    ;(resume?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('resume', 'timer.resume')
    const addMinute = elements(tree).find((element) =>
      element.type === 'button' && element.props.children instanceof Array &&
      element.props.children.includes(strings.tools.timerAddMinute))
    ;(addMinute?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('add-minute', 'timer.adjust', { deltaMs: 60_000 })
    const close = elements(tree).find((element) =>
      element.type === 'button' && element.props.children instanceof Array &&
      element.props.children.includes(strings.tools.timerClear))
    ;(close?.props.onClick as () => void)()
    expect(send).toHaveBeenCalledWith('clear', 'timer.clear')
  })

  it('tabs expose role and selection', () => {
    const link = { clockOffsetMs: () => 0 } as BoardLink
    const html = renderToStaticMarkup(<App link={link} theme={defaultTheme} />)
    expect(html).toMatch(/<nav[^>]*role="tablist"/)
    const tabs = html.match(/<button[^>]*role="tab"[^>]*>/g) ?? []
    expect(tabs).toHaveLength(3)
    for (const [index, name] of Object.values(strings.tabs).entries()) {
      expect(tabs[index]).toContain('aria-label="' + name + '"')
      expect(tabs[index]).toContain('aria-selected="' + (index === 0) + '"')
    }
  })
})
