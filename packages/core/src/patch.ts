import type { BoardState, PatchOp } from '@tahtapilot/protocol'

/** JSON-safe deep copy. BoardState is plain JSON by contract. */
export const clone = <T>(x: T): T => (x === undefined ? x : (JSON.parse(JSON.stringify(x)) as T))

// Patch granularity: these subtrees are replaced whole when they change.
// Extend this list when BoardState gains a top-level field (Faz 2: /scene stays whole).
const TRACKED = ['/scene', '/overlays/timer', '/controller'] as const

function get(obj: unknown, path: string): unknown {
  let cur: unknown = obj
  for (const key of path.slice(1).split('/')) {
    if (typeof cur !== 'object' || cur === null) return undefined
    cur = (cur as Record<string, unknown>)[key]
  }
  return cur
}

/** Structural diff limited to TRACKED paths, always using `replace`. */
export function diffState(prev: BoardState, next: BoardState): PatchOp[] {
  const ops: PatchOp[] = []
  for (const path of TRACKED) {
    const a = get(prev, path)
    const b = get(next, path)
    if (JSON.stringify(a) !== JSON.stringify(b)) ops.push({ op: 'replace', path, value: clone(b) })
  }
  return ops
}

/** Apply a patch to a state (used by receivers, e.g. apps/kumanda). Returns a new object. */
export function applyPatch(state: BoardState, ops: readonly PatchOp[], rev: number): BoardState {
  const next = clone(state) as unknown as Record<string, unknown>
  for (const op of ops) {
    const keys = op.path.slice(1).split('/')
    const last = keys.pop()
    if (last === undefined) continue
    let parent: Record<string, unknown> = next
    for (const k of keys) {
      const child = parent[k]
      if (typeof child !== 'object' || child === null) {
        parent[k] = {}
      }
      parent = parent[k] as Record<string, unknown>
    }
    if (op.op === 'remove') delete parent[last]
    else parent[last] = clone(op.value)
  }
  next.rev = rev
  return next as unknown as BoardState
}
