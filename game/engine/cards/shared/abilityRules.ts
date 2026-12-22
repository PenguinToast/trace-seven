import type { Side } from '../../../types.ts'
import type { CardContext, Flow, Game, Piece } from '../../api.ts'
import { gainCredits, termsOffer, type ActionTerms } from '../../actionTerms.ts'
import { counter } from '../../logMessages.ts'
import { msg } from '../../messages.ts'
import { needCounter } from '../../activated.ts'
import { addCounters } from './counters.ts'

// A fixed menu keeps each printed value with its effect. The registered
// question still owns the prompt and any continuation.
export function effectChoices(rules: Record<string, { terms: ActionTerms; apply(g: Game, p: Piece): void | Flow }>) {
  const options = Object.entries(rules).map(([value, rule]) => ({ value, ...termsOffer(rule.terms) }))
  return {
    options,
    *resolve({ g, p }: CardContext, index: number): Flow {
      const effect = rules[options[index].value].apply(g, p)
      if (effect) yield* effect
    },
  }
}

// These are the rule's operations. Only their messages go into the offer.
// A payment that can suspend (e.g. trash) still needs a registered continuation.
export function income(side: Side, amount: number) {
  return {
    amount, terms: gainCredits(amount),
    apply(g: Game) { g.gain(side, amount) },
  }
}

export function drawCards(side: Side, amount: number) {
  const effect = amount === 1 ? msg('Draw 1 card') : msg('Draw {0} cards', amount)
  return {
    amount, terms: { effect, cue: 'draw' as const },
    apply: (g: Game) => g.draw(side, amount),
  }
}

export const trashSelf = {
  cost: msg('Trash this card'),
  pay: (g: Game, p: Piece) => g.trashAsCost(p),
}

export const removeSelf = {
  cost: msg('Remove from game'), cue: 'remove' as const,
  pay: (g: Game, p: Piece) => g.removeFromGame(p),
}

export function counterCost(type: 'power' | 'advancement', amount: number) {
  return {
    amount, cost: counter(amount, type),
    need: (p: Piece) => needCounter(p, type, amount),
  }
}

// Quote and fund the same printed ability, including credits restricted
// to its card type or host. The resolving card owns any post-payment work.
export function abilityCost(amount: number) {
  return {
    amount, cost: msg('Pay {0}₡', amount),
    ready: ({ g, p }: CardContext) => g.money(p.owner, 'ability', p) >= amount,
    pay: ({ g, p }: CardContext) => g.fund(p.owner, amount, { purpose: 'ability', target: p }),
  }
}

export function spendCounters(type: 'power' | 'advancement', amount: number) {
  const price = counterCost(type, amount)
  return {
    ...price,
    pay(g: Game, p: Piece) {
      if (price.need(p)) throw Error('Insufficient hosted counters')
      addCounters(g, p, type, -amount)
    },
  }
}

const oneTag = 1
export const removeTag = {
  amount: oneTag,
  terms: { effect: msg('Remove {0} tag', oneTag), cue: 'tag' as const },
  apply: (g: Game, p: Piece) => g.removeTags(oneTag, p),
}
export const takeTag = {
  terms: { effect: msg('Take {0} tag', oneTag), cue: 'tag' as const },
  apply: (g: Game) => g.tag(oneTag),
}
export const giveTag = {
  terms: { effect: msg('Give {0} tag', oneTag), cue: 'tag' as const },
  apply: takeTag.apply,
}
