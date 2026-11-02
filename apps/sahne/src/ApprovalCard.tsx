import { Icon } from '@tahtapilot/assets/react'
import type { Approval } from '@tahtapilot/protocol'
import { Magnet, MarkerLine, Whiteboard } from '@tahtapilot/scenes'
import { strings } from '@tahtapilot/theme'

/** 1.8e + DESIGN.md §7.6: "Yoklama" — the board decides whether a new phone may control it. */
export function ApprovalCard({ approval, onDecide }: { approval: Approval; onDecide: (accept: boolean) => void }) {
  return (
    <div className="s-approval">
      <Whiteboard>
        <h1 className="s-approval__heading">{strings.approval.heading}</h1>
        <MarkerLine className="s-approval__underline" d="M4 12 C 90 6, 200 16, 296 8" color="#C8302A" width={6} viewBox="0 0 300 20" w="100%" h="100%" delayMs={500} />
        <section className="s-approval__card tp-sheet tp-magnet-in" aria-labelledby="s-approval-name">
          <Magnet color="#1C7C45" style={{ left: '50%', top: 'calc(-16 * var(--tp-u))', marginLeft: 'calc(-17 * var(--tp-u))' }} />
          <div className="s-approval__kicker">{strings.approval.kicker}</div>
          <div className={[...approval.deviceName].length > 18 ? 's-approval__name s-approval__name--long' : 's-approval__name'} id="s-approval-name">{approval.deviceName}</div>
          <p className="s-approval__hint">{strings.approval.hint}</p>
          <div className="s-approval__actions">
            <button data-lab="approval.accept" type="button" className="s-approval__accept tp-press" onClick={() => onDecide(true)}>
              <svg aria-hidden="true" viewBox="0 0 54 44" className="s-approval__tick"><path d="M4 24 L18 38 L50 6" fill="none" stroke="currentColor" strokeWidth={7} strokeLinecap="round" strokeLinejoin="round" /></svg>
              {strings.approval.accept}
            </button>
            <button data-lab="approval.reject" type="button" className="s-approval__reject tp-press" onClick={() => onDecide(false)}>
              <Icon name="kapat" size={36} />
              {strings.approval.reject}
            </button>
          </div>
        </section>
      </Whiteboard>
    </div>
  )
}
