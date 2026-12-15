import { strings } from '@tahtapilot/theme'
import { MarkerLine } from './school/MarkerLine.tsx'

/**
 * The developer's signature (user 2026-11-01, replaces the GIF): the name writes
 * itself in blue ink, a red marker swash underlines it, a nib dot keeps breathing.
 * `width` is the signature width in CSS px; the board scales it in its own CSS.
 */
export function Credit({ width }: { width: number }) {
  return (
    <figure className="tp-credit" aria-label={strings.credit.developer} style={{ fontSize: `${Math.round(width * 0.15)}px` }}>
      <span className="tp-credit__sign" aria-hidden="true">
        <span className="tp-credit__name">{strings.credit.name}</span>
        <span className="tp-credit__nib" />
      </span>
      <MarkerLine className="tp-credit__swash" d="M3 10 C 38 3, 80 13, 118 7 S 168 3, 197 9" color="#C8302A" width={3} viewBox="0 0 200 14" w="100%" h="0.55em" delayMs={1050} preserveAspectRatio="none" />
    </figure>
  )
}
