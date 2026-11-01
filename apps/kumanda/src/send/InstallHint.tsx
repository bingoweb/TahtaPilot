import { strings } from '@tahtapilot/theme'

export type InstallPrompt = Event & {
  prompt: () => Promise<void>
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>
}

const THIRTY_DAYS = 30 * 24 * 60 * 60 * 1000

export function InstallHint({ promptEvent, onUsed }: { promptEvent: InstallPrompt | null; onUsed: () => void }) {
  async function install() {
    if (!promptEvent) return
    onUsed()
    await promptEvent.prompt()
    const choice = await promptEvent.userChoice
    if (choice.outcome === 'dismissed') {
      localStorage.setItem('tp.installHintHiddenUntil', String(Date.now() + THIRTY_DAYS))
    }
  }

  if (!promptEvent) return null
  return (
    <div className="k-install-hint">
      <strong>{strings.share.installTitle}</strong>
      <p>{strings.share.installHint}</p>
      <button className="tp-btn tp-btn--quiet tp-press" onClick={() => void install()}>
        {strings.share.installButton}
      </button>
    </div>
  )
}
