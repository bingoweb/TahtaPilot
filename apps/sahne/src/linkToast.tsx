import { Icon } from '@tahtapilot/assets/react'
import { strings } from '@tahtapilot/theme'

export type LinkNotice = 'opening' | 'failed'

export function LinkToast({ notice }: { notice: LinkNotice }) {
  return (
    <div className="s-link-toast tp-fade-in" role="status">
      <Icon name="baglanti" size={40} />
      <span>{notice === 'failed' ? strings.link.failed : strings.link.opening}</span>
    </div>
  )
}
