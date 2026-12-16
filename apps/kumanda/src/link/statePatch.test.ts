import { describe, expect, it } from 'vitest'
import type { BoardStateV2 } from '@tahtapilot/protocol'
import { applyPatchV2, checkedSnapshot, patchedState } from './statePatch.ts'
import { MAX_FRAME_BYTES, parseFrame } from './frames.ts'

const state: BoardStateV2 = {
  model: 2, rev: 1, controller: null, incoming: null, open: null, focus: null, windows: [],
  media: null, audio: null, screen: null,
  power: { canPowerOff: false, canReboot: false, pending: null },
}

function frame(seq: bigint, body: number[]): ArrayBuffer {
  const data = new ArrayBuffer(8 + body.length)
  new DataView(data).setBigUint64(0, seq)
  new Uint8Array(data, 8).set(body)
  return data
}

describe('state patches', () => {
  it('applies a patch without touching the original', () => {
    const next = applyPatchV2(state, [{ op: 'replace', path: '/audio', value: { volume: 5, muted: true } }], 2)
    expect(next).toMatchObject({ audio: { volume: 5, muted: true } })
    expect(state.audio).toBeNull()
  })

  it('refuses paths through the prototype', () => {
    for (const path of ['/__proto__/x', '/constructor/prototype/x', '/power/__proto__']) {
      expect(applyPatchV2(state, [{ op: 'add', path, value: 1 }], 2)).toBeNull()
    }
    expect(({} as Record<string, unknown>).x).toBeUndefined()
  })

  it('keeps only valid model-2 states at the expected rev', () => {
    expect(checkedSnapshot(state, 1)).toEqual(state)
    expect(checkedSnapshot(state, 2)).toBeNull()
    expect(checkedSnapshot({ ...state, model: 1 }, 1)).toBeNull()
    expect(patchedState(state, [], 2)?.rev).toBe(2)
    expect(patchedState(state, [{ op: 'replace', path: '/audio', value: { volume: 999, muted: false } }], 1)).toBeNull()
  })
})

describe('screen frames', () => {
  it('reads the sequence and keeps only JPEGs', () => {
    expect(parseFrame(frame(7n, [0xff, 0xd8, 0xff, 0xdb]))?.seq).toBe(7)
    expect(parseFrame(frame(7n, [0xff, 0xd8, 0xff, 0xdb]))?.jpeg.byteLength).toBe(4)
    expect(parseFrame(frame(7n, [0x89, 0x50, 0x4e, 0x47]))).toBeNull()
    expect(parseFrame(frame(0n, [0xff, 0xd8, 0xff, 0xdb]))).toBeNull()
    expect(parseFrame(frame(2n ** 60n, [0xff, 0xd8, 0xff, 0xdb]))).toBeNull()
    expect(parseFrame(new ArrayBuffer(10))).toBeNull()
    expect(parseFrame(frame(1n, [0xff, 0xd8, 0xff, ...new Array<number>(MAX_FRAME_BYTES).fill(0)]))).toBeNull()
  })
})
