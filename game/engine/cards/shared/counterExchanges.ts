import { activated, needCounter } from '../../activated.ts'
import { boardCosts, describe, gainCredits, termsOffer } from '../../actionTerms.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { canPumpToBreak } from '../../breakers.ts'
import { msg, type Message } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { gain } from './gateway.ts'
import { paid, spendPower } from './rig.ts'
import { needVirus, useVirus } from './viruses.ts'

// Keep the printed offer, card badge, repeat budget and payment together.
// Virus income resolves after any choice of which copy pays the counter.
export function counterIncome(type: 'virus' | 'power', credits: number,
  timing?: (g: Game, p: Piece) => Message | undefined, label?: Message): Definition {
  const count = 1
  const terms = { ...gainCredits(credits), ...boardCosts.counter(count, type) }
  return {
    quickAbility: { badge: terms.effect, repeat: true, spend: terms.boardPrice.counter, whenBlockedAtIce: (g, p) => !timing?.(g, p) },
    abilities: paid(label ? describe(label, terms) : terms,
      type === 'virus' ? (g, p) => useVirus(g, p, count) : function* (g, p) {
        spendPower(g, p, count, { credits })
        g.gain('runner', credits)
      },
      (g, p) => timing?.(g, p) ?? (type === 'virus' ? needVirus(g, p, count) : needCounter(p, type, count))),
    ...(type === 'virus' && { spentVirus: gain(credits) }),
  }
}

// Preserve each print's payment continuation and the distinction between
// an ordinary paid ability and a pump (ranked separately during encounters).
export function buyPower(credits: number, resolve: (state: CardContext, payment: Flow) => Flow,
  pump?: { label: Message }): Definition {
  const terms = { effect: msg('Add 1 power counter'), ...boardCosts.credits(credits), cue: 'charge', stores: 'power' } as const
  const offer = pump ? describe(pump.label, terms) : termsOffer(terms)
  return {
    quickAbility: { badge: msg('+1 power'), repeat: true, whenBlockedAtIce: canPumpToBreak },
    abilities: activated({
      terms, kind: pump ? 'pump' : undefined,
      need: (g, p, side) => needPayment(g, side, credits, 'ability', p),
    }, (g, p, side, phase) => pump && phase === 'outside-pump' ? [] : [{
      kind: 'ability', ...offer, ...(pump && { card: p.uid, dynamic: 'pump' as const }), creditCost: credits,
      exec: () => resolve({ g, p }, g.fund(side, credits, { purpose: 'ability', target: p })),
    }]),
  }
}
