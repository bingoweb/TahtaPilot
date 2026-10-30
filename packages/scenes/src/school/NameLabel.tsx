export type NameLabelRow = { key: string; value: string }

/** The exercise-book name label: "ADI … / OKULU …" (docs/DESIGN.md §5). */
export function NameLabel({ rows }: { rows: NameLabelRow[] }) {
  return (
    <div className="tp-name-label">
      {rows.map((row, i) => (
        <div className="tp-name-label__row" key={i}>
          <span className="tp-name-label__key">{row.key}</span>
          <span className="tp-name-label__value">{row.value}</span>
        </div>
      ))}
    </div>
  )
}
