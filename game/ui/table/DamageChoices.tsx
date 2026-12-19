import { damage } from '../../engine/logMessages.ts'
import { msg } from '../../engine/messages.ts'
import type { Action, Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import { AbilityButton, readSource } from './AbilityButton.tsx'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { rigCopies } from './choiceLabels.ts'
import { damageRisk } from './encounterOffers.ts'
import type { BoardControls } from './useTableControls.ts'

// Only replace a numeric prevention prompt when the printed offers
// explicitly describe all payments and consequences.
export function pricedPrevention(actions: Action[]) {
  return actions.some(a => a.mode === 0) && actions.some(a => a.terms) && actions.every(a =>
    a.pickPurpose === 'preventDamage' && typeof a.mode === 'number' && (a.mode === 0 || !!a.terms))
}

export function DamageChoices({ board, source, actions, oddEnds }: {
  board: BoardControls; source: Face; actions: Action[]; oddEnds: boolean
}) {
  const { translate, t } = useLanguage()
  const hit = board.v.incomingDamage!
  const warning = (n: number) => {
    const risk = damageRisk(board.v, n, oddEnds)
    return risk && t(risk === 'flatline' ? 'Flatline if unprevented' :
      risk === 'end' ? 'Ends the run if unprevented' : 'May end the run')
  }
  const skip = actions.find(a => a.mode === 0)!
  const offers = actions.filter(a => a !== skip)
  const shared = offers.length > 1
  const copy = rigCopies(board.v.rig).get(source.uid)
  return <>
    {shared && <ChoiceSource face={source} onBoard copy={copy} inspect={() => readSource(board, source)} />}
    <div className="abilityOffers">
      {offers.map(a => {
        const left = hit.amount - Number(a.mode)
        const { effect, cost, detail } = a.terms!
        const note = [detail && translate(detail), left > 0 && t('{0} incoming', { 0: left }), warning(left)]
          .filter(Boolean).join(' · ')
        return <AbilityButton controls={board} key={a.key} face={source} copy={copy} shared={shared}
          verb={richText(translate(effect))}
          price={cost && <strong>{richText(translate(cost))}</strong>} detail={note && richText(note)}
          data-kind={a.kind} {...board.control(a)} disabled={board.disabled}
          onClick={e => { if (e.detail < 2) board.pressed(a.key) }} />
      })}
    </div>
    <button className="leaveDamage" data-kind={skip.kind} {...board.control(skip)} disabled={board.disabled}
      onClick={e => { if (e.detail < 2) board.pressed(skip.key) }}>
      {translate(msg('Take {0}', damage(hit.amount, hit.type)))}
      {warning(hit.amount) && <span className="damageRisk">{warning(hit.amount)}</span>}
    </button>
  </>
}
