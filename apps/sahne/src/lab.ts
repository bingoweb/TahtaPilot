// Invisible developer laboratory hooks for the stage and handle webviews.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { WindowLabel } from './bridge.ts'

export const LAB_TARGETS = [
  'handle.open', 'handle.attention', 'handle.timer', 'handle.qr', 'handle.forget',
  'handle.close', 'approval.accept', 'approval.reject', 'qr.close',
  'content.close', 'confirm.yes', 'confirm.no', 'handle.screen-show',
] as const

type LabLevel = 'error' | 'warn'
type ConsoleFrame = { level: LabLevel; msg: string }
type LabOutcome = { ok: true } | { ok: false; error: 'bad_target' | 'not_found' }

export function labTargetOwner(target: string): WindowLabel {
  return target.startsWith('handle.') || target.startsWith('confirm.') ? 'handle' : 'stage'
}

export function pressLabTarget(target: string, doc: Document = document): LabOutcome {
  if (!(LAB_TARGETS as readonly string[]).includes(target)) return { ok: false, error: 'bad_target' }
  for (const element of doc.querySelectorAll<HTMLElement>(`[data-lab="${target}"]`)) {
    if (!element.isConnected) continue
    if (element.offsetParent === null && (typeof getComputedStyle !== 'function' || getComputedStyle(element).position !== 'fixed')) continue
    element.click()
    return { ok: true }
  }
  return { ok: false, error: 'not_found' }
}

export function createConsoleForwarder(
  send: (frame: ConsoleFrame) => void,
  now: () => number = Date.now,
): (level: LabLevel, msg: string) => void {
  let start = now()
  let sent = 0
  return (level, msg) => {
    const at = now()
    if (at < start || at - start >= 1000) {
      start = at
      sent = 0
    }
    if (sent >= 20) return
    sent++
    send({ level, msg: msg.slice(0, 500) })
  }
}

function firstStackLine(value: unknown): string {
  if (value instanceof Error) {
    const line = value.stack?.split('\n')[1]?.trim()
    return [value.message, line].filter(Boolean).join(' ')
  }
  if (typeof value === 'string') return value
  try { return JSON.stringify(value) ?? String(value) }
  catch { return String(value) }
}

function argsText(args: unknown[]): string {
  return args.map(firstStackLine).join(' ')
}

type PressEvent = { id: string; target: string }
type ReloadEvent = { id: string }

export async function installLabBindings(role: WindowLabel): Promise<() => void> {
  const forward = createConsoleForwarder((frame) => {
    void invoke('lab_console', frame).catch(() => {})
  })
  const rawError = console.error
  const rawWarn = console.warn
  console.error = (...args: unknown[]) => {
    rawError.apply(console, args)
    forward('error', argsText(args))
  }
  console.warn = (...args: unknown[]) => {
    rawWarn.apply(console, args)
    forward('warn', argsText(args))
  }
  const onError = (event: ErrorEvent) => forward('error', argsText([event.error ?? event.message]))
  const onReject = (event: PromiseRejectionEvent) => forward('error', argsText([event.reason]))
  window.addEventListener('error', onError)
  window.addEventListener('unhandledrejection', onReject)

  let unpress: (() => void) | undefined
  let unreload: (() => void) | undefined
  const cleanup = () => {
    unpress?.()
    unreload?.()
    console.error = rawError
    console.warn = rawWarn
    window.removeEventListener('error', onError)
    window.removeEventListener('unhandledrejection', onReject)
    window.removeEventListener('beforeunload', cleanup)
  }
  window.addEventListener('beforeunload', cleanup)
  try {
    unpress = await listen<PressEvent>('lab-press', (event) => {
      const { id, target } = event.payload
      if (typeof id !== 'string' || typeof target !== 'string') return
      if (labTargetOwner(target) !== role) return
      const outcome = pressLabTarget(target)
      void invoke('lab_result', { id, ok: outcome.ok, error: outcome.ok ? null : outcome.error }).catch(() => {})
    })
    unreload = await listen<ReloadEvent>('lab-reload', (event) => {
      if (role !== 'stage') return
      const { id } = event.payload
      if (typeof id !== 'string') return
      void invoke('lab_result', { id, ok: true, error: null }).then(() => location.reload()).catch(() => {})
    })
  } catch {
    cleanup()
  }
  return cleanup
}
