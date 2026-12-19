import { createContext, useContext, type ReactNode } from 'react'
import type { Face, UnavailableAction, View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { ActionReason } from '../table/ActionReason.tsx'
import { termsCaption } from '../table/actionCaptions.ts'
import { cardRows } from '../table/board.ts'
import { optionLabel, optionText, type OptionText } from '../table/commandLabels.ts'
import { CardOption } from '../table/CardOption.tsx'
import { Readout } from '../table/Readout.tsx'
import './unavailable.css'

// Live explanations belong to this seat and copy, never to the printing.
export const Unavailable = createContext<View['unavailable']>(undefined)
const none: UnavailableAction[] = []

export function useUnavailable(face?: Face) {
  const actions = useContext(Unavailable)
  return face?.id ? actions?.[face.uid] ?? none : none
}

// Never transfer an open tooltip to another copy or printed mode.
export function unavailableKey(face: Face, action: UnavailableAction, index: number) {
  const mode = action.abilityMode ?? action.abilityOrder ?? (action.kind ?? '') + ':' + index
  return `unavailable:${face.uid}:${mode}`
}

// Keep a disabled action focusable for its explanation. It has no command,
// shortcut or handler other than the board's normal terminology popover.
export function UnavailableButton({ action, className = '', label, source, children }: {
  action: UnavailableAction
  className?: string
  label?: string
  source?: string
  children?: (option: OptionText) => ReactNode
}) {
  const { text, translate } = useLanguage()
  const option = optionText(termsCaption(action.terms, action.kind), translate)
  return <Readout className={'unavailableAction ' + className} aria-disabled="true"
    localizedLabel label={label ?? text((source ? source + ' · ' : '') + optionLabel(option))}
    heading={false} help={<ActionReason reason={action.reason} />}>
    {children ? children(option) : <CardOption option={option} />}
  </Readout>
}

export function UnavailableDetails({ face }: { face: Face }) {
  const actions = useUnavailable(face)
  if (!actions.length) return null
  return <div className="commands unavailableActions">
    {cardRows([], actions).map((action, i) => <UnavailableButton key={unavailableKey(face, action, i)} action={action} />)}
  </div>
}
