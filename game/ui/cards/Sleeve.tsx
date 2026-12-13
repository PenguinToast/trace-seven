import type { CSSProperties } from 'react'
import { illustrations, isIllustration } from '../../appearance.ts'
import { mediaUrl } from '../../mediaUrl.ts'
import { defaultCardBack, isCardBack, type CardBack } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { Mark } from '../Brand.tsx'

function OriginalMark() {
  return (
    <svg viewBox="0 0 48 44" width="43" aria-hidden="true">
      <path fill="currentColor" d="M2 39 13 5h7l12 21 6-21h8L35 39h-7L16 18l-6 21z" />
      <path fill="#ff9d66" d="M23 5h10l-3 11z" />
    </svg>
  )
}

export function Sleeve({ side = 'corp', back }: { side?: Side; back?: CardBack }) {
  const design = isCardBack(back) ? back : defaultCardBack
  const image = isIllustration(design) && illustrations[design]
  return (
    <span className="cardback" data-side={side} data-back={design} aria-hidden="true"
      style={image ? { '--back-image': 'url(' + mediaUrl(image[0]) + ')', '--back-position': image[1] } as CSSProperties : undefined}>
      {design === 'Trace' ? <Mark /> : <OriginalMark />}
    </span>
  )
}
