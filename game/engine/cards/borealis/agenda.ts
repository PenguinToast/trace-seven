import { msg } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { orderAs, type Definition, type Game } from '../../api.ts'
import { derez } from '../shared/extras.ts'

const needsRez = (g: Game) => g.installed('corp').some(t => t.rezzed) ? undefined : 'unavailable'
// The opponent can count facedown cards, but cannot see which ones are eligible.
const needsFacedownArchives = (g: Game) => g.corp.discard.some(t => !t.faceup) ? undefined : 'unavailable'

export const agendaCards: Record<string, Definition> = {
  elivagar_bifurcation: {
    score: orderAs(needsRez, function* (g, p) {
      const t = yield* g.pick(
        'corp',
        msg('Derez a card'),
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
      )
      if (t) yield* derez(g, t)
    }),
  },
  midnight_3_arcology: {
    score: function* (g) {
      g.flags.skipDiscard = 1
      yield* g.draw('corp', 3)
    },
  },
  blood_in_the_water: { ai: { advancement: 'grip' }, requirement: (g) => g.runner.hand.length },
  regenesis: {
    score: orderAs(g => g.flags.addedArchives ? 'inert' : needsFacedownArchives(g), function* (g, p) {
      if (g.flags.addedArchives) return
      const t = yield* g.pick(
        'corp',
        msg('Add an agenda to your score area'),
        g.corp.discard.filter((t) => t.card.type === 'agenda' && !t.faceup),
        true,
        p,
      )
      if (t) g.addToScore(t)
    }),
  },
  artificial_cryptocrash: {
    score: function* (g) {
      g.gain('runner', -7)
    },
  },
  azef_protocol: {
    canScore: (g) => g.installed('corp').length > 1,
    beforeScore: function* (g, p) {
      yield* g.trash(
        (yield* g.pick(
          'corp',
          msg('Trash another installed card to score'),
          g.installed('corp').filter((t) => t !== p),
          false,
          p,
          { purpose: 'trash' },
        ))!,
      )
    },
    score: function* (g, p) {
      yield* g.damage(2, 'meat', p)
    },
  },
  ontological_dependence: { requirement: (g) => -g.runner.core },
  hybrid_release: {
    score: orderAs(needsFacedownArchives, function* (g, p) {
      const t = yield* g.pick(
        'corp',
        msg('Install from Archives'),
        g.corp.discard.filter((q) => !q.faceup && g.canInstall(q)),
        true,
        p,
        { installDiscount: 0 },
      )
      if (t) yield* g.install(t)
    }),
  },
  freedom_of_information: { ai: { advancement: 'discountPerTag' }, requirement: (g) => -g.runner.tags },
  post_truth_dividend: {
    score: function* (g, p) {
      if (yield* g.yes('corp', msg('Draw a card?'), p, 'draw')) yield* g.draw('corp', 1)
    },
  },
  regulatory_capture: { requirement: (g) => -Math.min(g.corp.badPub, 4) },
  kimberlite_field: {
    score: orderAs(needsRez, function* (g, p) {
      const q = yield* g.pick(
        'corp',
        msg('Trash one of your rezzed cards?'),
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
        {
          purpose: 'trash',
          hint: msg('Then trash a Runner card. Its printed install cost can’t exceed your card’s printed rez cost.'),
          visibleVerb: q => msg('Limit {0}₡', q.card.cost ?? 0),
          declineLabel: 'Trash nothing',
        },
      )
      if (!q) return
      yield* g.trash(q)
      const t = yield* g.pick(
        'corp',
        msg('Trash a Runner card costing {0}₡ or less', q.card.cost ?? 0),
        g.rig.filter((t) => (printed(t)?.cost ?? Infinity) <= (q.card.cost ?? 0)),
        false,
        p,
        { purpose: 'trash' },
      )
      if (t) yield* g.trash(t)
    }),
  },
}
