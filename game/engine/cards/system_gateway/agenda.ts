import { ask, after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game } from '../../api.ts'
import { gain, ice, tag, trashRunner } from '../shared/gateway.ts'

const both = (f: Effect): Definition => ({ score: f, steal: f })

const unrezzed = (g: Game) => ice(g).filter(c => !c.rezzed)
const rezzing = orderAs(g => unrezzed(g).length ? undefined : 'unavailable', function* (g, p) {
  return yield* sendAMessageIce({ g, p })
})

const orbitalDamage = 4
const trashThenRecycle = 3

export const agendaCards: Record<string, Definition> = {
  luminal_transubstantiation: {
    score: orderAs('fixed', function* (g, p) {
      g.changeClicks('corp', 3, p)
      g.flags.noScore = 1
    }),
  },
  longevity_serum: {
    ai: { trashThenRecycle },
    orderText: { score: msg('Trash any cards from HQ, then shuffle up to 3 from Archives into R&D.') },
    score: function* (g, p) {
      return yield* follow(serumTrash({ g, p }), serumRecycleArchives, { g, p })
    },
  },
  tomorrows_headline: both(tag),
  above_the_law: { score: trashRunner('above_the_law', ['resource'], true) },
  offworld_office: { score: gain(7) },
  orbital_superiority: {
    ai: { tagDamage: { max: orbitalDamage, onScore: true } },
    score: function* (g, p) {
      if (g.runner.tags) yield* g.damage(orbitalDamage, 'meat', p)
      else yield* g.tag(1)
    },
  },
  send_a_message: both(rezzing),
  superconducting_hub: {
    scoreEffect: 'corp',
    score: function* (g, p) {
      return yield* superconductingHubDraw({ g, p })
    },
    mod: { handSize: () => 2 },
  },
}

const sendAMessageIce = ask({ card: 'send_a_message', choose: 'rez-ice-for-free' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Rez a piece of ice for free?'),
    unrezzed(g),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.rez(t, Infinity)
  })

const serumRecycleArchives = after({ card: 'longevity_serum', do: 'shuffle-archives-into-rd', limit: trashThenRecycle, optional: true },
  function* ({ g, p }: CardContext): Flow {
    yield* serumRecycle({ g, p })
  })

const superconductingHubDraw = ask({ card: 'superconducting_hub', choose: 'draw', side: 'corp', amount: 2 },
  ({ g, p }: CardContext) => g.yes('corp', msg('Draw {0} cards?', 2), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw('corp', 2)
  })

const serumTrash = trashFromHand('longevity_serum', () => ({
  count: Infinity, optional: true, hint: msg('Next, shuffle up to {0} cards from Archives into R&D, including cards you trash now.', trashThenRecycle),
}))

const serumRecycle = shuffleIntoRD('longevity_serum', 'discard', () => ({ count: trashThenRecycle, optional: true }))
