import { ask, cardRule } from '../../effects.ts'
import { creditMessage, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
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
  return yield* swapFirstTarget({ g, p })
})

export const identityCards: Record<string, Definition> = {
  rene_loup_arcemont_party_animal: {
    turnLimits: [turnLimit('Access trash bonus', g => g.flags.accessTrash)],
    when: { accessTrash: (g) => g.flags.accessTrash === 1 },
    on: {
      accessTrash: orderAs('runnerDraw', function* (g, p) {
        return yield* reneLoupArcemontPartyAnimalRule.resolve({ g }, gain(1)(g, p))
      }),
    },
  },
  zahya_sadeghi_versatile_smuggler: {
    turnLimits: [turnLimit('Access credits')],
    when: { runEnd: (g, p) => once(g, p) && !!g.run?.accessed && ['rd', 'hq'].includes(g.run.server) },
    on: {
      runEnd: function* (g, p) {
        const amount = g.run!.accessed
        return yield* zahyaCredits({ g, p, amount })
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
        return yield* precisionDesignRecovery({ g, p })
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
        return yield* realityPlusReward({ g, p })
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

const swapFirstTarget = ask({ card: 'tao_salonga_telepresence_magician', choose: 'first-ice-to-swap' },
  ({ g, p }: CardContext) => {
    const targets = swapChoices(g).targets
    return g.pick(
      'runner',
      msg('Swap two pieces of ice?'),
      targets,
      true,
      p,
    )
  },
  function* ({ g, p }, firstIce): Flow {
    if (firstIce) return yield* swapPartnerTarget({ g, p, firstIce })
  })

const reneLoupArcemontPartyAnimalRule = cardRule('rene_loup_arcemont_party_animal', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', 1)
})

const zahyaCredits = ask({ card: 'zahya_sadeghi_versatile_smuggler', choose: 'gain-access-credits' },
  ({ g, p, amount }: CardContext & { amount: number }) => g.yes('runner', msg('Use Zahya to gain {0}? Once per turn.', creditMessage(amount)), p),
  function* ({ g, p, amount }, answer): Flow {
    if (answer) {
      p.marks.used = g.serial
      yield* gain(amount)(g, p)
    }
  })

const precisionDesignRecovery = ask({ card: 'haas_bioroid_precision_design', choose: 'return-from-archives-to-hq' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Return a card from Archives to HQ?'),
    g.corp.discard,
    true,
    p,
    { purpose: 'recover' },
  ),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'hand')
  })

const realityPlusReward = ask({ card: 'nbn_reality_plus', choose: 'credits-or-cards' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Reality Plus'),
    [
      { value: 'gain', ...labeled(msg('Gain 2 credits')) },
      { value: 'draw', ...labeled(msg('Draw 2 cards')) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer)
      yield* g.draw('corp', 2)
    else yield* gain(2)(g, p)
  })

const swapPartnerTarget = ask({ card: 'tao_salonga_telepresence_magician', choose: 'second-ice-to-swap' },
  ({ g, p, firstIce }: CardContext & { firstIce: Piece }) =>
    g.pick('runner', msg('Choose another piece of ice'), swapChoices(g).choices(firstIce), false, p),
  function* ({ g, firstIce }, secondIce): Flow {
    if (secondIce) swapIce(g, firstIce, secondIce, 'runner')
  })
