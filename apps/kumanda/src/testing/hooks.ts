/** What the hooks of a component keep that a test calls as a plain function:
    `index` goes back to 0 before every call, `values` is emptied before every test. */
export const hooks = { values: [] as unknown[], index: 0 }

function place(first: () => unknown): number {
  const index = hooks.index++
  if (!(index in hooks.values)) hooks.values[index] = first()
  return index
}

/** They stand in for those of `preact/hooks`. */
export const faked = {
  useState<T>(initial: T | (() => T)) {
    const index = place(() => typeof initial === 'function' ? (initial as () => T)() : initial)
    const set = (next: T | ((current: T) => T)) => {
      hooks.values[index] = typeof next === 'function'
        ? (next as (current: T) => T)(hooks.values[index] as T) : next
    }
    return [hooks.values[index] as T, set] as const
  },
  useRef<T>(current: T) {
    return hooks.values[place(() => ({ current }))] as { current: T }
  },
}
