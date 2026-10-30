import { Icon } from '@tahtapilot/assets/react'
import { Credit, Doodle, Highlight, Magnet, MarkerLine, SchoolMark, Whiteboard } from '@tahtapilot/scenes'
import { strings, type ThemePack } from '@tahtapilot/theme'
import { qrMatrix } from './qrModel.ts'

export type QrCardProps = {
  theme: ThemePack
  url: string | null
  error: boolean
  nextLabel: string
  onClose: (() => void) | null
}

function QrCode({ url }: { url: string }) {
  const { size, cells } = qrMatrix(url)
  return (
    <svg className="s-qr__code" viewBox={`0 0 ${size} ${size}`} shapeRendering="crispEdges" role="img" aria-label={strings.pairing.qrCaption}>
      <rect width={size} height={size} fill="#FFFFFF" />
      {cells.map(([x, y]) => <rect key={`${x}-${y}`} x={x} y={y} width={1} height={1} fill="#1E2328" />)}
    </svg>
  )
}

/** 1.7c + DESIGN.md §7.5: the board's "Telefonla bağlan" view. */
export function QrCard({ theme, url, error, nextLabel, onClose }: QrCardProps) {
  const [lead, mark] = strings.pairing.qrTitle
  return (
    <div className="s-qr">
      <Whiteboard>
        <div className="s-qr__text">
          <div className="s-qr__kicker">{strings.pairing.qrKicker}</div>
          <h1 className="s-qr__title">{lead} <Highlight>{mark}</Highlight></h1>
          <p className={error ? 's-qr__hint s-qr__hint--error' : 's-qr__hint'} role={error ? 'alert' : undefined}>
            {error ? strings.pairing.qrError : strings.pairing.qrHint}
          </p>
          <div className="s-qr__next">
            <span>{strings.pairing.qrNext}</span>
            <span className="s-qr__countdown">{nextLabel}</span>
          </div>
        </div>
        <MarkerLine className="s-qr__arrow" d="M8 110 C 70 128, 150 110, 214 40 M214 40 L 186 48 M214 40 L 208 68" color="#1D3F9E" width={6} viewBox="0 0 230 140" w="100%" h="100%" delayMs={1100} />
        <div className="s-qr__sheet tp-sheet tp-magnet-in">
          <Magnet color="#C8302A" style={{ left: 'calc(24 * var(--tp-u))', top: 'calc(-14 * var(--tp-u))' }} />
          <Magnet color="#1D3F9E" delayMs={100} style={{ right: 'calc(24 * var(--tp-u))', top: 'calc(-14 * var(--tp-u))' }} />
          <div className="s-qr__code-box">{url ? <QrCode url={url} /> : null}</div>
          <span className="s-qr__caption">{strings.pairing.qrCaption}</span>
        </div>
        <Doodle kind="star" color="#E0A21B" size="calc(60 * var(--tp-u))" delayMs={1400} style={{ position: 'absolute', left: 'calc(820 * var(--tp-u))', top: 'calc(110 * var(--tp-u))' }} />
        <Doodle kind="sun" color="#E0A21B" size="calc(60 * var(--tp-u))" delayMs={1600} style={{ position: 'absolute', left: 'calc(120 * var(--tp-u))', top: 'calc(640 * var(--tp-u))' }} />
        <Doodle kind="wave" color="#1C7C45" size="calc(60 * var(--tp-u))" delayMs={1800} style={{ position: 'absolute', left: 'calc(720 * var(--tp-u))', top: 'calc(640 * var(--tp-u))' }} />
        <div className="s-qr__school">
          <SchoolMark theme={theme} size={84} />
          <span className="s-qr__school-name">{theme.schoolName}</span>
        </div>
        <div className="s-qr__credit"><Credit width={220} /></div>
        {onClose && (
          <button type="button" className="s-qr__close tp-press" onClick={onClose} aria-label={strings.pairing.qrClose}>
            <Icon name="kapat" size={30} />
          </button>
        )}
      </Whiteboard>
    </div>
  )
}
