import { creditText } from '../../pieces.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { orderAs, registry } from '../../api.ts'
import { gain, ice, once, ownerTurn } from '../shared/gateway.ts'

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
    'Swap two pieces of ice?',
    targets,
    true,
    p,
  )
  if (!a) return
  const b = (yield* g.pick('runner', 'Choose another piece of ice', choices(a), false, p))!
  if (a.host || b.host) {
    const row = (t: Piece) => (t.host ? g.corp.other : g.servers.find((s) => s.id === t.server)!.ice)
    const x = row(a),
      i = x.indexOf(a),
      y = row(b),
      j = y.indexOf(b)
    x[i] = b
    y[j] = a
    const host = a.host,
      server = a.server
    a.host = b.host
    a.server = b.server
    b.host = host
    b.server = server
    g.log('Runner swaps hosted ice')
    return
  }
  const sa = g.servers.find((s) => s.id === a.server)!,
    sb = g.servers.find((s) => s.id === b.server)!
  const ai = sa.ice.indexOf(a),
    bi = sb.ice.indexOf(b)
  sa.ice[ai] = b
  sb.ice[bi] = a
  a.server = sb.id
  b.server = sa.id
  const r = g.run
  if (r?.phase === 'encounter-ice' && !r.flags.forcedDepth && (r.ice === a || r.ice === b)) {
    r.server = r.ice.server!
    r.position = 1 + (r.ice === a ? bi : ai)
    r.flags.followsIce = 1
  }
  g.log('Runner swaps ice · ' + sa.label + ' / ' + sb.label)
})

export const identityCards: Record<string, Definition> = {
  rene_loup_arcemont_party_animal: {
    when: { accessTrash: (g) => g.flags.accessTrash === 1 },
    on: {
      accessTrash: orderAs('runnerDraw', function* (g, p) {
        yield* gain(1)(g, p)
        yield* g.draw('runner', 1)
      }),
    },
  },
  zahya_sadeghi_versatile_smuggler: {
    when: { runEnd: (g, p) => once(g, p) && !!g.run?.accessed && ['rd', 'hq'].includes(g.run.server) },
    on: {
      runEnd: function* (g, p) {
        const n = g.run!.accessed
        if (yield* g.yes('runner', 'Use Zahya to gain ' + creditText(n) + '? Once per turn.', p)) {
          p.marks.used = g.serial
          yield* gain(n)(g, p)
        }
      },
    },
  },
  tao_salonga_telepresence_magician: { on: { score: swap, steal: swap } },
  haas_bioroid_precision_design: {
    orderText: { score: g => g.corp.discard.length
      ? 'May return 1 card from Archives to HQ.' : 'Archives is empty. Resolving now returns nothing.' },
    mod: { handSize: () => 1 },
    on: {
      score: orderAs(g => g.corp.discard.length ? 'recover' : 'unavailable', function* (g, p) {
        const t = yield* g.pick(
          'corp',
          'Return a card from Archives to HQ?',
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
    when: { tag: (g) => g.flags.tagged === 1 },
    on: {
      tag: function* (g, p) {
        if (
          yield* g.choose(
            'corp',
            'Reality Plus',
            [
              { value: 'gain', label: 'Gain 2 credits' },
              { value: 'draw', label: 'Draw 2 cards' },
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
