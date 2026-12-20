import { ask, cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { canDerez, immuneToTrash, printed } from '../../pieces.ts'
import { tagCount } from '../../requirements.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { derez } from '../shared/extras.ts'

const needsRez = (g: Game) => g.installed('corp').some(t => t.rezzed) ? undefined : 'unavailable'
// The opponent can count facedown cards, but cannot see which ones are eligible.
const needsFacedownArchives = (g: Game) => g.corp.discard.some(t => !t.faceup) ? undefined : 'unavailable'
const azef = { base: 2, type: 'meat' } as const
const azefTargets = (g: Game, p: Piece) => g.installed('corp').filter(t => t !== p && !immuneToTrash(t))

export const agendaCards: Record<string, Definition> = {
  elivagar_bifurcation: {
    score: orderAs(needsRez, function* (g, p) {
      return yield* elivagarDerezTarget({ g, p })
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
      return yield* regenesisScoreAgendaTarget({ g, p })
    }),
  },
  artificial_cryptocrash: {
    score: function* (g) {
      g.gain('runner', -7)
    },
  },
  azef_protocol: {
    ai: { scoreDamage: azef, scoreTrashInstalled: true },
    scoreRestriction: (g, p) => azefTargets(g, p).length ? undefined : msg('Requires another installed Corp card.'),
    beforeScore: function* (g, p) {
      return yield* azefTrashCardTarget({ g, p })
    },
    score: function* (g, p) {
      yield* g.damage(azef.base, azef.type, p)
    },
  },
  ontological_dependence: { requirement: (g) => -g.runner.core },
  hybrid_release: {
    score: orderAs(needsFacedownArchives, function* (g, p) {
      return yield* hybridInstallTarget({ g, p })
    }),
  },
  freedom_of_information: { ai: { advancement: 'discountPerTag' }, requirement: (g) => -tagCount(g) },
  post_truth_dividend: {
    ai: { optionalDraw: 1 },
    score: function* (g, p) {
      return yield* postTruthDrawConfirm({ g, p })
    },
  },
  regulatory_capture: { requirement: (g) => -Math.min(g.corp.badPub + g.mod('extraBadPub'), 4) },
  kimberlite_field: {
    score: orderAs(needsRez, function* (g, p) {
      return yield* kimberliteTrashCorpCardTarget({ g, p })
    }),
  },
}

const elivagarDerezTarget = ask({ card: 'elivagar_bifurcation', choose: 'card-to-derez' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Derez a card'),
    g.installed('corp').filter(canDerez),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) yield* derez(g, t)
  })

const regenesisScoreAgendaTarget = ask({ card: 'regenesis', choose: 'facedown-agenda-to-score' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Add an agenda to your score area'),
    g.corp.discard.filter((t) => t.card.type === 'agenda' && !t.faceup),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) g.addToScore(t)
  })

const azefTrashCardTarget = ask({ card: 'azef_protocol', choose: 'card-to-trash-as-scoring-cost' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Trash another installed card to score'),
    azefTargets(g, p),
    false,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g }, answer): Flow {
    yield* g.trashAsCost(answer!)
  })

const hybridInstallTarget = ask({ card: 'hybrid_release', choose: 'facedown-card-to-install' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install from Archives'),
    g.corp.discard.filter((q) => !q.faceup && g.canInstall(q)),
    true,
    p,
    { installDiscount: 0 },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.install(t)
  })

const postTruthDrawConfirm = ask({ card: 'post_truth_dividend', choose: 'draw-cards' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Draw a card?'), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw('corp', 1)
  })

const kimberliteTrashCorpCardTarget = ask({ card: 'kimberlite_field', choose: 'rezzed-card-to-trash' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Trash one of your rezzed cards?'),
    g.installed('corp').filter(t => t.rezzed && !immuneToTrash(t)),
    true,
    p,
    {
      purpose: 'trash',
      hint: msg('Then trash a Runner card. Its printed install cost can’t exceed your card’s printed rez cost.'),
      visibleVerb: 'limitCost',
      declineLabel: 'Trash nothing',
    },
  ),
  function* ({ g, p }, q): Flow {
    if (!q) return
    return yield* kimberliteFieldRule.resolve({ g, p, q }, g.trash(q))
  })

const kimberliteFieldRule = cardRule('kimberlite_field', function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    return yield* kimberliteTrashRunnerCardTarget({ g, p, q })
  }, child => child.trash)

const kimberliteTrashRunnerCardTarget = ask({ card: 'kimberlite_field', choose: 'runner-card-to-trash' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.pick(
    'corp',
    msg('Trash a Runner card costing {0}₡ or less', q.card.cost ?? 0),
    g.rig.filter((t) => (printed(t)?.cost ?? Infinity) <= (q.card.cost ?? 0)),
    false,
    p,
    { purpose: 'trash' },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.trash(t)
  })
