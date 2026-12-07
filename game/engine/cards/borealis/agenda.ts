import { after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { printed } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import { derez } from '../shared/extras.ts'

const needsRez = (g: Game) => g.installed('corp').some(t => t.rezzed) ? undefined : 'unavailable'
// The opponent can count facedown cards, but cannot see which ones are eligible.
const needsFacedownArchives = (g: Game) => g.corp.discard.some(t => !t.faceup) ? undefined : 'unavailable'

export const agendaCards: Record<string, Definition> = {
  elivagar_bifurcation: {
    score: orderAs(needsRez, function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Derez a card'),
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
      ), elivagarDerez, { g })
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
      return yield* follow(g.pick(
        'corp',
        msg('Add an agenda to your score area'),
        g.corp.discard.filter((t) => t.card.type === 'agenda' && !t.faceup),
        true,
        p,
      ), regenesisScoreAgenda, { g })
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
      return yield* follow(g.pick(
          'corp',
          msg('Trash another installed card to score'),
          g.installed('corp').filter((t) => t !== p),
          false,
          p,
          { purpose: 'trash' },
        ), azefTrashCard, { g })
    },
    score: function* (g, p) {
      yield* g.damage(2, 'meat', p)
    },
  },
  ontological_dependence: { requirement: (g) => -g.runner.core },
  hybrid_release: {
    score: orderAs(needsFacedownArchives, function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Install from Archives'),
        g.corp.discard.filter((q) => !q.faceup && g.canInstall(q)),
        true,
        p,
        { installDiscount: 0 },
      ), hybridInstall, { g })
    }),
  },
  freedom_of_information: { ai: { advancement: 'discountPerTag' }, requirement: (g) => -g.runner.tags },
  post_truth_dividend: {
    score: function* (g, p) {
      return yield* follow(g.yes('corp', msg('Draw a card?'), p, 'draw'), postTruthDraw, { g })
    },
  },
  regulatory_capture: { requirement: (g) => -Math.min(g.corp.badPub, 4) },
  kimberlite_field: {
    score: orderAs(needsRez, function* (g, p) {
      return yield* follow(g.pick(
        'corp',
        msg('Trash one of your rezzed cards?'),
        g.installed('corp').filter((t) => t.rezzed),
        true,
        p,
        {
          purpose: 'trash',
          hint: msg('Then trash a Runner card. Its printed install cost can’t exceed your card’s printed rez cost.'),
          visibleVerb: 'limitCost',
          declineLabel: 'Trash nothing',
        },
      ), kimberliteTrashCorpCard, { g, p })
    }),
  },
}

const elivagarDerez = after('elivagar_bifurcation', 'derez',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* derez(g, t)
  })

const regenesisScoreAgenda = after('regenesis', 'score-agenda',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) g.addToScore(t)
  })

const azefTrashCard = after('azef_protocol', 'trash-card',
  function* ({ g }: { g: Game }, answer: Piece | undefined): Flow {
    yield* g.trash(answer!)
  })

const hybridInstall = after('hybrid_release', 'install',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.install(t)
  })

const postTruthDraw = after('post_truth_dividend', 'draw',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.draw('corp', 1)
  })

const kimberliteTrashCorpCard = after('kimberlite_field', 'trash-corp-card',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (!q) return
    return yield* follow(g.trash(q), kimberliteChooseRunnerCard, { g, p, q })
  })

const kimberliteChooseRunnerCard = after('kimberlite_field', 'choose-runner-card',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    return yield* follow(g.pick(
      'corp',
      msg('Trash a Runner card costing {0}₡ or less', q.card.cost ?? 0),
      g.rig.filter((t) => (printed(t)?.cost ?? Infinity) <= (q.card.cost ?? 0)),
      false,
      p,
      { purpose: 'trash' },
    ), kimberliteTrashRunnerCard, { g })
  })

const kimberliteTrashRunnerCard = after('kimberlite_field', 'trash-runner-card',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.trash(t)
  })
