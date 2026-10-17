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
