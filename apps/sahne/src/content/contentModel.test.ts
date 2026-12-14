import { describe, expect, it } from 'vitest'
import { initialState } from '@tahtapilot/core'
import { contentButtons, clampPan, displayedScene, fitToStage, hasBoardOverlay, mediaProgress, needsInput, playFailure } from './contentModel.ts'

describe('content stage behavior', () => {
  it('shows and takes input for a blank idle board and renders the frozen scene', () => {
    const idle = initialState()
    expect(hasBoardOverlay(idle)).toBe(false)
    const blank = { ...idle, overlays: { ...idle.overlays, screen: { mode: 'blank' } as const } }
    expect(hasBoardOverlay(blank)).toBe(true)
    expect(needsInput(blank)).toBe(true)
    const scene = { kind: 'attention', message: 'First' } as const
    const frozen = { ...idle, overlays: { ...idle.overlays, screen: { mode: 'freeze', scene } as const } }
    expect(displayedScene(frozen)).toEqual(scene)
    expect(displayedScene(blank)).toEqual(idle.scene)
  })

  it('media progress', () => {
    expect(mediaProgress(0, 0)).toBeNull()
    expect(mediaProgress(5, NaN)).toBeNull()
    expect(mediaProgress(65.4, 200)).toEqual({ fraction: 0.327, text: '1:05 / 3:20' })
    expect(mediaProgress(250, 200)).toEqual({ fraction: 1, text: '3:20 / 3:20' })
    expect(mediaProgress(-3, 60)).toEqual({ fraction: 0, text: '0:00 / 1:00' })
  })

  it('fit scales page into the stage', () => {
    expect(fitToStage(1200, 1600, 1920, 1080)).toEqual({ width: 810, height: 1080 })
    expect(fitToStage(2000, 1000, 1000, 800)).toEqual({ width: 1000, height: 500 })
  })

  it('zoom keeps pan inside bounds', () => {
    expect(clampPan(1000, -1000, 800, 600, 2, 1000, 800)).toEqual({ x: 300, y: -200 })
    expect(clampPan(30, -20, 800, 600, 1, 1000, 800)).toEqual({ x: 0, y: 0 })
  })

  it('buttons per media', () => {
    expect(contentButtons('pdf', false)).toEqual(['close', 'previous', 'next'])
    expect(contentButtons('image', false)).toEqual(['close'])
    expect(contentButtons('video', false)).toEqual(['close', 'play'])
    expect(contentButtons('audio', true)).toEqual(['close', 'pause'])
  })

  it('needsInput true for content', () => {
    expect(needsInput({ ...initialState(), scene: { kind: 'content', materialId: 'AAAAAAAAAAAAAAAAAAAAAA', media: 'pdf', page: 1, pageCount: 3, zoom: 1, playing: false } })).toBe(true)
  })

  it('NotAllowedError and AbortError pause', () => {
    expect(playFailure(new DOMException('autoplay blocked', 'NotAllowedError'))).toBe('pause')
    expect(playFailure(new DOMException('play interrupted', 'AbortError'))).toBe('pause')
  })

  it('other errors are broken', () => {
    expect(playFailure(new DOMException('unsupported source', 'NotSupportedError'))).toBe('broken')
    expect(playFailure(new Error('media failed'))).toBe('broken')
    expect(playFailure({ name: 'NotAllowedError' })).toBe('broken')
  })
})
