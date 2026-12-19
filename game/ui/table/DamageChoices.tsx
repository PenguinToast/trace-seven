import { AbilityGrid } from './AbilityGrid.tsx'
import { damage } from '../../engine/logMessages.ts'
import { msg } from '../../engine/messages.ts'
import type { Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { richText } from '../richText.tsx'
import { PanelCommand } from './PanelCommand.tsx'
import { AbilityButton, readSource } from './AbilityButton.tsx'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { damageRisk, type preventionMenu } from './encounterOffers.ts'
import type { BoardControls } from './useTableControls.ts'

export function DamageChoices({ board, source, copy, menu, oddEnds }: {
  board: BoardControls; source: Face; copy?: number; menu: NonNullable<ReturnType<typeof preventionMenu>>; oddEnds: boolean
}) {
  const { translate, t } = useLanguage()
  const { skip, offers, hit } = menu
  const pending = damage(hit.amount, hit.type)
  const warning = (n: number) => {
    const risk = damageRisk(board.v, n, oddEnds)
    return risk && t(risk === 'flatline' ? 'Flatline if unprevented' :
      risk === 'end' ? 'Ends the run if unprevented' : 'May end the run')
  }
  const shared = offers.length > 1
  return <>
    {shared && <ChoiceSource face={source} onBoard copy={copy} inspect={() => readSource(board, source)} />}
    <AbilityGrid fixed>
      {offers.map(({ action: a, left, terms }) => {
        const note = [terms.detail && translate(terms.detail), left > 0 && t('{0} incoming', { 0: left }), warning(left)]
          .filter(Boolean).join(' · ')
        return <AbilityButton controls={board} key={a.key} face={source} copy={copy} shared={shared}
          terms={terms} detail={note && richText(note)}
          data-kind={a.kind} {...board.control(a)} disabled={board.disabled}
          onClick={e => { if (e.detail < 2) board.pressed(a.key) }} />
      })}
    </AbilityGrid>
    <PanelCommand layout="leaveDamage" data-kind={skip.kind} {...board.control(skip)} disabled={board.disabled}
      onClick={e => { if (e.detail < 2) board.pressed(skip.key) }}>
      {board.v.side === 'corp' ? t('Leave {damage}', { damage: translate(pending) }) : translate(msg('Take {0}', pending))}
      {warning(hit.amount) && <span className="damageRisk">{warning(hit.amount)}</span>}
    </PanelCommand>
  </>
}
