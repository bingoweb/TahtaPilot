export function clampFraction(fraction: number): number {
  if (!Number.isFinite(fraction)) return 0
  return Math.min(1, Math.max(0, fraction))
}

/** A wooden ruler with a marker sliding along it (docs/DESIGN.md §5, §7.7). */
export function Ruler({ fraction, marks, label }: { fraction: number; marks: number; label: string }) {
  const numbers = Array.from({ length: marks }, (_, i) => i + 1)
  return (
    <div className="tp-ruler" role="img" aria-label={label}>
      {numbers.map((k) => <span className="tp-ruler__mark" aria-hidden="true" key={k} style={{ left: `${(k * 100) / (marks + 1)}%` }}>{k}</span>)}
      <span className="tp-ruler__marker" aria-hidden="true" style={{ left: `${clampFraction(fraction) * 100}%` }} />
    </div>
  )
}
