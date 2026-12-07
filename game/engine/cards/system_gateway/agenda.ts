import { after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { shuffleIntoRD, trashFromHand } from '../shared/selection.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { gain, ice, tag, trashRunner } from '../shared/gateway.ts'

const both = (f: Effect): Definition => ({ score: f, steal: f })

const unrezzed = (g: Game) => ice(g).filter(c => !c.rezzed)
const rezzing = orderAs(g => unrezzed(g).length ? undefined : 'unavailable', function* (g, p) {
  return yield* follow(g.pick(
    'corp',
    msg('Rez a piece of ice for free?'),
    unrezzed(g),
    true,
    p,
  ), systemGatewayAgendaRezzingAfterPick, { g })
})

const orbitalDamage = 4

export const agendaCards: Record<string, Definition> = {
  luminal_transubstantiation: {
    score: orderAs('fixed', function* (g, p) {
      g.changeClicks('corp', 3, p)
      g.flags.noScore = 1
    }),
  },
  longevity_serum: {
    orderText: { score: msg('Trash any cards from HQ, then shuffle up to 3 from Archives into R&D.') },
    score: function* (g, p) {
      return yield* follow(trashFromHand(g, p, Infinity, {
        optional: true, hint: msg('Next, shuffle up to {0} cards from Archives into R&D, including cards you trash now.', 3),
      }), longevitySerumScoreAfterTrashFromHand, { g, p })
    },
  },
  tomorrows_headline: both(tag),
  above_the_law: { score: trashRunner(['resource'], true) },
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
      return yield* follow(g.yes('corp', msg('Draw {0} cards?', 2), p, 'draw'), superconductingHubScoreAfterYes, { g })
    },
    mod: { handSize: () => 2 },
  },
}

const systemGatewayAgendaRezzingAfterPick = after('system_gateway-agenda', 'rezzing-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.rez(t, Infinity)
  })

const longevitySerumScoreAfterTrashFromHand = after('longevity_serum', 'score-after-trash-from-hand',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* shuffleIntoRD(g, p, 'discard', 3, { optional: true })
  })

const superconductingHubScoreAfterYes = after('superconducting_hub', 'score-after-yes',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.draw('corp', 2)
  })
