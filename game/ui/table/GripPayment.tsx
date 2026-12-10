import { useState } from 'react'
import { breakCost } from '../../engine/breakPlan.ts'
import { counter } from '../../engine/logMessages.ts'
import { labeled, msg } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import { CardChooser } from '../cards/CardChooser.tsx'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { titleMessage } from '../cards/names.ts'
import { pickDraft } from '../cards/pickDraft.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cardChoices } from './board.ts'
import { trashGrip } from './breakPayment.ts'
import type { BoardControls } from './useTableControls.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'

// Draft privately before activating the ability. Closing the chooser leaves
// the encounter and any selected subroutines exactly as they were.
export function GripPayment({ board, source, subs, close, keyboard }: {
  board: BoardControls; source: Action; subs: number[]; close: () => void; keyboard: TableShortcuts
}) {
  const { translate, t, title } = useLanguage()
  const [picked, pick] = useState<string[]>([])
  const { v } = board
  const breaker = v.rig.find(f => f.uid === source.card)!
  const quote = subs.length ? source.gripBreak : undefined
  const ice = quote && v.servers.flatMap(s => s.ice).find(f => f.uid === quote.ice)
  const count = quote?.cards ?? 1
  const cost = quote && breakCost(quote, subs.length).breakCounter
  const verb = quote ? 'Trash & break' : 'Trash'
  const view: View = {
    ...v, phase: 'choice', focus: breaker,
    promptMessage: quote && count === 1 ? msg('Tap a grip card to trash & break') : trashGrip(count),
    pickGroup: count > 1 ? { commit: 'Trash', commitMessage: msg('Trash') } : undefined,
    pickProgress: count > 1 ? { picked: [], limit: count } : undefined,
  }
  const choices = cardChoices(view, v.runner.hand.map(f => ({
    ...labeled(titleMessage(f)), key: f.uid, card: f.uid, id: f.id,
    kind: 'select', pickPurpose: 'trash', pickVerb: verb, pickVerbMessage: msg(verb),
  })))!
  const draft = pickDraft(view, choices, picked, pick)
  const commit = (cards: string[]) => board.pressed(source.key, false, {
    gripBreak: { ...(quote && { ice: quote.ice }), subs, cards },
  })
  const strength = breaker.strength ?? 0
  return <CardChooser choices={choices} view={view} keyboard={keyboard} close={close} payment
    editInstall={board.editInstall} setEditInstall={board.setEditInstall}
    disabled={board.disabled} choose={a => commit([a.key])} commit={commit}
    draft={draft?.canCommit ? { ...draft, labelMessage: msg(verb) } : draft}
    feedback={<div className="gripPayment">
      <span>{translate(msg('Strength {0}', strength))} → {strength + count * source.gripPump!}
        {v.window !== 'encounter-ice' && ' · ' + t('expires immediately')}</span>
      {cost && <b><StatGlyph kind={cost.type} /> {translate(counter(cost.count, cost.type))}</b>}
      {ice && <span>{title(ice)} · {translate(msg('Break {0}', subs.map(i => '#' + (i + 1)).join(', ')))}</span>}
    </div>} />
}
