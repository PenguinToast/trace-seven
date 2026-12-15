import { activated } from '../../activated.ts'
import { needCredits } from '../../requirements.ts'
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

export function expend(terms: Omit<ActionTerms, 'cost'>, effect: Effect, options?: { label: Message; need: (g: Game) => Message | undefined }): Definition {
  const offer = abilityOffer({ ...terms, cost: msg('Reveal and trash') }, clicks, msg('{0}₡', credits)).terms!
  return {
    expend: effect,
    handAbilities: activated({
      clicks, side: 'corp', kind: 'expend', terms: offer,
      need: (g, p) => options?.need(g)
        ?? needCredits(credits, p.card.type === 'agenda' ? g.corp.credits : g.money('corp')),
    }, (g, p, side) => {
      const agenda = p.card.type === 'agenda'
      const title = cardName(p)
      const label = options?.label ?? (agenda
        ? joinMessages([msg('Reveal and trash {0}', title), msg('{0}₡', credits)])
        : msg('Expend {0} for 1 credit', title))
      return [{
        kind: 'expend',
        card: p.uid,
        ...(!agenda && { id: p.id }),
        ...describe(label, offer),
        exec: function* () {
          return yield* expending.resolve({ g, p, revealed: false }, g.fund(side, credits, { clicks, reason: 'expend' }))
        },
      }]
    }),
  }
}
