import { after, follow } from '../../effects.ts'
import { creditMessage, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs, registry } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { gain, ice, once, ownerTurn } from '../shared/gateway.ts'
import { swapIce } from '../shared/ice.ts'

const swapPool = (g: Game) => [
  ...ice(g),
  ...g.corp.other.filter((t) => t.zone === 'installed' && t.card.type === 'ice' && t.host),
]

function swapChoices(g: Game) {
  const pool = swapPool(g)
  const fits = (t: Piece, dest: Piece) =>
    !dest.host || (t.rezzed && registry[dest.host.id].mod?.canHostIce?.(g, dest.host, t))
  const partner = (t: Piece) => (q: Piece) => t !== q && fits(t, q) && fits(q, t)
  return { choices: (t: Piece) => pool.filter(partner(t)), targets: pool.filter(t => pool.some(partner(t))) }
}

const swap: Effect = orderAs(g => swapChoices(g).targets.length ? undefined : 'unavailable', function* (g, p) {
  const { targets } = swapChoices(g)
  return yield* follow(g.pick(
    'runner',
    msg('Swap two pieces of ice?'),
    targets,
    true,
    p,
  ), swapFirst, { g, p })
})

export const identityCards: Record<string, Definition> = {
  rene_loup_arcemont_party_animal: {
    turnLimits: [turnLimit('Access trash bonus', g => g.flags.accessTrash)],
    when: { accessTrash: (g) => g.flags.accessTrash === 1 },
    on: {
      accessTrash: orderAs('runnerDraw', function* (g, p) {
        return yield* follow(gain(1)(g, p), reneLoupArcemontPartyAnimalOnAccessTrashAfterGain1, { g })
      }),
    },
  },
  zahya_sadeghi_versatile_smuggler: {
    turnLimits: [turnLimit('Access credits')],
    when: { runEnd: (g, p) => once(g, p) && !!g.run?.accessed && ['rd', 'hq'].includes(g.run.server) },
    on: {
      runEnd: function* (g, p) {
        const n = g.run!.accessed
        return yield* follow(g.yes('runner', msg('Use Zahya to gain {0}? Once per turn.', creditMessage(n)), p), zahyaSadeghiVersatileSmugglerOnRunEndAfterYes, { g, p, n })
      },
    },
  },
  tao_salonga_telepresence_magician: { on: { score: swap, steal: swap } },
  haas_bioroid_precision_design: {
    orderText: { score: g => g.corp.discard.length
      ? msg('May return 1 card from Archives to HQ.') : msg('Archives is empty. Resolving now returns nothing.') },
    mod: { handSize: () => 1 },
    on: {
      score: orderAs(g => g.corp.discard.length ? 'recover' : 'unavailable', function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Return a card from Archives to HQ?'),
          g.corp.discard,
          true,
          p,
          { purpose: 'recover' },
        ), haasBioroidPrecisionDesignOnScoreAfterPick, { g })
      }),
    },
  },
  jinteki_restoring_humanity: {
    when: { turnEnd: (g, p) => ownerTurn(g, p) && g.corp.discard.some((q) => !q.faceup) },
    on: { turnEnd: gain(1) },
  },
  nbn_reality_plus: {
    turnLimits: [turnLimit('Tag bonus', g => g.flags.tagged)],
    when: { tag: (g) => g.flags.tagged === 1 },
    on: {
      tag: function* (g, p) {
        return yield* follow(g.choose(
            'corp',
            msg('Reality Plus'),
            [
              { value: 'gain', ...labeled(msg('Gain 2 credits')) },
              { value: 'draw', ...labeled(msg('Draw 2 cards')) },
            ],
            p,
            'mode',
          ), nbnRealityPlusOnTagAfterChoose, { g, p })
      },
    },
  },
  weyland_consortium_built_to_last: {
    when: { advance: (g, p, t) => t?.counters.advancement === 1 },
    on: { advance: gain(2) },
  },
  the_catalyst_convention_breaker: {},
  the_syndicate_profit_over_principle: {},
}

const swapFirst = after('swap-ice', 'first',
  function* ({ g, p }: { g: Game; p: Piece }, a: Piece | undefined): Flow {
    if (!a) return
    const pick = g.pick('runner', msg('Choose another piece of ice'), swapChoices(g).choices(a), false, p)
    return yield* follow(pick, swapPartner, { g, a })
  })

const reneLoupArcemontPartyAnimalOnAccessTrashAfterGain1 = after('rene_loup_arcemont_party_animal', 'on-access-trash-after-gain1',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw('runner', 1)
  })

const zahyaSadeghiVersatileSmugglerOnRunEndAfterYes = after('zahya_sadeghi_versatile_smuggler', 'on-run-end-after-yes',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, answer: boolean): Flow {
    if (answer) {
      p.marks.used = g.serial
      yield* gain(n)(g, p)
    }
  })

const haasBioroidPrecisionDesignOnScoreAfterPick = after('haas_bioroid_precision_design', 'on-score-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) g.move(t, 'hand')
  })

const nbnRealityPlusOnTagAfterChoose = after('nbn_reality_plus', 'on-tag-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    if (answer)
      yield* g.draw('corp', 2)
    else yield* gain(2)(g, p)
  })

const swapPartner = after('swap-ice', 'partner',
  function* ({ g, a }: { g: Game; a: Piece }, b?: Piece): Flow {
    if (b) swapIce(g, a, b, 'runner')
  })
