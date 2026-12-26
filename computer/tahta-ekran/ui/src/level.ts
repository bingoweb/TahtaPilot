// What a slider sends while it moves, and what it shows once it rests.

type Way = {
  /** What the board had when this began. */
  had: number
  /** False when the board refused it. */
  send: (level: number) => Promise<boolean>
  /** What the board has now; undefined when it does not say. */
  read: () => Promise<number | null | undefined>
  show: (level: number) => void
}

/** The last place is what the board gets, however fast it moves; then the board's own value is shown, not the wish. */
export function slide(): { move: (level: number, way: Way) => Promise<void>; busy: () => boolean } {
  let next: number | null = null
  let busy = false
  return {
    busy: () => busy,
    move: async (level, { had, send, read, show }) => {
      show(level)
      next = level
      if (busy) return
      busy = true
      while (next !== null) {
        const now: number = next
        next = null
        if (!(await send(now))) {
          next = null
          show(had)
        }
      }
      busy = false
      const has = await read()
      if (!busy && has != null) show(has)
    },
  }
}
