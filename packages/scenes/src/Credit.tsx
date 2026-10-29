import developerGifUrl from '@tahtapilot/assets/brand/developer-mark.gif'
import { strings } from '@tahtapilot/theme'

export function Credit({ width }: { width: number }) {
  return <figure className="tp-credit"><figcaption className="tp-credit__label">{strings.credit.label}</figcaption><img className="tp-credit__gif" src={developerGifUrl} alt={strings.credit.developer} width={width} height={Math.round(width * 9 / 16)} loading="lazy" decoding="async" /></figure>
}
