interface StageWindowAccess {
  show(): Promise<void>
  hide(): Promise<void>
  setIgnoreCursorEvents(ignore: boolean): Promise<void>
}

export async function applyStageWindow(win: StageWindowAccess, visible: boolean, ignore: boolean) {
  // GTK has no GdkWindow before first show; changing its input shape would panic.
  if (!visible) { await win.hide(); return }
  await win.show()
  await win.setIgnoreCursorEvents(ignore)
}

/** How long "Tutamacı gizle" keeps the handle away (user request 2026-11-12). */
export const HANDLE_HIDE_MS = 15 * 60_000

/**
 * The handle steps aside while another application is full screen (ADR 0016)
 * and while the teacher has hidden it. An open menu is never hidden under the
 * teacher's finger; the caller closes it first.
 */
export function handleVisible(opts: { fullscreen: boolean; open: boolean; hiddenUntil: number; now: number }): boolean {
  if (opts.open) return true
  if (opts.hiddenUntil > opts.now) return false
  return !opts.fullscreen
}
