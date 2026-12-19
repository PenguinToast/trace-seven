import { captionOrdinal } from '../../engine/recordedLinks.ts'
import { cards, printedFace } from '../../catalog.ts'
import { cardName, joinMessages as join, labeled, msg, type Message } from '../../engine/messages.ts'
import type { Face, StatChange, View } from '../../types.ts'
import { agendaPointMessage } from './agendaFeedback.ts'
import type { BoardChange } from './boardChanges.ts'
import { subroutineSummary } from './subroutineChanges.ts'

export const statReasons = {
  mission: 'mission', strength: 'strength modifier', advancement: 'advancement requirement', iceTypes: 'ice types',
  faceup: 'visibility', suppression: 'suppression', subroutines: 'subroutine changes', handSize: 'hand limit',
  maxMemory: 'memory limit', points: 'score balance', goal: 'score goal',
} satisfies Record<StatChange['stat'], string>

export const signed = (n: number) => (n > 0 ? '+' : '−') + Math.abs(n)
export const iceTypes = (types: string[]) =>
  types.length ? join(types.map(type => msg(type)), ' / ') : msg('Ice types removed')

// A partial window still owns its individual receipts. It cannot
// describe the whole animation from the last board the viewer saw.
export const recordedMotion = (view: View, consecutive: boolean) => consecutive && view.statChanges !== undefined

export type NumericStat = Extract<StatChange, { to: number }>
export function statRange(stat: NumericStat['stat'], recorded: StatChange[] | undefined,
    before?: number, after?: number) {
  let from: number | undefined, to: number | undefined
  if (recorded) {
    for (const change of recorded) if (change.stat === stat) {
      from ??= change.from
      to = change.to
    }
  } else {
    from = before
    to = after
  }
  if (from !== undefined && to !== undefined && from !== to) return { from, to }
}

export function cardMotion(before: Face, after: Face, recorded?: StatChange[]) {
  const numeric = (stat: 'strength' | 'advancement') => statRange(stat, recorded, before[stat], after[stat])
  let types: string[] | undefined
  if (recorded) {
    const change = recorded.findLast(c => c.stat === 'iceTypes')
    if (change?.stat === 'iceTypes') types = change.to
  } else if (before.iceTypes && after.iceTypes && (before.iceTypes.length !== after.iceTypes.length ||
      before.iceTypes.some((type, i) => type !== after.iceTypes![i]))) types = after.iceTypes
  const sub = recorded?.find(c => c.stat === 'subroutines')
  return {
    strength: numeric('strength'), advancement: numeric('advancement'),
    suppression: statRange('suppression', recorded, Number(!!before.suppressed), Number(!!after.suppressed)),
    types, subs: sub?.stat === 'subroutines' ? sub : undefined,
  }
}

export function statLabel(stat: Exclude<StatChange['stat'], 'iceTypes' | 'subroutines' | 'mission'>, from: number, to: number) {
  switch (stat) {
    case 'strength': return msg('{0} strength', signed(to - from))
    case 'advancement': return msg('Needs {0} advancements', to)
    case 'faceup': return msg(to ? 'Faceup' : 'Facedown')
    case 'suppression': return msg(to ? 'Abilities disabled' : 'Abilities restored')
    case 'handSize': return msg('{0} {1}', msg('Hand limit'), to)
    case 'maxMemory': return msg('Memory limit {0}', to)
    case 'points': return agendaPointMessage(to - from)
    case 'goal': return msg(to === 1 ? '{0} point to win' : '{0} points to win', to)
  }
}

export function statSource({ cause, uid }: StatChange) {
  const sources = cause.kind === 'sources' ? cause.sources :
    cause.kind === 'card' || cause.kind === 'hidden' ? [cause] : []
  const via = sources.flatMap(source => {
    if (source.kind === 'hidden') return [msg('Card ability')]
    if (sources.length === 1 && uid && source.uid === uid) return []
    return [cardName(printedFace(cards[source.id], source.face))]
  })
  return via.length ? join(via, ' + ') : undefined
}

// Only an explicit ordinal attaches a change to an action. Source names
// come from the recorded perspective, even if a card has since moved.
export function statFeedback(view: View, change: StatChange, name?: Message): BoardChange {
  const { side, uid, cause, stat, from, to } = change
  if (stat === 'mission') return { side, target: 'mission', ...labeled(msg('Objective updated')), standalone: 'mission' }
  const effect = stat === 'iceTypes' ? iceTypes(to) : stat === 'subroutines'
    ? subroutineSummary(from, to) : statLabel(stat, from, to)
  const target = uid ? 'card' : stat === 'handSize' ? 'hand' : stat === 'maxMemory' ? 'memory' : 'score'
  const body = name ? join([name, effect]) : effect
  const source = statSource(change)
  const logAt = cause.kind === 'event' ? captionOrdinal(view, cause.event) : cause.kind === 'entry' ? cause.at : undefined
  return {
    side, target, uid, ...labeled(source ? join([source, body], ' → ') : body),
    ...(logAt ? { logAt } : { standalone: statReasons[stat] }),
  }
}
