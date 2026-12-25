// The browser moves a scrolled page ahead of the program that draws it, so the words would run off their keys until
// the scene caught up. Here the wheel is taken over: a list moves in the very frame its scene is lit for.
// The page itself (`.y-body`) needs none of this: its ground lies inside it (sahne.ts).
interface Run { to: number, at: number }

/** Where a run that is at `at` and goes to `to` stands one frame later. */
export function nextStop(at: number, to: number): number {
  const next = at + Math.sign(to - at) * Math.ceil(Math.abs(to - at) * 0.3)
  return Math.abs(to - next) < 1 ? to : next
}

/** Pixels one turn of the wheel asks for. */
export function asked(e: Pick<WheelEvent, 'deltaY' | 'deltaMode'>, tall: number): number {
  return e.deltaY * (e.deltaMode === 1 ? 20 : e.deltaMode === 2 ? tall : 1)
}

function scrollerOf(from: Element, by: number): HTMLElement | undefined {
  for (let e: Element | null = from; e instanceof Element; e = e.parentElement) {
    if (!(e instanceof HTMLElement)) continue
    const room = e.scrollHeight - e.clientHeight
    if (room > 0 && /auto|scroll/.test(getComputedStyle(e).overflowY) && (by < 0 ? e.scrollTop > 0 : e.scrollTop < room - 0.5)) return e.matches('.y-body') ? undefined : e
    // What lies under an open dialog stays where it is.
    if (e instanceof HTMLDialogElement) return undefined
  }
  return undefined
}

type Box = Pick<HTMLElement, 'isConnected' | 'scrollTop'>
/** Moves everything that runs one frame on, or `at once` to its end; true when any moved in this frame or still has to. */
export function roll<B extends Box>(runs: Map<B, Run>, atOnce: boolean): boolean {
  let moved = false
  for (const [box, run] of runs) {
    // Moved by something else meanwhile (the bar, a key), or gone: that wins.
    if (!box.isConnected || Math.abs(box.scrollTop - run.at) > 2) { runs.delete(box); continue }
    const next = atOnce ? run.to : nextStop(run.at, run.to)
    box.scrollTop = next
    moved = true
    run.at = box.scrollTop
    // Come to rest, or stopped short: what scrolls has become shorter meanwhile.
    if (Math.abs(run.to - run.at) < 1 || Math.abs(next - run.at) > 1) runs.delete(box)
  }
  return moved || runs.size > 0
}

/** Takes the wheel over; the function it returns moves the pages one frame on and says whether any moved. */
export function wheel(ask: () => void): () => boolean {
  const runs = new Map<HTMLElement, Run>()
  const still = globalThis.matchMedia('(prefers-reduced-motion: reduce)')
  globalThis.addEventListener('wheel', (e) => {
    // Zooming, sideways turns and the terminal, which counts in lines of its own, and an open list stay as they are.
    if (e.defaultPrevented || !e.cancelable || e.ctrlKey || e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY) || !(e.target instanceof Element) || e.target.closest('.y-terminal__box, select:open')) return
    const box = scrollerOf(e.target, e.deltaY)
    if (!box) return
    e.preventDefault()
    const run = runs.get(box) ?? { to: box.scrollTop, at: box.scrollTop }
    run.to = Math.max(0, Math.round(Math.min(box.scrollHeight - box.clientHeight, run.to + asked(e, box.clientHeight))))
    runs.set(box, run)
    ask()
  }, { passive: false })
  return () => roll(runs, still.matches)
}
