import { msg, serverName } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import { identityName } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { priorityCardOption } from './choiceLabels.ts'
import './priorityChoice.css'

export const movementHelp = 'Use your identity button or a highlighted card before you decide. Your choice stays private until the Corp passes. If the Corp acts, you can choose again.'
export const earlyChoiceHelp = 'Use abilities before you answer. Your answer passes priority and stays private until both players pass. If your opponent acts, choose again. To pass without answering, open Timing.'

export function PriorityCardOption({ view, action }: { view: View; action: Action }) {
  const { translate } = useLanguage()
  const { verb, detail, gain } = priorityCardOption(view, action)
  return <span className="priorityOption" data-immediate={!action.earlyAnswer || undefined}>
    <Glyph name={action.earlyAnswer ? 'target' : 'bolt'} />
    <strong>{richText(translate(verb))}{gain && <span className="priorityGain">{richText(translate(gain))}</span>}</strong>
    {detail && <span className="priorityDetail">{richText(translate(detail))}</span>}
  </span>
}

// A response can open its own decisions. Keep the notice up, but only
// ask for a new answer when the original question is available again.
export function ChoiceNotice({ view, deciding }: { view: View; deciding: boolean }) {
  const { t, translate, title } = useLanguage()
  const choice = view.earlyChoice ?? view.movementChoice
  if (!choice || choice.state === 'open') return null
  const queued = choice.state === 'queued'
  const runner = view.side === 'runner'
  let heading: string, detail: string | undefined, source: string | undefined
  let retry = deciding
  if ('answer' in choice) {
    const hasHeading = deciding && view.focus?.id === choice.id
    const answer = (hasHeading ? '' : title({ id: choice.id }) + ' · ') + translate(choice.answer)
    if (queued) {
      heading = t(runner ? 'Waiting for the Corp to pass' : 'Waiting for the Runner to pass')
      detail = answer
    } else {
      heading = t('Canceled') + ' · ' + answer
      source = choice.interruptedBy
      // Revalidation may reopen the printed question after priority closes.
      retry = hasHeading || (!!choice.changed && view.phase === 'choice' && view.decision === view.side)
    }
  } else {
    const jackOut = choice.choice === 'jack-out'
    const server = view.servers.find(s => s.id === view.run?.server)?.label
    heading = !queued ? t(jackOut ? 'Jack out' : 'Approach') + ' · ' + t('Canceled')
      : jackOut ? t('Waiting for the Corp to pass before jacking out')
      : (view.run?.position ?? 0) > 1 ? t('Waiting for the Corp to pass before approaching the next ice')
      : translate(msg('Waiting for the Corp to pass before approaching {0}', serverName(server ?? 'Former remote')))
    source = choice.id
  }
  if (!queued) {
    detail = 'changed' in choice && choice.changed ? t('Your options changed.')
      : source
      ? t(runner ? 'The Corp used {0}.' : 'The Runner used {0}.', { 0: identityName(title({ id: source })) })
      : t(runner ? 'The Corp acted.' : 'The Runner acted.')
    if (retry) detail += ' ' + t('Choose again.')
  }
  return (
    <div className="movementNotice" role="status" aria-atomic="true" data-interrupted={!queued || undefined}>
      <Glyph name={queued ? 'lock' : 'undo'} />
      <div>
        <strong>{richText(heading)}</strong>
        {detail && <span>{richText(detail)}</span>}
      </div>
    </div>
  )
}
