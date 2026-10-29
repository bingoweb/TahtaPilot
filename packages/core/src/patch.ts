import type { BoardState, PatchOp } from '@tahtapilot/protocol'

/** JSON-safe deep copy. BoardState is plain JSON by contract. */
export const clone = <T>(x: T): T => (x === undefined ? x : (JSON.parse(JSON.stringify(x)) as T))

// Every top-level field except `rev` is a patch unit; `overlays` is split per overlay.
function trackedPaths(prev: BoardState, next: BoardState): string[] {
  const keys = new Set([...Object.keys(prev), ...Object.keys(next)])
  keys.delete('rev')
  const paths: string[] = []
  for (const key of [...keys].sort()) {
    if (key === 'overlays') {
      const a = (prev as Record<string, unknown>).overlays as Record<string, unknown> | undefined
      const b = (next as Record<string, unknown>).overlays as Record<string, unknown> | undefined
      for (const k of [...new Set([...Object.keys(a ?? {}), ...Object.keys(b ?? {})])].sort()) paths.push(`/overlays/${k}`)
    } else paths.push(`/${key}`)
  }
  return paths
}

function get(obj: unknown, path: string): unknown {
  let cur: unknown = obj
  for (const key of path.slice(1).split('/')) {
    if (typeof cur !== 'object' || cur === null) return undefined
    cur = (cur as Record<string, unknown>)[key]
  }
  return cur
}

/** Structural diff of state fields, always using `replace`. */
export function diffState(prev: BoardState, next: BoardState): PatchOp[] {
  const ops: PatchOp[] = []
  for (const path of trackedPaths(prev, next)) {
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
