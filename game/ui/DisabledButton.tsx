import type { ReactElement, ReactNode } from 'react'
import type { DisplayText } from './i18n/slots.ts'
import { visibleLimit } from './disabled.ts'
import { Readout } from './table/Readout.tsx'
import './cards/unavailable.css'

// Unavailable for a reason the player can inspect. Deliberately accepts
// neither event handlers nor command attributes. Use native disabled for
// pending requests and controls whose bounds are already visible.
export function DisabledButton({ className, label, reason, children, 'data-sub': sub }: {
  className?: string
  'data-sub'?: number
  label: string
  reason: ReactElement | DisplayText
  children: ReactNode
}) {
  return <Readout className={['unavailableAction', className].filter(Boolean).join(' ')}
    data-sub={sub} aria-disabled={visibleLimit(true, 'status')} localizedLabel label={label} heading={false} help={<>{reason}</>}>
    {children}
  </Readout>
}
