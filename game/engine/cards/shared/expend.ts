import { registry, type CardContext, type Definition, type Effect, type Flow, type Game } from '../../api.ts'
import { abilityOffer, describe, type ActionTerms } from '../../actionTerms.ts'
import { mechanic } from '../../effects.ts'
import { cardName, joinMessages, msg, type Message } from '../../messages.ts'

// An Expend cost is one click, one credit and the revealed card from HQ.
// Its trash reactions finish before the printed ability resolves.
const clicks = 1, credits = 1
type Expenditure = CardContext & { revealed: boolean }
const expending = mechanic('expend', function* ({ g, p, revealed }: Expenditure): Flow {
  if (revealed) return yield* registry[p.id].expend!(g, p)
  g.revealCards('corp', [p])
  return yield* expending.resolve({ g, p, revealed: true }, g.trash(p, true))
}, (child, state) => state.revealed ? child.trash : child.paying)

export function expend(terms: Omit<ActionTerms, 'cost'>, effect: Effect, options?: { label: Message; available: (g: Game) => boolean }): Definition {
  return {
    expend: effect,
    handAbilities(g, p, side, phase) {
      if (side !== 'corp' || phase !== 'action' || g.corp.clicks < clicks || (options && !options.available(g))) return []
      const agenda = p.card.type === 'agenda'
      if ((agenda ? g.corp.credits : g.money(side)) < credits) return []
      const title = cardName(p)
      const label = options?.label ?? (agenda
        ? joinMessages([msg('Reveal and trash {0}', title), msg('{0}₡', credits)])
        : msg('Expend {0} for 1 credit', title))
      return [{
        kind: 'expend',
        card: p.uid,
        ...(!agenda && { id: p.id }),
        ...abilityOffer(describe(label, { ...terms, cost: msg('Reveal and trash') }), clicks, msg('{0}₡', credits)),
        exec: function* () {
          return yield* expending.resolve({ g, p, revealed: false }, g.fund(side, credits, { clicks, reason: 'expend' }))
        },
      }]
    },
  }
}
