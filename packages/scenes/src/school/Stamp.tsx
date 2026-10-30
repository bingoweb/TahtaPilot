/** The teacher's approval stamp (docs/DESIGN.md §5, §7.2 D). */
export function Stamp({ text, date }: { text: string; date: string }) {
  return (
    <div className="tp-stamp tp-stamp-in">
      <span className="tp-stamp__stars" aria-hidden="true">★ ★ ★</span>
      <span className="tp-stamp__text">{text}</span>
      <span className="tp-stamp__date">{date}</span>
    </div>
  )
}
