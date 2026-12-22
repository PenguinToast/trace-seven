import { native } from './native.ts'
import { InvalidPick } from './errors.ts'
import { choiceValue, type Decision, type Option, type PickDetails, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { english, joinMessages, msg } from './messages.ts'
import { installFee } from './installPlan.ts'
import { def } from './pieces.ts'

export { InvalidPick }
const copy = (a: Option) => a.card ?? a[choiceValue]

// A pending pick describes how the target affects the cost or outcome.
// Build its display text from the live card only for the authorized seat.
export function decoratePick(g: Match, a: Option, p: Piece, details?: PickDetails) {
  const cost = p.card.cost ?? 0
  if (details?.gain !== undefined) a.pickGain = details.gain === 'printedCost' ? cost : details.gain
  const verb = details?.visibleVerb
  if (!verb) return
  if (verb === 'returnCost') a.pickVerbMessage = msg('Return −{0}₡', cost)
  else if (verb === 'limitCost') a.pickVerbMessage = msg('Limit {0}₡', cost)
  else if (verb === 'trashOrReveal') a.pickVerbMessage = msg(p.zone === 'hand' ? 'Trash' : 'Turn faceup')
  else {
    const { hostFor, discount } = verb
    const fee = installFee(g, hostFor, discount + (def(p).hostDiscount?.(g, p, hostFor) ?? 0))
    a.pickVerbMessage = joinMessages([msg('Host here'), msg('{0}₡', fee)])
  }
  a.pickVerb = english(a.pickVerbMessage)
}

// Presentation only. An order or a batch that can take two copies needs
// every slot. A fresh single pick can offer the remaining copies again.
export function pickByTitle(g: Match, p: Piece, focus?: Piece, details?: PickDetails) {
  if (details?.fromTop || details?.discardCount || (details?.group && !details.group.distinct)) return false
  if (p.marks.face || Object.keys(p.counters).length) return false
  if (p.host) return p.host === focus && p.zone === 'hosted' && p.faceup && !!details?.installQuoted
  if (p.zone === 'deck' || p.zone === 'aside' || p.marks.setAsideRD) return true
  if (p.zone !== 'discard') return false
  // Moving one copy can cancel its pending trash ability (Buffer Drive),
  // or take a card out of a breach partway through its accesses.
  if (p.owner === 'corp' && g.run?.flags['breach:archives']) return false
  if (g.run?.flags[p.uid] || g.run?.boosts[p.uid]) return false
  for (let step = g.resolving; step; step = step.parent)
    if (step.event === 'trash' || step.event === 'discard') return false
  return true
}

// Validate the entire selection before resolving any picks. The client
// sends ordinary action keys, even for R&D choices with masked copy handles.
export function planPicks(d: Decision, selected: Option[]) {
  // Collect only explicitly quoted, fixed payouts. Stop at any other
  // decision, even another turn-start menu in a nested window.
  const partial = validatePicks(d, selected, copy, !!d.turnOrder)
  if (d.turnOrder) {
    return (next: Decision, step: number) => {
      const paid = selected[step]
      if (!paid || next.turnOrder !== d.turnOrder || next.side !== d.side) return -1
      return next.options.findIndex(a => a.card === paid.card && a[choiceValue] === paid[choiceValue] &&
        a.triggerIncome === paid.triggerIncome)
    }
  }
  const group = d.pickGroup
  // Group identity belongs to this invocation of the effect. Even when the
  // last card auto-resolves, a plan cannot answer the next effect or reaction.
  return (next: Decision, step: number) => {
    if (next.side !== d.side || next.pickGroup !== group) return -1
    if (step >= selected.length)
      return partial && step === selected.length ? next.options.findIndex(a => a.mode === 'decline') : -1
    return next.options.findIndex(a => (a.kind === 'select' || a.cardPick) && copy(a) === copy(selected[step]))
  }
}

export function validatePicks<T extends Pick<Option, 'card' | 'id' | 'kind' | 'triggerIncome' | 'cardPick'>>(
  d: Pick<Decision, 'phase' | 'pickGroup' | 'pickProgress'> & { options: Pick<Option, 'mode'>[] },
  selected: T[], identity: (a: T) => string | number | undefined, incomeOrder: boolean,
) {
  const group = d.pickGroup, progress = d.pickProgress
  if (incomeOrder) {
    const invalid = native
      ? native('batch', { income: true, choices: selected.map(a => ({ key: a.card, eligible: !!a.triggerIncome })) }) === 'invalid'
      : !selected.length || selected.some(a => !a.triggerIncome || !a.card) || new Set(selected.map(a => a.card)).size !== selected.length
    if (invalid) throw new InvalidPick('Choose distinct income sources')
    return false
  }
  if (d.phase !== 'choice' || !group || !progress) throw new InvalidPick('Choose cards one at a time here')
  if (native) {
    const result = native<'partial' | 'complete' | 'invalid'>('batch', {
      limit: progress.limit, picked: progress.picked.length, ordered: progress.orderedPrints?.length,
      minimum: group.minimum, decline: d.options.some(a => a.mode === 'decline'), distinct: !!group.distinct,
      choices: selected.map(a => ({ key: identity(a), title: a.id, eligible: a.kind === 'select' || !!a.cardPick })),
    })
    if (result === 'invalid') throw new InvalidPick('Choose distinct eligible cards within the limit')
    return result === 'partial'
  }
  const left = progress.limit - (progress.orderedPrints ?? progress.picked).length
  const partial = selected.length < left
  // A nonempty pile can be submitted before the server has offered
  // Decline. That option becomes available after the minimum is met.
  const canFinish = group.minimum !== undefined
    ? selected.length + progress.picked.length >= group.minimum
    : d.options.some(a => a.mode === 'decline')
  if (!selected.length || selected.length > left ||
      partial && !canFinish ||
      selected.some(a => !(a.kind === 'select' || a.cardPick) || !identity(a)) ||
      new Set(selected.map(a => group.distinct ? a.id : identity(a))).size !== selected.length)
    throw new InvalidPick('Choose distinct eligible cards within the limit')

  return partial
}
