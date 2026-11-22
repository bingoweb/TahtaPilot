// Cross-window contract inside the Sahne shell.
//
// Two Tauri windows (docs/ARCHITECTURE.md §2, apps/sahne):
//  - "stage":  full-screen, transparent, owns the SceneEngine (the ONLY state owner).
//              Hidden while nothing is shown; click-through while only a corner overlay is shown.
//  - "handle": small always-on-top edge handle + arc menu + controller badge.
//              Never holds state; sends board intents to the stage and renders the state it receives.
//
// Faz 1 adds the daemon link: Rust bridges the Unix socket (docs/PROTOCOL.md §8)
// to the events below; the stage handles "controller"/"system" intents exactly
// like board intents, only with a different origin.

import type { BoardState, IntentType } from '@tahtapilot/protocol'

export const EVT_BOARD_INTENT = 'tp://board-intent'
export const EVT_STATE = 'tp://state'
export const EVT_STATE_REQUEST = 'tp://state-request'
// 1.7c/1.12: "Telefonla bağlan" in the handle menu asks the stage for the QR view.
export const EVT_PAIRING_QR = 'tp://pairing-qr'
// The stage forwards a daemon forget error to the handle that owns the menu.
export const EVT_FORGET_ERROR = 'tp://forget-error'
// Rust watcher (src-tauri/src/fullscreen.rs, ADR 0016): another app covers the screen.
export const EVT_FULLSCREEN = 'tp://fullscreen'
export const EVT_FULLSCREEN_REQUEST = 'tp://fullscreen-request'
// Development-only shell event, outside the product intent/state protocol.
export const EVT_PDF_SPIKE = 'tp://pdf-spike'

export type BoardIntentPayload = { type: IntentType; args?: Record<string, unknown> }
export type StatePayload = BoardState

export type WindowLabel = 'stage' | 'handle'

export function windowRole(): WindowLabel {
  return location.hash === '#handle' ? 'handle' : 'stage'
}
