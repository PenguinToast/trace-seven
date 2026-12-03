import { shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { orderAs, type Definition, type Effect, type Game } from '../../api.ts'
import { gain, ice, tag, trashRunner } from '../shared/gateway.ts'

const both = (f: Effect): Definition => ({ score: f, steal: f })

const unrezzed = (g: Game) => ice(g).filter(c => !c.rezzed)
const rezzing = orderAs(g => unrezzed(g).length ? undefined : 'unavailable', function* (g, p) {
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
    score: orderAs('fixed', function* (g, p) {
      g.changeClicks('corp', 3, p)
      g.flags.noScore = 1
    }),
  },
  longevity_serum: {
    orderText: { score: 'Trash any cards from HQ, then shuffle up to 3 from Archives into R&D.' },
    score: function* (g, p) {
      yield* trashFromHand(g, p, Infinity, {
        optional: true, hint: 'Next, shuffle up to 3 cards from Archives into R&D, including cards you trash now.',
      })
      yield* shuffleIntoRD(g, p, 'discard', 3, { optional: true })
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
    scoreEffect: 'corp',
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Draw 2 cards?', p, 'draw')) yield* g.draw('corp', 2)
    },
    mod: { handSize: () => 2 },
  },
}
