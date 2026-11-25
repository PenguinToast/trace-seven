import * as runnerTiming from './shared/runnerTiming.ts'
import * as corpTiming from './shared/corpTiming.ts'
import type { Definition, Effect, Value, Piece, Game } from '../api.ts'

import { registry, duringRun, canBreak } from '../api.ts'

const gain = (n: number): Effect =>
  function* (g, p) {
    g.gain(p.owner, n)
    g.log(p.card.title + ' · gain ' + n + ' credits')
  }

const end: Effect = function* (g) {
  g.endRun()
}

const tag: Effect = function* (g) {
  yield* g.tag(1)
}

const both = (f: Effect): Definition => ({ score: f, steal: f })

const central = (server?: string) => ['hq', 'rd', 'archives'].includes(server ?? '')

const ice = (g: Game) => g.servers.flatMap((s) => s.ice)

const opponentTurn = (g: Game, p: Piece) => g.active !== p.owner

const ownerTurn = (g: Game, p: Piece) => !opponentTurn(g, p)

const attacked = (g: Game, p: Piece) => !g.run?.ended && g.run?.server === p.server

const source = (g: Game, p: Piece) => g.run?.source === p

const add = (p: Piece, key: string, n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

const once = (g: Game, p: Piece) => p.marks.used !== g.serial

const click =
  (label: string, exec: Effect, allowed = (g: Game, p: Piece) => true): Definition['abilities'] =>
  (g, p, side, phase) =>
    phase === 'action' && side === p.owner && g[side].clicks > 0 && allowed(g, p)
      ? [
          {
            kind: 'ability',
            label,
            exec: function* () {
              g[side].clicks--
              p.marks.used = g.serial
              yield* exec(g, p)
            },
          },
        ]
      : []

const take = (n: number, empty = false): Effect =>
  function* (g, p) {
    const amount = Math.min(n, p.counters.credit || 0)
    add(p, 'credit', -amount)
    yield* gain(amount)(g, p)
    if (empty && !p.counters.credit) yield* g.trash(p)
  }

const load = (n: number): Effect =>
  function* (g, p) {
    add(p, 'credit', n)
  }

const trashPair: Effect = function* (g, p) {
  const side = p.owner,
    label = side === 'corp' ? 'Trash from HQ' : 'Trash from grip'
  const hand = g[side].hand
  const first = (yield* g.pick(side, label, hand, false, p))!
  const second = (yield* g.pick(
    side,
    label,
    hand.filter((t) => t !== first),
    false,
    p,
  ))!
  yield* g.trashMany([first, second], side)
}

const breakers = (g: Game) => g.rig.filter((t) => t.card.subtypes.includes('icebreaker')).length

const mu = () => 1

const breaker = (
  type: string,
  pumpCost: number,
  pump: number | Value,
  breakCost: number | Value = 1,
  breaks = 1,
  onBreak?: Effect,
): Definition => ({ breaker: { type, pumpCost, pump, breakCost, breaks, onBreak } })

const runEvent = (ids?: string[], bonus = 0): Effect =>
  function* (g, p) {
    const sites = g.servers.filter((s) => !ids || ids.includes(s.id))
    const i = yield* g.choose(
      'runner',
      'Choose a server to run',
      sites.map((s) => ({ value: s.id, label: s.label })),
      p,
    )
    if (bonus) p.counters.credit = bonus
    const flags = Object.fromEntries(sites.map((s) => ['eligible:' + s.id, 1]))
    yield* g.makeRun(sites[i].id, p, { flags })
  }

const bran: Effect = function* (g, p) {
  if (p.zone !== 'installed') return
  const q = yield* g.pick(
    'corp',
    'Install ice inward from Bran for free?',
    [...g.corp.hand, ...g.corp.discard].filter((c) => c.card.type === 'ice'),
    true,
    p,
    { installDiscount: Infinity },
  )
  if (q) yield* g.install(q, p.server, Infinity, g.servers.find((s) => s.id === p.server)!.ice.indexOf(p))
}

const opMoney = (n: number): Definition => ({ play: gain(n) })

const rezzing: Effect = function* (g, p) {
  const t = yield* g.pick(
    'corp',
    'Rez a piece of ice for free?',
    ice(g).filter((c) => !c.rezzed),
    true,
    p,
  )
  if (t) yield* g.rez(t, Infinity)
}

const virus: Effect = function* (g, p) {
  add(p, 'virus')
}

const virusCard = (fx = virus): Definition => ({
  install: fx,
  when: { turnStart: ownerTurn },
  on: { turnStart: fx },
})

const trashRunner = (types: string[], optional = false): Effect =>
  function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Trash an installed Runner card',
      g.rig.filter((q) => types.includes(q.card.type)),
      optional,
      p,
    )
    if (t) yield* g.trash(t)
  }

const toDeck = (zone: 'hand' | 'discard', max: number, optional = true): Effect =>
  function* (g, p) {
    for (let n = 0; n < max; n++) {
      const t = yield* g.pick(
        'corp',
        'Shuffle a card from ' + (zone === 'hand' ? 'HQ' : 'Archives') + ' into R&D?',
        g.corp[zone],
        optional,
        p,
      )
      if (!t) break
      g.move(t, 'deck')
    }
    g.shuffle('corp')
    g.log('Corp shuffles R&D')
  }

const tagUnless = (cost: number): Effect =>
  function* (g, p) {
    if (
      g.money('runner') >= cost &&
      (yield* g.choose(
        'runner',
        'Avoid 1 tag?',
        [
          { value: 'take-tag', label: 'Take 1 tag' },
          { value: 'pay', label: 'Pay ' + cost + ' credits' },
        ],
        p,
      ))
    )
      yield* g.fund('runner', cost)
    else yield* g.tag(1)
  }

const swap: Effect = function* (g, p) {
  const pool = [
    ...ice(g),
    ...g.corp.other.filter((t) => t.zone === 'installed' && t.card.type === 'ice' && t.host),
  ]
  const fits = (t: Piece, dest: Piece) =>
    !dest.host || (t.rezzed && registry[dest.host.id].mod?.canHostIce?.(g, dest.host, t))
  const choices = (t: Piece) => pool.filter((q) => t !== q && fits(t, q) && fits(q, t))
  if (pool.length < 2) return
  const a = yield* g.pick(
    'runner',
    'Swap two pieces of ice?',
    pool.filter((t) => choices(t).length),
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
}

const pantograph: Effect = function* (g, p) {
  yield* gain(1)(g, p)
  const t = yield* g.pick(
    'runner',
    'Install a card from your grip?',
    g.runner.hand.filter((q) => g.canInstall(q)),
    true,
    p,
    { installDiscount: 0 },
  )
  if (t) yield* g.install(t)
}
export const gateway: Record<string, Definition> = {
  the_catalyst_convention_breaker: {},

  the_syndicate_profit_over_principle: {},

  hedge_fund: opMoney(9),

  sure_gamble: opMoney(9),

  government_subsidy: opMoney(15),

  offworld_office: { score: gain(7) },

  send_a_message: both(rezzing),

  superconducting_hub: {
    score: function* (g, p) {
      if (yield* g.yes('corp', 'Draw 2 cards?', p)) yield* g.draw('corp', 2)
    },
    mod: { handSize: () => 2 },
  },

  seamless_launch: {
    canPlay: (g) => [...g.installed('corp'), ...g.rig].some((t) => t.installed !== g.serial),
    play: function* (g, p) {
      const t = yield* g.pick(
        'corp',
        'Place 2 advancement counters',
        [...g.installed('corp'), ...g.rig].filter((t) => t.installed !== g.serial),
        false,
        p,
      )
      if (t) add(t, 'advancement', 2)
    },
  },

  urtica_cipher: {
    advanceable: true,
    access: function* (g, p) {
      if (p.zone === 'installed') yield* g.damage(2 + (p.counters.advancement || 0), 'net', p)
    },
  },

  nico_campaign: {
    rez: load(9),
    when: { turnStart: ownerTurn },
    on: {
      turnStart: function* (g, p) {
        yield* take(3, true)(g, p)
        if (p.zone === 'discard') yield* g.draw('corp', 1)
      },
    },
  },

  regolith_mining_license: { rez: load(15), abilities: click('Take 3 credits', take(3, true)) },

  manegarm_skunkworks: {
    when: { approachServer: attacked },
    on: {
      approachServer: function* (g, p) {
        const labels = [{ value: 'end', label: 'End the run' }]
        if (g.runner.clicks >= 2) labels.push({ value: 'click', label: 'Spend 2 clicks' })
        if (g.money('runner') >= 5) labels.push({ value: 'pay', label: 'Pay 5 credits' })
        const chosen = labels[yield* g.choose('runner', 'Pay to pass Manegarm Skunkworks?', labels, p)]
        if (chosen.value === 'pay') yield* g.fund('runner', 5)
        else if (chosen.value === 'click') g.runner.clicks -= 2
        else g.endRun()
      },
    },
  },

  bran_1_0: { subs: [bran, end, end], iceBreakCost: -1 },

  palisade: { subs: [end], strength: (_g, p) => (central(p.server) ? 0 : 2) },

  tithe: {
    subs: [
      function* (g, p) {
        yield* g.damage(1, 'net', p)
      },
      gain(1),
    ],
  },

  diviner: {
    subs: [
      function* (g, p) {
        const [lost] = yield* g.damage(1, 'net', p)
        if ((lost?.card.cost ?? 0) % 2) g.endRun()
      },
    ],
  },

  karuna: {
    subs: [
      function* (g, p) {
        yield* g.damage(2, 'net', p)
        if (g.run && (yield* g.yes('runner', 'Jack out before the next subroutine?', p))) yield* g.jackOut()
      },
      function* (g, p) {
        yield* g.damage(2, 'net', p)
      },
    ],
  },

  whitespace: {
    subs: [
      function* (g) {
        g.gain('runner', -3)
      },
      function* (g) {
        if (g.runner.credits <= 6) g.endRun()
      },
    ],
  },

  cleaver: breaker('barrier', 2, 1, 1, 2),

  unity: breaker('code gate', 1, breakers),

  carmen: { ...breaker('sentry', 2, 3), cost: (g) => (g.flags.success ? -2 : 0) },

  mayfly: {
    ...breaker('all', 1, 1, 1, 1, function* (g, p) {
      g.run!.flags[p.uid] = 1
    }),
    when: { runEnd: (g, p) => !!g.run!.flags[p.uid] },
    on: {
      runEnd: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },

  creative_commission: {
    play: function* (g, p) {
      yield* gain(5)(g, p)
      if (g.runner.clicks) g.runner.clicks--
    },
  },

  vrcation: {
    play: function* (g) {
      yield* g.draw('runner', 4)
      if (g.runner.clicks) g.runner.clicks--
    },
  },

  overclock: { creditFor: (g, p) => duringRun(g) && source(g, p), play: runEvent(undefined, 5) },

  jailbreak: {
    play: runEvent(['hq', 'rd']),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: {
      success: function* (g) {
        yield* g.draw('runner', 1)
        g.run!.extra++
      },
    },
  },

  tread_lightly: {
    play: runEvent(),
    mod: { rezCost: (g, p, t) => (source(g, p) && t?.card.type === 'ice' ? 3 : 0) },
  },

  docklands_pass: {
    mod: { access: (g) => (g.run?.flags['breaching:hq'] && g.flags['breach:hq'] === 1 ? 1 : 0) },
  },

  pennyshaver: {
    mod: { mu },
    on: { success: load(1) },
    abilities: click('Load 1 and take all credits', function* (g, p) {
      add(p, 'credit')
      yield* take(Infinity)(g, p)
    }),
  },

  red_team: {
    install: load(12),
    when: { success: (g, p) => source(g, p) && !!g.run!.flags['eligible:' + g.run!.server] },
    on: { success: take(3, true) },
    abilities: click(
      'Run a new central · earn 3 cr',
      function* (g, p) {
        yield* runEvent(g.servers.filter((s) => central(s.id) && !g.flags['ran:' + s.id]).map((s) => s.id))(
          g,
          p,
        )
      },
      (g) => g.servers.some((s) => central(s.id) && !g.flags['ran:' + s.id]),
    ),
  },

  telework_contract: { install: load(9), abilities: click('Take 3 credits', take(3, true), once) },

  smartware_distributor: {
    abilities: click('Place 3 credits', load(3)),
    when: { turnStart: (g, p) => ownerTurn(g, p) && !!p.counters.credit },
    on: { turnStart: take(1) },
  },

  verbal_plasticity: { mod: { basicDraw: (g) => (g.flags.basicDraw ? 0 : 1) } },

  above_the_law: { score: trashRunner(['resource'], true) },

  tomorrows_headline: both(tag),

  longevity_serum: {
    score: function* (g, p) {
      while (g.corp.hand.length) {
        const t = yield* g.pick('corp', 'Trash a card from HQ?', g.corp.hand, true, p)
        if (!t) break
        yield* g.trash(t)
      }
      yield* toDeck('discard', 3)(g, p)
    },
  },

  luminal_transubstantiation: {
    score: function* (g) {
      g.corp.clicks += 3
      g.flags.noScore = 1
    },
  },

  orbital_superiority: {
    score: function* (g, p) {
      if (g.runner.tags) yield* g.damage(4, 'meat', p)
      else yield* g.tag(1)
    },
  },

  amaze_amusements: {
    when: { runEnd: (g, p) => g.run?.server === p.server && !!g.run?.stolen },
    on: {
      runEnd: function* (g) {
        yield* g.tag(2)
      },
    },
  },

  anoetic_void: {
    when: { approachServer: (g, p) => attacked(g, p) && g.corp.credits >= 2 && g.corp.hand.length >= 2 },
    on: {
      approachServer: function* (g, p) {
        if (
          !g.run!.ended &&
          g.corp.hand.length >= 2 &&
          g.corp.credits >= 2 &&
          (yield* g.yes('corp', 'End the run for 2 credits and 2 cards from HQ?', p))
        ) {
          yield* g.fund('corp', 2)
          yield* trashPair(g, p)
          g.endRun()
        }
      },
    },
  },

  malapert_data_vault: {
    when: { score: (_g, p, t) => !!t?.marks['from:' + p.server] },
    on: {
      score: function* (g, p) {
        if (yield* g.yes('corp', 'Search R&D for a non-agenda?', p)) {
          const q = yield* g.pick(
            'corp',
            'Reveal 1 non-agenda',
            g.corp.deck.filter((x) => x.card.type !== 'agenda'),
            true,
            p,
          )
          if (q) {
            g.revealCards('corp', [q])
            g.move(q, 'hand')
          }
          g.shuffle('corp')
        }
      },
    },
  },

  clearinghouse: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    when: { turnStart: ownerTurn },
    on: {
      turnStart: function* (g, p) {
        const n = p.counters.advancement || 0
        if (yield* g.yes('corp', 'Trash Clearinghouse to do ' + n + ' meat damage?', p)) {
          yield* g.trash(p)
          yield* g.damage(n, 'meat', p)
        }
      },
    },
  },

  spin_doctor: {
    smartStop: (ctx) => {
      const { game: g, window } = ctx
      if (corpTiming.beforeDraw(ctx)) return !g.corp.deck.length && g.corp.discard.length > 0
      return (
        corpTiming.threatened(ctx) ||
        (window === 'approach-server' &&
          (g.run?.server === 'rd' || (g.run?.server === 'archives' && g.corp.discard.length > 0)))
      )
    },

    rez: function* (g) {
      yield* g.draw('corp', 2)
    },
    abilities: (g, p, side) =>
      side === 'corp'
        ? [
            {
              kind: 'ability',
              label: 'Remove from game · recycle up to 2 cards',
              exec: function* () {
                g.move(p, 'other')
                yield* toDeck('discard', 2)(g, p)
              },
            },
          ]
        : [],
  },

  ansel_1_0: {
    iceBreakCost: -1,
    subs: [
      trashRunner(['hardware', 'program', 'resource']),
      function* (g, p) {
        const t = yield* g.pick(
          'corp',
          'Install from HQ or Archives?',
          [...g.corp.hand, ...g.corp.discard].filter((c) => g.canInstall(c)),
          true,
          p,
          { installDiscount: 0 },
        )
        if (t) yield* g.install(t)
      },
      function* (g) {
        if (g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
        }
      },
    ],
  },

  ballista: {
    subs: [
      function* (g, p) {
        const programs = g.rig.filter((c) => c.card.type === 'program')
        if (
          programs.length &&
          (yield* g.choose(
            'corp',
            'Resolve Ballista',
            [
              { value: 'end', label: 'End the run' },
              { value: 'trash', label: 'Trash 1 program' },
            ],
            p,
          ))
        )
          yield* trashRunner(['program'])(g, p)
        else g.endRun()
      },
    ],
  },

  funhouse: {
    encounter: function* (g, p) {
      if (
        !g.mod('preventTagCost') &&
        (yield* g.choose(
          'runner',
          'Enter Funhouse?',
          [
            { value: 'end', label: 'End the run' },
            { value: 'take-tag', label: 'Take 1 tag' },
          ],
          p,
        ))
      ) {
        const before = g.runner.tags
        yield* g.tag(1)
        if (g.runner.tags === before) g.endRun()
      } else g.endRun()
    },
    subs: [tagUnless(4)],
  },

  pharos: {
    advanceable: true,
    strength: (_g, p) => (p.counters.advancement >= 3 ? 5 : 0),
    subs: [tag, end, end],
  },

  ping: {
    rez: function* (g, p) {
      if (attacked(g, p)) yield* g.tag(1)
    },
    subs: [end],
  },

  predictive_planogram: {
    play: function* (g, p) {
      const labels = [
        { value: 'gain', label: 'Gain 3 credits' },
        { value: 'draw', label: 'Draw 3 cards' },
      ]
      if (g.runner.tags)
        labels.push(
          { value: 'gain-draw', label: 'Both · gain then draw' },
          { value: 'draw-gain', label: 'Both · draw then gain' },
        )
      const i = yield* g.choose('corp', 'Choose the effect', labels, p)
      if (i === 0 || i === 2) yield* gain(3)(g, p)
      if (i > 0) yield* g.draw('corp', 3)
      if (i === 3) yield* gain(3)(g, p)
    },
  },

  hansei_review: {
    play: function* (g, p) {
      yield* gain(10)(g, p)
      const t = yield* g.pick('corp', 'Trash from HQ', g.corp.hand, false, p)
      if (t) yield* g.trash(t)
    },
  },

  sprint: {
    play: function* (g, p) {
      yield* g.draw('corp', 3)
      yield* toDeck('hand', 2, false)(g, p)
    },
  },

  neurospike: {
    canPlay: (g) => !!g.flags.scoredPoints,
    play: function* (g, p) {
      yield* g.damage(g.flags.scoredPoints || 0, 'net', p)
    },
  },

  retribution: {
    canPlay: (g) => !!g.runner.tags && g.rig.some((p) => ['program', 'hardware'].includes(p.card.type)),
    play: trashRunner(['program', 'hardware']),
  },

  public_trail: { canPlay: (g) => !!g.flags.lastSuccess, play: tagUnless(8) },

  haas_bioroid_precision_design: {
    mod: { handSize: () => 1 },
    on: {
      score: function* (g, p) {
        const t = yield* g.pick('corp', 'Return a card from Archives to HQ?', g.corp.discard, true, p)
        if (t) g.move(t, 'hand')
      },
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

  rene_loup_arcemont_party_animal: {
    when: { accessTrash: (g) => g.flags.accessTrash === 1 },
    on: {
      accessTrash: function* (g, p) {
        yield* gain(1)(g, p)
        yield* g.draw('runner', 1)
      },
    },
  },

  tao_salonga_telepresence_magician: { on: { score: swap, steal: swap } },

  zahya_sadeghi_versatile_smuggler: {
    when: { runEnd: (g, p) => once(g, p) && !!g.run?.accessed && ['rd', 'hq'].includes(g.run.server) },
    on: {
      runEnd: function* (g, p) {
        const n = g.run!.accessed
        if (yield* g.yes('runner', 'Use Zahya to gain ' + n + ' credits? Once per turn.', p)) {
          p.marks.used = g.serial
          yield* gain(n)(g, p)
        }
      },
    },
  },

  buzzsaw: breaker('code gate', 3, 1, 1, 2),

  marjanah: breaker('barrier', 1, 1, (g) => (g.flags.success ? 1 : 2)),

  echelon: { ...breaker('sentry', 3, 2), strength: breakers },

  t400_memory_diamond: { mod: { mu, handSize: () => 1 } },

  dzmz_optimizer: {
    mod: {
      mu,
      installCost: (g, p, t) => (t?.card.type === 'program' && !g.flags['install:program'] ? -1 : 0),
    },
  },

  pantograph: { mod: { mu }, on: { steal: pantograph, score: pantograph } },

  carnivore: {
    mod: { mu },
    accessAbilities: (g, p, target) =>
      once(g, p) && g.runner.hand.length >= 2 + g.mod('trashGrip', target)
        ? [
            {
              kind: 'choice',
              label: 'Carnivore · trash 2 cards from grip to trash this card',
              exec: function* () {
                p.marks.used = g.serial
                yield* trashPair(g, p)
                yield* g.trash(target, true)
              },
            },
          ]
        : [],
  },

  botulus: {
    ...virusCard(),
    hostIce: true,
    abilities: (g, p, s, ph) =>
      s === 'runner' &&
      ph === 'encounter-ice' &&
      g.run?.ice === p.host &&
      p.counters.virus > 0 &&
      canBreak(g, p)
        ? [
            {
              kind: 'ability',
              label: 'Break 1 · spend a virus',
              exec: function* () {
                add(p, 'virus', -1)
                yield* g.breakSubs(p, 1)
              },
            },
          ]
        : [],
  },

  tranquilizer: {
    hostIce: true,
    ...virusCard(function* (g, p) {
      if (add(p, 'virus') >= 3 && p.host?.rezzed) {
        p.host.rezzed = false
        g.log('Derezzed ' + p.host.card.title)
      }
    }),
  },

  fermenter: {
    ...virusCard(),
    abilities: click('Trash · gain twice the virus count', function* (g, p) {
      const n = p.counters.virus || 0
      yield* g.trash(p)
      yield* gain(n * 2)(g, p)
    }),
  },

  leech: {
    smartStop: runnerTiming.canAffectIce,

    when: { success: (g) => central(g.run?.server) },
    on: { success: virus },
    abilities: (g, p, s, ph) =>
      s === 'runner' && ph === 'encounter-ice' && p.counters.virus
        ? [
            {
              kind: 'ability',
              label: 'Ice −1 strength · spend a virus',
              exec: function* () {
                const r = g.run!
                add(p, 'virus', -1)
                r.boosts[r.ice!.uid] = (r.boosts[r.ice!.uid] || 0) - 1
              },
            },
          ]
        : [],
  },

  cookbook: {
    when: { install: (g, p, t) => t?.card.type === 'program' && t.card.subtypes.includes('virus') },
    on: {
      install: function* (g, p, t) {
        if (t && (yield* g.yes('runner', 'Place 1 virus on ' + t.card.title + '?', p))) add(t, 'virus')
      },
    },
  },

  conduit: {
    abilities: click('Run R&D · extra access per virus', function* (g, p) {
      yield* g.makeRun('rd', p)
    }),
    mod: {
      access: (g, p) =>
        source(g, p) && g.run!.successful && g.run!.flags['breaching:rd'] ? p.counters.virus || 0 : 0,
    },
    when: { runEnd: (g) => !!g.run?.successful && g.run.server === 'rd' },
    on: {
      runEnd: function* (g, p) {
        if (yield* g.yes('runner', 'Add a virus to Conduit?', p)) {
          const total = add(p, 'virus')
          g.log('Conduit · +1 virus counter (' + total + ' total)')
        }
      },
    },
  },

  wildcat_strike: {
    play: function* (g, p) {
      if (
        yield* g.choose(
          'corp',
          'Choose what the Runner receives',
          [
            { value: 'gain', label: 'Gain 6 credits' },
            { value: 'draw', label: 'Draw 4 cards' },
          ],
          p,
        )
      )
        yield* g.draw('runner', 4)
      else yield* gain(6)(g, p)
    },
  },

  mutual_favor: {
    play: function* (g, p) {
      const t = yield* g.pick(
        'runner',
        'Reveal an icebreaker from your stack',
        g.runner.deck.filter((t) => t.card.subtypes.includes('icebreaker')),
        true,
        p,
      )
      if (t) {
        g.log('Runner reveals ' + t.card.title)
        g.move(t, 'other')
      }
      g.shuffle('runner')
      if (t) {
        if (
          g.flags.success &&
          g.canInstall(t) &&
          (yield* g.yes('runner', 'Install ' + t.card.title + ' now?', p))
        )
          yield* g.install(t)
        else g.move(t, 'hand')
      }
    },
  },
}
