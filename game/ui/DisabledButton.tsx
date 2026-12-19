import type { ReactNode } from 'react'
import { Readout } from './table/Readout.tsx'
import './cards/unavailable.css'

// Unavailable for a reason the player can inspect. Deliberately accepts
// neither event handlers nor command attributes. Use native disabled for
// pending requests and controls whose bounds are already visible.
export function DisabledButton({ className, label, reason, children, 'data-sub': sub }: {
  className?: string
  'data-sub'?: number
  label: string
  reason: ReactNode
  children: ReactNode
}) {
  return <Readout className={['unavailableAction', className].filter(Boolean).join(' ')}
    data-sub={sub} aria-disabled="true" localizedLabel label={label} heading={false} help={<>{reason}</>}>
    {children}
  </Readout>
}
