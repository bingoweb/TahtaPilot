// The phone's motion (docs/DESIGN.md §6, ADR 0022): short, quiet, functional transitions only.
// Built on the browser's Web Animations API, no animation library. Every function is safe
// without a DOM (tests) and does nothing under "reduce motion".
import type { RefObject } from 'preact'
import { useEffect, useLayoutEffect, type Inputs } from 'preact/hooks'

/**
 * For what a tap must do at once: focus, the sheet's slide, a question. Preact runs a plain effect a
 * frame later, after the new page is painted. A plain effect where there is no DOM (tests).
 */
export const useBeforePaint = typeof window === 'undefined' ? useEffect : useLayoutEffect

const EASE_OUT = 'cubic-bezier(.2, .7, .2, 1)'

export function reducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
}

function canAnimate(element: Element | null): element is HTMLElement {
  return !!element && typeof (element as HTMLElement).animate === 'function' && !reducedMotion()
}

/** A ref that focuses its field as soon as it is on the page; `autofocus` alone works only once per page. */
export function focusOnMount(field: HTMLElement | null): void {
  field?.focus()
}

/** Children marked `data-reveal` fade in together when `deps` change: a page change, not a show. */
export function useReveal(ref: RefObject<HTMLElement | null>, deps: Inputs): void {
  useBeforePaint(() => {
    const root = ref.current
    if (!canAnimate(root)) return
    const animations = [...root.querySelectorAll<HTMLElement>('[data-reveal]')].map((item) =>
      item.animate([{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }],
        { duration: 180, easing: EASE_OUT }))
    return () => { for (const animation of animations) animation.cancel() }
  }, deps)
}

/** The send sheet slides up from the bottom edge. */
export function openSheet(sheet: HTMLElement | null): void {
  if (!canAnimate(sheet)) return
  sheet.animate([{ transform: 'translateY(100%)' }, { transform: 'none' }], { duration: 220, easing: EASE_OUT })
}

/** After a file opens on the board, the board's screen panel shows a short green outline as a receipt. */
export function confirmOnScreen(): void {
  const screen = typeof document === 'undefined' ? null : document.querySelector<HTMLElement>('.k-screen')
  if (!canAnimate(screen)) return
  screen.animate([{ boxShadow: '0 0 0 3px var(--tp-good)' }, { boxShadow: '0 0 0 3px transparent' }],
    { duration: 900, easing: 'ease-out' })
}

/** A fresh picture from the board fades in instead of popping. */
export function fadeIn(image: HTMLElement | null): void {
  if (!canAnimate(image)) return
  image.animate([{ opacity: .4 }, { opacity: 1 }], { duration: 200, easing: 'ease-out' })
}
