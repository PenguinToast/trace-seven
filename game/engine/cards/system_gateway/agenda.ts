import { orderAs, type Definition, type Effect, type Game } from '../../api.ts'
import { gain, ice, tag, toDeck, trashRunner } from '../shared/gateway.ts'

const both = (f: Effect): Definition => ({ score: f, steal: f })

const unrezzed = (g: Game) => ice(g).filter(c => !c.rezzed)
const rezzing = orderAs(g => unrezzed(g).length ? undefined : 'noTargets', function* (g, p) {
  const t = yield* g.pick(
    'corp',
    'Rez a piece of ice for free?',
    unrezzed(g),
    true,
    p,
  )
  if (t) yield* g.rez(t, Infinity)
})

export const agendaCards: Record<string, Definition> = {
  luminal_transubstantiation: {
    score: orderAs('fixed', function* (g) {
      g.corp.clicks += 3
      g.flags.noScore = 1
    }),
  },
  longevity_serum: {
    score: function* (g, p) {
      while (g.corp.hand.length) {
        const t = yield* g.pick('corp', 'Trash a card from HQ?', g.corp.hand, true, p, { purpose: 'trash' })
        if (!t) break
        yield* g.trash(t)
      }
      yield* toDeck('discard', 3)(g, p)
    },
  },
  tomorrows_headline: both(tag),
  above_the_law: { score: trashRunner(['resource'], true) },
  offworld_office: { score: gain(7) },
  orbital_superiority: {
    score: function* (g, p) {
      if (g.runner.tags) yield* g.damage(4, 'meat', p)
      else yield* g.tag(1)
    },
  },
  send_a_message: both(rezzing),
  superconducting_hub: {
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Draw 2 cards?', p, 'draw')) yield* g.draw('corp', 2)
    },
    mod: { handSize: () => 2 },
  },
}
