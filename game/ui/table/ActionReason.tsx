import { Fragment, useId, type ReactNode } from 'react'
import type { Message } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import type { Action } from '../../types.ts'
import type { Language } from '../i18n/translator.ts'
import { Glyph } from '../icons.tsx'
import { runWarning } from './board.ts'
import { Readout } from './Readout.tsx'
import './actionReason.css'

// Keep the card references and line breaks supplied by the rules.
export function ActionReason({ reason }: { reason: Message }) {
  const { parts } = useLanguage()
  return <span className="actionReason">{parts(reason).map((part, i) => part.kind === 'card'
    ? <b key={i}>{part.text}</b>
    : <Fragment key={i}>{richText(part.text)}</Fragment>)}</span>
}

function runWarningDescription({ t, text, translate }: Language, reason: Message) {
  return t('No run will start') + ' · ' + text(translate(reason))
}

// Keep the tooltip a sibling of the command so a tap on the icon
// explains the warning without activating anything.
function RunWarningTip({ reason }: { reason: Message }) {
  const { t } = useLanguage()
  const heading = useId()
  return <Readout className="bare runWarningTip" label="Run warning" aria-describedby={heading}
    heading={<span id={heading}>{t('No run will start')}</span>} help={<ActionReason reason={reason} />}>
    <Glyph name="badPub" />
  </Readout>
}

export function actionHelp(language: Language, action: Action) {
  const warning = runWarning(action)
  if (warning) return { warning: true, reason: warning, description: runWarningDescription(language, warning) }
  const cost = action.costExplanation
  if (cost) return { warning: false, reason: cost, description: language.text(language.translate(cost)) }
}

export type ActionHelp = NonNullable<ReturnType<typeof actionHelp>>

export function ActionTip({ help }: { help: ActionHelp }) {
  if (help.warning) return <RunWarningTip reason={help.reason} />
  return <Readout className="bare actionCostTip" label="Cost" heading={false} help={<ActionReason reason={help.reason} />}>
    <Glyph name="info" />
  </Readout>
}

export function ActionWithTip({ help, children, ability }: { help: ActionHelp; children: ReactNode; ability?: boolean }) {
  return <div data-ability-tip={ability} className={help.warning ? 'actionWithTip warnedRun' : 'actionWithTip'}>
    {children}
    <ActionTip help={help} />
  </div>
}
