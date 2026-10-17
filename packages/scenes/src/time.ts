import type { TimerState } from '@tahtapilot/protocol'

/** Remaining milliseconds of a timer at `now` (board-clock epoch ms). */
export function remainingMs(timer: TimerState, now: number): number {
  switch (timer.status) {
    case 'running':
      return Math.max(0, timer.endsAt - now)
    case 'paused':
      return timer.remainingMs
    case 'done':
      return 0
  }
}

/** "4:05", "12:00", "1:02:03". Rounds up so "0:00" only shows when finished. */
export function formatClock(ms: number): string {
  const total = Math.ceil(ms / 1000)
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  const ss = String(s).padStart(2, '0')
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`
}
