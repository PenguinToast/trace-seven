import { creditMessage, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { orderAs, registry } from '../../api.ts'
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
  const { choices, targets } = swapChoices(g)
  const a = yield* g.pick(
    'runner',
    msg('Swap two pieces of ice?'),
    targets,
    true,
    p,
  )
  if (!a) return
  const b = (yield* g.pick('runner', msg('Choose another piece of ice'), choices(a), false, p))!
  swapIce(g, a, b, 'runner')
})

export const identityCards: Record<string, Definition> = {
  rene_loup_arcemont_party_animal: {
    turnLimits: [turnLimit('Access trash bonus', g => g.flags.accessTrash)],
    when: { accessTrash: (g) => g.flags.accessTrash === 1 },
    on: {
      accessTrash: orderAs('runnerDraw', function* (g, p) {
        yield* gain(1)(g, p)
        yield* g.draw('runner', 1)
      }),
    },
  },
  zahya_sadeghi_versatile_smuggler: {
    turnLimits: [turnLimit('Access credits')],
    when: { runEnd: (g, p) => once(g, p) && !!g.run?.accessed && ['rd', 'hq'].includes(g.run.server) },
    on: {
      runEnd: function* (g, p) {
        const n = g.run!.accessed
        if (yield* g.yes('runner', msg('Use Zahya to gain {0}? Once per turn.', creditMessage(n)), p)) {
          p.marks.used = g.serial
          yield* gain(n)(g, p)
        }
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
        const t = yield* g.pick(
          'corp',
          msg('Return a card from Archives to HQ?'),
          g.corp.discard,
          true,
          p,
          { purpose: 'recover' },
        )
        if (t) g.move(t, 'hand')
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
        if (
          yield* g.choose(
            'corp',
            msg('Reality Plus'),
            [
              { value: 'gain', ...labeled(msg('Gain 2 credits')) },
              { value: 'draw', ...labeled(msg('Draw 2 cards')) },
            ],
            p,
            'mode',
          )
        )
          yield* g.draw('corp', 2)
        else yield* gain(2)(g, p)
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
