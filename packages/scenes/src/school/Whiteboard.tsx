import type { CSSProperties, ReactNode } from 'react'

const u = (n: number) => `calc(${n} * var(--tp-u))`
const MARKERS: [number, string][] = [[900, '#1E2328'], [1010, '#1D3F9E'], [1120, '#C8302A']]

/** The class white board with its aluminium frame and marker tray (docs/DESIGN.md §5, §7.4). */
export function Whiteboard({ children, unit = 'calc(100vh / 900)' }: { children?: ReactNode; unit?: string }) {
  const root = { position: 'relative', width: '100%', height: '100%', overflow: 'hidden', '--tp-u': unit } as CSSProperties
  return (
    <div className="tp-board" style={root}>
      <span className="tp-board__smudge" aria-hidden="true" style={{ left: u(180), top: u(120), width: u(520), height: u(120) }} />
      <span className="tp-board__smudge" aria-hidden="true" style={{ left: u(900), top: u(600), width: u(460), height: u(110) }} />
      <svg className="tp-board__scribble" viewBox="0 0 300 80" aria-hidden="true">
        <path d="M6 50 C 40 10, 70 70, 100 30 S 160 60, 190 24 S 250 66, 294 30" fill="none" stroke="#1E2328" strokeWidth={8} strokeLinecap="round" />
      </svg>
      {children}
      <div className="tp-board__tray" aria-hidden="true" />
      {MARKERS.map(([left, cap]) => (
        <div className="tp-board__marker" aria-hidden="true" key={left} style={{ left: u(left) }}><span style={{ background: cap }} /></div>
      ))}
      <div className="tp-board__eraser" aria-hidden="true" />
    </div>
  )
}
