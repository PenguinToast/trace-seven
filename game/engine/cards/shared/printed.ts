import type { Match } from '../../match.ts'
import { Interruption } from '../../interruption.ts'
import { cards } from '../../../catalog.ts'
import { registry, type Piece } from '../../api.ts'
import { requiresProgress, type Position } from '../../effects.ts'
import { checkModes, checkTrace, psiRule, type ModeOrder, type Trace } from './events.ts'

// Check the actual print, independently of which helpers supplied the
// original ability. An outer contest may remain open for many more choices.
function requireRule(valid: unknown, rule: string): asserts valid {
  if (!valid) throw Error('Invalid saved ' + rule)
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
    ? selection as { p?: Piece; copiedFrom?: string } : undefined
  if (bid) {
    // Match.enterAbility changes the source even when a nested operation
    // inherits its controller. Use that same innermost scope on restore.
    const source = active.findLast(a => a.control)?.control?.source
    const card = bid.p ?? (typeof source === 'object' ? source.card : undefined)
    requireRule(card, 'psi source')
    psiRule(bid.copiedFrom ?? card.id)
  }
  for (let i = active.length - 1; i >= 0; i--) {
    const { owner, state } = active[i]
    if ('card' in owner) {
      requireRule(registry[owner.card], 'ability print')
      const source = active[i - 1]?.control?.source
      const subject = (state as { p?: Piece }).p
      if (subject && typeof source === 'object') requireRule(subject === source.card || new Interruption(game, position, i - 1).discountTarget, 'ability source')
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
    switch (owner.mechanic) {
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
