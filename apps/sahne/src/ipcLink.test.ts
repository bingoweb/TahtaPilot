import { describe, expect, it } from 'vitest'
import type { BoardState } from '@tahtapilot/protocol'
import { decisionFrame, helloFrame, outFrame, parseBoardState, parseInbound, persistFrame, releaseFrame } from './ipcLink.ts'

const saved: BoardState = {
  rev: 7,
  scene: { kind: 'attention', message: 'Bana bakın' },
  overlays: { timer: { status: 'running', durationMs: 60_000, endsAt: 1_900_000_000_000 } },
  controller: { name: 'Öğretmen', since: '2026-10-29T08:00:00Z' },
  approval: { pairingId: 'Qm9hcmRQYWlyaW5nMDAwMQ', deviceName: 'Ayşe' },
}
const intent = { v: 1, kind: 'intent', id: 'abcdefghijklmnop', baseRev: 0, type: 'scene.idle', args: {} }

describe('ipcLink', () => {
  it('builds hello, out and persist frames', () => {
    expect(helloFrame()).toBe('{"t":"hello","shellVersion":"0.0.0"}')
    expect(outFrame({ v: 1, kind: 'ack', id: 'abcdefghijklmnop', ok: true, rev: 1 }))
      .toBe('{"t":"out","env":{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":true,"rev":1}}')
    expect(JSON.parse(persistFrame(saved))).toEqual({ t: 'persist', snapshot: saved })
    expect(decisionFrame('Qm9hcmRQYWlyaW5nMDAwMQ', false))
      .toBe('{"t":"decision","pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","accept":false}')
    expect(releaseFrame()).toBe('{"t":"release"}')
  })

  it('parses welcome with and without a valid snapshot', () => {
    expect(parseInbound(JSON.stringify({ t: 'welcome', boardName: 'B', enrollment: 'registered', snapshot: saved })))
      .toEqual({ t: 'welcome', enrollment: 'registered', snapshot: saved })
    expect(parseInbound('{"t":"welcome","boardName":"B","enrollment":"unregistered"}'))
      .toEqual({ t: 'welcome', enrollment: 'unregistered', snapshot: null })
    expect(parseInbound(JSON.stringify({ t: 'welcome', enrollment: 'registered', snapshot: { ...saved, extra: 1 } })))
      .toEqual({ t: 'welcome', enrollment: 'registered', snapshot: null })
    expect(parseInbound('{"t":"welcome","enrollment":"maybe"}')).toBeNull()
  })

  it('parses intents only from controller or system', () => {
    expect(parseInbound('{"t":"sync"}')).toEqual({ t: 'sync' })
    expect(parseInbound('{"t":"sync","x":1}')).toBeNull()
    expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'controller', env: intent })))
      .toEqual({ t: 'intent', origin: 'controller', env: intent })
    expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'board', env: intent }))).toBeNull()
    expect(parseInbound(JSON.stringify({ t: 'intent', origin: 'system', env: { ...intent, kind: 'ack' } }))).toBeNull()
    expect(parseInbound('not json')).toBeNull()
    expect(parseInbound('{"t":"other"}')).toBeNull()
  })

  it('rejects malformed snapshots', () => {
    expect(parseBoardState(saved)).toEqual(saved)
    for (const bad of [
      { ...saved, rev: -1 },
      { ...saved, scene: { kind: 'attention', message: '' } },
      { ...saved, scene: { kind: 'other' } },
      { ...saved, overlays: { timer: { status: 'running', durationMs: 999, endsAt: 1 } } },
      { ...saved, overlays: {} },
      { ...saved, controller: { name: 'x', since: 'not a date' } },
      { rev: saved.rev, scene: saved.scene, overlays: saved.overlays, controller: saved.controller },
      { ...saved, approval: { pairingId: 'short', deviceName: 'Ayşe' } },
      { rev: 1, scene: { kind: 'idle' }, overlays: { timer: null } },
      [],
    ]) expect(parseBoardState(bad)).toBeNull()
  })
})
