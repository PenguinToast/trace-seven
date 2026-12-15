import { createContext, useContext, type ReactNode } from 'react'
import type { Face, UnavailableAction, View } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import { termsCaption } from '../table/actionCaptions.ts'
import { optionText, type OptionText } from '../table/commandLabels.ts'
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

// Keep a disabled action focusable for its explanation. It has no command,
// shortcut or handler other than the board's normal terminology popover.
export function UnavailableButton({ action, className = '', children }: {
  action: UnavailableAction
  className?: string
  children?: (option: OptionText) => ReactNode
}) {
  const { text, translate } = useLanguage()
  const option = optionText(termsCaption(action.terms, action.kind), translate)
  return <Readout className={'unavailableAction ' + className} aria-disabled="true"
    localizedLabel label={text([option.verb, option.cost, option.detail].filter(Boolean).join(' · '))}
    heading={false} help={<>{richText(translate(action.reason))}</>}>
    {children ? children(option) : <CardOption option={option} />}
  </Readout>
}

export function UnavailableDetails({ face, inline }: { face: Face; inline?: boolean }) {
  const actions = useUnavailable(face)
  if (!actions.length) return null
  const buttons = actions.map((action, i) => <UnavailableButton key={i} action={action} />)
  return inline ? buttons : <div className="commands unavailableActions">{buttons}</div>
}
