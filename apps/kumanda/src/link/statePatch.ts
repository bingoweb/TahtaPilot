import { checkStateV2, type BoardStateV2, type PatchOp } from '@tahtapilot/protocol'

const UNSAFE = new Set(['__proto__', 'constructor', 'prototype'])

/**
 * Applies a state patch to a copy (PROTOCOL §5). The result is checked with
 * checkStateV2 by the caller before anything is shown (5.3). A path through
 * `__proto__`, `constructor` or `prototype` is refused (null): it could reach
 * a shared prototype.
 */
export function applyPatchV2(state: BoardStateV2, ops: readonly PatchOp[], rev: number): unknown {
  const next = structuredClone(state) as unknown as Record<string, unknown>
  for (const op of ops) {
    const keys = op.path.slice(1).split('/')
    if (keys.some((key) => UNSAFE.has(key))) return null
    const last = keys.pop()
    if (last === undefined) continue
    let parent: Record<string, unknown> = next
    for (const key of keys) {
      const child = parent[key]
      if (typeof child !== 'object' || child === null || Array.isArray(child)) parent[key] = {}
      parent = parent[key] as Record<string, unknown>
    }
    if (op.op === 'remove') delete parent[last]
    else parent[last] = structuredClone(op.value)
  }
  next.rev = rev
  return next
}

/** A snapshot or patched state the phone may show: checked, never trusted. */
export function checkedSnapshot(raw: unknown, rev: number): BoardStateV2 | null {
  const result = checkStateV2(raw)
  return result.ok && result.value.rev === rev ? result.value : null
}

export function patchedState(state: BoardStateV2, patch: readonly PatchOp[], rev: number): BoardStateV2 | null {
  const result = checkStateV2(applyPatchV2(state, patch, rev))
  return result.ok ? result.value : null
}
