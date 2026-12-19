import { strings } from '@tahtapilot/theme'

/**
 * The developer's signature (user 2026-11-01): the name writes itself once and a
 * thin navy line underlines it.
 * `width` is the signature width in CSS px.
 */
export function Credit({ width }: { width: number }) {
  return (
    <figure className="tp-credit" aria-label={strings.credit.developer} style={{ fontSize: `${Math.round(width * 0.15)}px` }}>
      <span className="tp-credit__sign" aria-hidden="true">
        <span className="tp-credit__name">{strings.credit.name}</span>
      </span>
      <svg className="tp-credit__swash" viewBox="0 0 200 14" preserveAspectRatio="none" aria-hidden="true">
        <path d="M3 10 C 38 3, 80 13, 118 7 S 168 3, 197 9" pathLength={1} fill="none" stroke="var(--tp-navy)"
          stroke-width={1.5} stroke-linecap="round" vector-effect="non-scaling-stroke" />
      </svg>
    </figure>
  )
}
