import { invoke, isTauri } from '@tauri-apps/api/core'
import { emitTo, listen } from '@tauri-apps/api/event'
import { record } from './fieldModel.ts'

export const nativeField = isTauri()
export const FIELD_REQUEST = 'tp://field-request'
export const FIELD_RESULT = 'tp://field-result'
export const FIELD_HANDLE = 'tp://field-handle'
export const FIELD_HANDLE_RESULT = 'tp://field-handle-result'
export const FIELD_OPEN = 'tp://field-open'
export type FieldRequest = { id: string; kind: 'pdf' | 'touch' | 'through' | 'cancel' }
export const validRequest = (value: unknown): value is FieldRequest => record(value) && typeof value.id === 'string' && ['pdf', 'touch', 'through', 'cancel'].includes(String(value.kind))

export async function nativeProbe(task: 'system' | 'network'): Promise<Record<string, unknown>> {
  if (!nativeField) throw new Error('native_required')
  const raw: unknown = await invoke('run_field_probe', { task })
  if (typeof raw !== 'string') throw new Error('invalid_helper_output')
  const data: unknown = JSON.parse(raw)
  if (!record(data) || !['passed', 'warning', 'blocked', 'failed'].includes(String(data.state))) throw new Error('invalid_helper_output')
  return data
}

export async function stageProbe(kind: 'pdf' | 'touch' | 'through'): Promise<unknown> {
  const id = crypto.randomUUID()
  return new Promise((resolve, reject) => {
    let unlisten: (() => void) | undefined
    const timer = setTimeout(() => { unlisten?.(); void emitTo('stage', FIELD_REQUEST, { id, kind: 'cancel' }); reject(new Error('stage_timeout')) }, 120_000)
    void listen<unknown>(FIELD_RESULT, (event) => {
      if (!record(event.payload) || event.payload.id !== id) return
      clearTimeout(timer)
      unlisten?.()
      resolve(event.payload.data)
    }).then((un) => {
      unlisten = un
      return emitTo('stage', FIELD_REQUEST, { id, kind })
    }).catch((error: unknown) => { clearTimeout(timer); unlisten?.(); reject(error) })
  })
}

export async function handleProbe(): Promise<unknown> {
  const id = crypto.randomUUID()
  return new Promise((resolve, reject) => {
    let unlisten: (() => void) | undefined
    let openedAt = 0
    const timer = setTimeout(() => { unlisten?.(); reject(new Error('handle_timeout')) }, 9000)
    void listen<unknown>(FIELD_HANDLE_RESULT, (event) => {
      if (!record(event.payload) || event.payload.id !== id) return
      if (event.payload.open === true) { openedAt ||= performance.now(); return }
      if (!openedAt) return
      clearTimeout(timer)
      unlisten?.()
      const elapsedMs = performance.now() - openedAt
      void invoke('field_window_snapshot').then((snapshot) => resolve({ elapsedMs, passed: elapsedMs >= 4500 && elapsedMs < 7000, snapshot }), reject)
    }).then((un) => { unlisten = un; return emitTo('handle', FIELD_HANDLE, { id }) }).catch((error: unknown) => { clearTimeout(timer); unlisten?.(); reject(error) })
  })
}
