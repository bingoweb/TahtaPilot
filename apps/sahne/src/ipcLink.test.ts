import { describe, expect, it } from 'vitest'
import type { BoardState } from '@tahtapilot/protocol'
import { SHELL_VERSION, decisionFrame, forgetDevicesFrame, helloFrame, inviteRequestFrame, outFrame, parseBoardState, parseInbound, persistFrame, releaseFrame, shouldRestartShell } from './ipcLink.ts'

const saved: BoardState = {
  rev: 7,
  scene: { kind: 'attention', message: 'Bana bakın' },
  overlays: { timer: { status: 'running', durationMs: 60_000, endsAt: 1_900_000_000_000 } },
  controller: { name: 'Öğretmen', since: '2026-10-29T08:00:00Z' },
  approval: { pairingId: 'Qm9hcmRQYWlyaW5nMDAwMQ', deviceName: 'Ayşe' },
  incoming: null,
}
const intent = { v: 1, kind: 'intent', id: 'abcdefghijklmnop', baseRev: 0, type: 'scene.idle', args: {} }

describe('ipcLink', () => {
  it('accepts optional screen overlays without admitting unknown keys or malformed scenes', () => {
    for (const screen of [null, { mode: 'blank' }, { mode: 'freeze', scene: saved.scene }]) {
      const snapshot = { ...saved, overlays: { ...saved.overlays, screen } }
      expect(parseBoardState(snapshot)).toEqual(snapshot)
    }
    for (const overlays of [
      { ...saved.overlays, unknown: null },
      { ...saved.overlays, screen: { mode: 'blank', scene: saved.scene } },
      { ...saved.overlays, screen: { mode: 'freeze', scene: { kind: 'idle', extra: true } } },
    ]) expect(parseBoardState({ ...saved, overlays })).toBeNull()
  })

  it('accepts only the exact stage self-test notification', () => {
    expect(parseInbound('{"t":"selftest-stage"}')).toEqual({ t: 'selftest-stage' })
    expect(parseInbound('{"t":"selftest-stage","extra":true}')).toBeNull()
  })

  it('builds hello, out and persist frames', () => {
    expect(helloFrame()).toBe('{"t":"hello","shellVersion":"0.0.0-dev"}')
    expect(helloFrame({ width: 1920, height: 1080, devicePixelRatio: 1 }))
      .toBe('{"t":"hello","shellVersion":"0.0.0-dev","screen":"1920x1080@1"}')
    expect(helloFrame({ width: 1280, height: 720, devicePixelRatio: 1.5 }))
      .toBe('{"t":"hello","shellVersion":"0.0.0-dev","screen":"1920x1080@1.5"}')
    expect(helloFrame({ width: 0, height: 720, devicePixelRatio: 1 })).toBe('{"t":"hello","shellVersion":"0.0.0-dev"}')
    expect(outFrame({ v: 1, kind: 'ack', id: 'abcdefghijklmnop', ok: true, rev: 1 }))
      .toBe('{"t":"out","env":{"v":1,"kind":"ack","id":"abcdefghijklmnop","ok":true,"rev":1}}')
    expect(JSON.parse(persistFrame(saved))).toEqual({ t: 'persist', snapshot: saved })
    expect(decisionFrame('Qm9hcmRQYWlyaW5nMDAwMQ', false))
      .toBe('{"t":"decision","pairingId":"Qm9hcmRQYWlyaW5nMDAwMQ","accept":false}')
    expect(releaseFrame()).toBe('{"t":"release"}')
    expect(inviteRequestFrame()).toBe('{"t":"invite-request"}')
    expect(forgetDevicesFrame()).toBe('{"t":"forget-devices"}')
  })

  it('parses welcome with and without a valid snapshot', () => {
    expect(parseInbound(JSON.stringify({ t: 'welcome', version: '0.023', boardName: 'B', enrollment: 'registered', snapshot: saved })))
      .toEqual({ t: 'welcome', version: '0.023', enrollment: 'registered', snapshot: saved, paired: null, clockOffsetMs: null })
    expect(parseInbound('{"t":"welcome","version":"0.023","boardName":"B","enrollment":"unregistered"}'))
      .toEqual({ t: 'welcome', version: '0.023', enrollment: 'unregistered', snapshot: null, paired: null, clockOffsetMs: null })
    expect(parseInbound(JSON.stringify({ t: 'welcome', version: '0.023', enrollment: 'registered', snapshot: { ...saved, extra: 1 } })))
      .toEqual({ t: 'welcome', version: '0.023', enrollment: 'registered', snapshot: null, paired: null, clockOffsetMs: null })
    expect(parseInbound('{"t":"welcome","version":"0.023","enrollment":"registered","paired":true}'))
      .toEqual({ t: 'welcome', version: '0.023', enrollment: 'registered', snapshot: null, paired: true, clockOffsetMs: null })
    expect(parseInbound('{"t":"welcome","version":"0.023","enrollment":"unregistered","paired":false}'))
      .toEqual({ t: 'welcome', version: '0.023', enrollment: 'unregistered', snapshot: null, paired: false, clockOffsetMs: null })
    expect(parseInbound('{"t":"welcome","version":"0.023","enrollment":"unregistered","paired":"yes"}')).toBeNull()
    expect(parseInbound('{"t":"welcome","enrollment":"maybe"}')).toBeNull()
    expect(parseInbound('{"t":"welcome","version":23,"enrollment":"registered"}')).toBeNull()
  })

  it('parses clock frames and welcome offsets only as safe integers', () => {
    expect(parseInbound('{"t":"clock","clockOffsetMs":-1200}'))
      .toEqual({ t: 'clock', offsetMs: -1200 })
    expect(parseInbound('{"t":"clock","clockOffsetMs":0}'))
      .toEqual({ t: 'clock', offsetMs: 0 })
    for (const invalid of [
      '{"t":"clock","clockOffsetMs":1,"extra":true}',
      '{"t":"clock","clockOffsetMs":2.5}',
      '{"t":"clock","clockOffsetMs":"2"}',
      '{"t":"clock","clockOffsetMs":9007199254740992}',
      '{"t":"clock"}',
    ]) expect(parseInbound(invalid)).toBeNull()
    const welcome = { t: 'welcome', version: '0.023', enrollment: 'registered', clockOffsetMs: -2500 }
    expect(parseInbound(JSON.stringify(welcome)))
      .toEqual({ ...welcome, snapshot: null, paired: null })
    expect(parseInbound(JSON.stringify({ ...welcome, clockOffsetMs: 1.5 }))).toBeNull()
    expect(parseInbound(JSON.stringify({ ...welcome, clockOffsetMs: '2' }))).toBeNull()
  })

  it('parses invite and invite-error without allowing malformed frames', () => {
    const invite = { t: 'invite', url: 'http://localhost/e/Qm9hcmRQYWlyaW5nMDAwMQ', expiresAt: 1761900000 }
    expect(parseInbound(JSON.stringify(invite))).toEqual(invite)
    expect(parseInbound('{"t":"invite-error"}')).toEqual({ t: 'invite-error' })
    expect(parseInbound('{"t":"invite","url":123,"expiresAt":1761900000}')).toBeNull()
    expect(parseInbound('{"t":"invite","url":"http://localhost","expiresAt":"not-a-number"}')).toBeNull()
    expect(parseInbound('{"t":"invite-error","reason":"secret"}')).toBeNull()
  })

  it('parses forget-error with no extra fields', () => {
    expect(parseInbound('{"t":"forget-error"}')).toEqual({ t: 'forget-error' })
    expect(parseInbound('{"t":"forget-error","message":"unexpected"}')).toBeNull()
  })

  it('SHELL_VERSION falls back to a dev build without Vite define', () => {
    expect(SHELL_VERSION).toBe('0.0.0-dev')
  })

  it('restarts once when version differs, including during a scene', () => {
    const values = new Map<string, string>()
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, val: string) => { values.set(key, val) },
    }
    const visibleScene = saved.scene
    expect(visibleScene.kind).toBe('attention')
    expect(shouldRestartShell('0.023', '0.022', storage)).toBe(true)
    expect(values.get('tp.restartedFor')).toBe('0.023')
    expect(shouldRestartShell('0.023', '0.022', storage)).toBe(false)
    expect(shouldRestartShell('0.024', '0.022', storage)).toBe(true)
  })

  it('never restarts for dev builds and fails closed on inaccessible storage', () => {
    const storage = { getItem: () => null, setItem: () => {} }
    for (const daemon of ['dev', '0.0.0-dev', '', '0.23']) {
      expect(shouldRestartShell(daemon, '0.022', storage)).toBe(false)
    }
    expect(shouldRestartShell('0.023', '0.0.0-dev', storage)).toBe(false)
    expect(shouldRestartShell('0.023', '0.023', storage)).toBe(false)
    expect(shouldRestartShell('0.023', '0.022', {
      getItem: () => { throw new Error('storage blocked') },
      setItem: () => {},
    })).toBe(false)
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
  it('parseBoardState accepts content scene and incoming', () => {
    const content = { ...saved, scene: {
      kind: 'content', materialId: 'AAAAAAAAAAAAAAAAAAAAAA', media: 'pdf',
      page: 2, pageCount: 20, zoom: 1.5, playing: false,
    }, incoming: { materialId: 'BBBBBBBBBBBBBBBBBBBBBB', status: 'converting' } }
    expect(parseBoardState(content)).toEqual(content)
    const failed = { ...content, incoming: {
      materialId: 'BBBBBBBBBBBBBBBBBBBBBB', status: 'failed', reason: 'checksum',
    } }
    expect(parseBoardState(failed)).toEqual(failed)
    expect(parseBoardState({ ...content, incoming: null })).toEqual({ ...content, incoming: null })
  })
  it('parseBoardState rejects content with a bad materialId', () => {
    const scene = { kind: 'content', materialId: 'bad', media: 'pdf', page: 1, pageCount: 0, zoom: 1, playing: false }
    expect(parseBoardState({ ...saved, scene })).toBeNull()
    expect(parseBoardState({ ...saved, incoming: { materialId: 'bad', status: 'downloading' } })).toBeNull()
    expect(parseBoardState({ ...saved, incoming: { materialId: 'AAAAAAAAAAAAAAAAAAAAAA', status: 'failed' } })).toBeNull()
    expect(parseBoardState({ ...saved, incoming: { materialId: 'AAAAAAAAAAAAAAAAAAAAAA', status: 'downloading', reason: 'download' } })).toBeNull()
  })
})
