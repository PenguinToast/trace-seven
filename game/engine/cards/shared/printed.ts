import type { Match } from '../../match.ts'
import { Interruption } from '../../interruption.ts'
import { cards } from '../../../catalog.ts'
import { registry, type Game, type Piece } from '../../api.ts'
import { requiresProgress, type Activity, type Position } from '../../effects.ts'
import { bidPaymentEvent, type Allocation } from '../../payments.ts'
import { directReactionEvent } from '../../reactions.ts'
import type { Side } from '../../../types.ts'
import { traceRule, type ActiveTrace, type ModeOrder, type PsiPayment, type Trace } from './events.ts'

// Check the actual print, independently of which helpers supplied the
// original ability. An outer contest may remain open for many more choices.
function requireRule(valid: unknown, rule: string): asserts valid {
  if (!valid) throw Error('Invalid saved ' + rule)
}

function checkModes({ g, copiedFrom, p, count, taken }: ModeOrder, resolving: boolean) {
  const modes = registry[copiedFrom ?? p.id]?.modes
  requireRule(modes?.build && count > 0, 'printed modes')
  const printed = modes.build(g, p)
  const limit = modes.repeatAfterFirst ? count : Math.min(count, Object.keys(printed).length)
  const first = resolving && modes.repeatAfterFirst && taken.length === 1
  requireRule((first || taken.length < limit || resolving && taken.length === limit) && (!resolving || taken.length > 0) &&
    taken.every(mode => Object.hasOwn(printed, mode)) &&
    (modes.repeatAfterFirst || new Set(taken).size === taken.length), 'chosen modes')
}

function checkPsi(print?: string) {
  requireRule(print && registry[print]?.psi?.resolve, 'printed psi game')
}

function checkTrace(trace: Trace | ActiveTrace) {
  requireRule(traceRule(trace.origin).success, 'printed trace')
  if ('base' in trace) requireRule(trace.base >= 0 && (trace.corp === undefined || trace.corp >= 0) &&
    (!('runner' in trace) || trace.runner === undefined || trace.runner >= 0), 'trace commitments')
}

function contest(owner?: Activity) {
  if (owner && 'mechanic' in owner.owner) {
    const name = owner.owner.mechanic
    if (name === 'psi' || name === 'trace') return name
  }
}

// The allocation owns the chosen accounts. The contest owns the price.
// On the wire there is no second amount that could disagree with the bid.
export function allocatedBid({ active, choice, selection }: Position) {
  if (choice.choose !== 'funding-source') return
  const owner = active.at(-1)
  const { payment } = selection as Allocation
  requireRule(payment, 'payment')
  const kind = contest(owner)
  if (payment.receipt !== 'psi' && payment.receipt !== 'trace') {
    requireRule(!kind, 'contest funding')
    return
  }
  requireRule(owner && payment.receipt === kind, 'bid owner')
  let amount: number | undefined
  if (kind === 'psi') amount = (owner.state as PsiPayment).g.sealedBids?.[payment.side]
  else {
    const trace = owner.state as ActiveTrace
    if ('base' in trace) amount = trace[payment.side]
  }
  requireRule(amount !== undefined && amount > 0, 'committed bid')
  return amount
}

// Reactions are delivered only after the credits have left their sources.
// The order of bids, the debit and the allocation must all agree.
function checkPayment(position: Position, child: Activity | undefined, kind: 'psi' | 'trace', payer: Side | undefined,
  amount: number | undefined) {
  requireRule(payer && amount !== undefined && amount > 0, 'contest payer')
  if (child || position.choice.choose !== 'funding-source') {
    requireRule(directReactionEvent(child, position) === bidPaymentEvent(kind, payer), 'payment reaction')
    return
  }
  const { payment, advance } = position.selection as Allocation
  const controller = position.active.findLast(a => a.control?.side)?.control?.side
  requireRule(payment.side === payer && payment.amount === amount && payment.purpose === '' &&
    !advance && !payment.target && !payment.fees && !payment.stealFee && !payment.clicks &&
    !payment.reason && !payment.extraPlayCost && payment.causedBy === controller, 'bid funding')
}

export function validatePrintedRules(game: Match, position: Position) {
  const action = game.actionInProgress
  if (action?.kind.startsWith('ability:') && action.target) {
    const source = action.target
    const edge = new Interruption(game, position, -1)
    requireRule(!requiresProgress(source.id, edge) && registry[source.id]?.interrupted?.(source, edge) !== false, 'action interruption')
  }
  const { active, choice, selection } = position
  if (choice.card) {
    const print = registry[choice.card]
    requireRule(print, 'decision print')
    if (choice.choose === 'spring-trap') requireRule(print.ambush, 'ambush')
    if (choice.choose === 'trash-from-hq' && cards[choice.card].type === 'ice') requireRule(print.trashHQ, 'ice trash ability')
  }
  if (choice.choose === 'card-mode') checkModes(selection as ModeOrder, false)
  if (choice.choose === 'bid' && choice.contest === 'trace') checkTrace(selection as Trace)
  const bid = choice.choose === 'bid' && choice.contest === 'psi'
    ? selection as { p?: Piece; copiedFrom?: string; outerBids?: Game['sealedBids'] } : undefined
  if (bid) {
    const source = active.findLast(a => a.control?.side)?.control?.source
    checkPsi(bid.copiedFrom ?? bid.p?.id ?? (typeof source === 'object' ? source.card.id : undefined))
  }
  const amount = allocatedBid(position)
  if (amount !== undefined) requireRule((selection as Allocation).payment.amount === amount, 'bid amount')

  // Walk from inside out. An inner psi owns the outer commitments while
  // the inner contest occupies the game's sealed-bid slot.
  let outerBids = bid?.outerBids
  for (let i = active.length - 1; i >= 0; i--) {
    const { owner, state } = active[i]
    if ('card' in owner) {
      requireRule(registry[owner.card], 'ability print')
      const source = active[i - 1]?.control?.source
      const subject = (state as { p?: Piece }).p
      if (subject && typeof source === 'object') requireRule(subject === source.card, 'ability source')
      continue
    }
    const source = active[i].control?.source
    // Ordinary access trash payments are attributed to the accessed card.
    // Only a tool activation is an ability of that card.
    const controlled = owner.mechanic === 'access' ? Reflect.get(state, 'method') === 'tool' :
      ['action-phase', 'priority', 'play', 'trigger', 'damage-prevention'].includes(owner.mechanic)
    if (controlled && typeof source === 'object') {
      const edge = new Interruption(game, position, i)
      const print = source.card.id
      const modes = registry[print]?.modes
      if (modes && (modes.event === 'play' ? edge.origin === 'play' : edge.trigger === modes.event))
        requireRule((edge.choice === 'card-mode' || edge.mechanic === 'card-modes') &&
          edge.selection.p === source.card, 'mode activation')
      requireRule(!requiresProgress(print, edge), 'missing printed progress for ' + print)
      requireRule(registry[print]?.interrupted?.(source.card, edge) !== false, 'ability interruption')
    }
    const child = active[i + 1]
    const allocating = !child && choice.choose === 'funding-source'
    switch (owner.mechanic) {
      case 'psi': {
        const data = state as PsiPayment
        checkPsi(data.copiedFrom ?? data.p.id)
        const bids = outerBids ?? data.g.sealedBids
        requireRule(bids && bids.runner !== undefined, 'psi commitments')
        const payer = allocating
          ? data.paid === 'neither' ? 'corp' : data.paid === 'corp' ? 'runner' : undefined
          : data.paid === 'both' ? 'runner' : data.paid === 'corp' ? 'corp' : undefined
        checkPayment(position, child, 'psi', payer, payer && bids[payer])
        outerBids = data.outerBids
        break
      }
      case 'trace': {
        const trace = state as ActiveTrace
        checkTrace(trace)
        if (!('base' in trace)) requireRule(directReactionEvent(child, position) === 'beforeTrace', 'trace interrupt')
        else {
          const payer = trace.runner === undefined ? 'corp' : 'runner'
          checkPayment(position, child, 'trace', payer, trace[payer])
        }
        break
      }
      case 'card-modes': checkModes(state as ModeOrder, true); break
      case 'ambush': requireRule(registry[(state as { print: string }).print]?.ambush, 'ambush'); break
      case 'ice-trash-cost': requireRule(registry[(state as { print: string }).print]?.trashHQ, 'ice trash ability'); break
      case 'identity-ability': {
        const { print, face } = state as { print: string; face: number }
        const ability = registry[print]?.paidIdentity
        requireRule(ability?.face === face && ability.effect, 'identity ability')
        break
      }
      case 'expend': requireRule(registry[(state as { p: Piece }).p.id]?.expend, 'expend ability'); break
    }
  }
}
