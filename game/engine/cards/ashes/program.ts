import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { abilityMode, choosePrints, registry } from '../../api.ts'
import {
  alternatives,
  breaker,
  customBreak,
  eligible,
  extraBreak,
  full,
  is,
  stealthPump,
  switchPump,
} from '../shared/ice.ts'
import {
  alone,
  at,
  central,
  click,
  earn,
  hostedIce,
  ice,
  is as rigIs,
  money,
  paid,
  pay,
  program,
  set,
  swap,
  turn,
} from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const reward = (n: number): Effect =>
  function* (g) {
    g.gain('runner', n)
  }

const virtual = (g: Game) => eligible(g, 'resource').filter((q) => is(q, 'virtual')).length

const currentTurn = (g: Game, p: Piece) => p.installed === g.serial

const free: Effect = function* () {}

const virtualBreak = (type: string, cost: number) =>
  customBreak(
    type,
    1,
    (g, p) => virtual(g) >= 3 && g.money('runner', 'ability', p) >= cost,
    cost + ' cr',
    function* (g, p) {
      yield* g.fund('runner', cost, 'ability', p)
    },
  )

// Swapping with subtype-restricted hosted ice requires public evidence
// that the incoming ice is legal there. A past expose is insufficient.
const swapTargets = (g: Game, p: Piece) => {
  const hosted = g.corp.other.filter(
    (q) =>
      q.host &&
      q.zone === 'installed' &&
      rigIs(q, 'ice') &&
      registry[q.host.id].iceSlot &&
      p.rezzed &&
      g.subtype(p, registry[q.host.id].iceSlot!),
  )
  return [...ice(g).filter((q) => q !== p), ...hosted]
}

const stackInstall = (discount: number, allowed: (t: Piece) => boolean): Effect =>
  function* (g, p) {
    const q = yield* g.pick(
      'runner',
      'Choose a card from the stack',
      g.runner.deck.filter((t) => allowed(t) && g.canInstall(t, discount)),
      true,
      p,
      { installDiscount: discount },
    )
    g.shuffle('runner')
    if (q) yield* g.install(q, undefined, discount)
  }

const iceKinds = [
  'barrier',
  'code gate',
  'sentry',
  'bioroid',
  'ap',
  'destroyer',
  'observer',
  'harmonic',
  'mythic',
  'trap',
  'tracer',
]

export const programCards: Record<string, Definition> = {
  chisel: {
    hostIce: true,
    mod: { strength: (g, p, t) => (t === p.host ? -(p.counters.virus || 0) : 0) },
    when: { encounter: hostedIce },
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        if (g.strength(t) > 0) p.counters.virus = (p.counters.virus || 0) + 1
        else if (!g.mod('cannotTrash', t)) yield* g.trash(t, true)
      },
    },
  },
  stargate: {
    abilities: click(
      'Run R&D · reveal 3 and trash 1',
      function* (g, p) {
        p.marks.used = g.serial
        yield* g.makeRun('rd', p)
      },
      (g, p) => p.marks.used !== g.serial && g.money('runner') >= g.runFee('rd'),
    ),
    when: { replaceBreach: (g, p) => g.run?.source === p && at('rd')(g) },
    on: {
      replaceBreach: function* (g, p) {
        const r = g.run!
        r.flags.noBreach = 1
        const top = g.corp.deck.slice(0, 3)
        if (!top.length) return
        const prints = top.map((t) => t.card)
        g.log('Stargate reveals ' + prints.map((c) => c.title).join(', '))
        const i = yield* choosePrints('runner', 'Trash one of these cards', top, p)
        yield* g.trash(top[i], true)
      },
    },
  },
  utae: {
    ...switchPump('code gate', 1, 1),
    abilities: alternatives(
      abilityMode('virtual', virtualBreak('code gate', 1)),
      abilityMode(
        'paid',
        customBreak(
          'code gate',
          999,
          (g, p) => !g.run?.flags[p.uid],
          'once per run',
          function* (g, p) {
            g.run!.flags[p.uid] = 1
          },
          true,
        ),
      ),
    ),
  },
  bukhgalter: { ...breaker('sentry', 1, 1, 1, 1), ...full(reward(2), true) },
  gauss: { ...breaker('barrier', 1, 1, 2, 2), strength: (g, p) => (currentTurn(g, p) ? 3 : 0) },
  pelangi: {
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    install: set(2, 'virus'),
    abilities: paid(
      'Spend a virus counter to add an ice subtype',
      function* (g, p) {
        p.marks.used = g.serial
        p.counters.virus--
        const i = yield* g.choose('runner', 'Which subtype should the encountered ice gain?', iceKinds, p)
        const r = g.run!
        r.boosts['type:' + iceKinds[i] + ':' + r.ice!.uid] = 1
        g.log(r.ice!.card.title + ' gains ' + iceKinds[i] + ' this encounter')
      },
      (g, p) => g.run?.phase === 'encounter-ice' && alone(g, p) && p.counters.virus > 0,
    ),
  },
  rezeki: turn(earn(1)),
  odore: { ...breaker('sentry', 2, 999, 3, 3), abilities: virtualBreak('sentry', 0) },
  afterimage: {
    ...breaker('sentry', 1, 2, 0, 0),
    abilities: stealthPump('sentry', 2),
    when: {
      encounter: (g, p, t) =>
        !!t && g.subtype(t, 'sentry') && p.marks.used !== g.serial && extraBreak(g, p, 2, 'stealth'),
    },
    on: {
      encounter: function* (g, p) {
        if (
          extraBreak(g, p, 2, 'stealth') &&
          (yield* g.yes('runner', 'Pay 2 stealth credits to bypass?', p))
        ) {
          p.marks.used = g.serial
          yield* g.fund('runner', 2, 'stealth', p)
          g.run!.flags.bypass = 1
        }
      },
    },
  },
  makler: { ...breaker('barrier', 2, 2, 2, 2), ...full(reward(1), true) },
  cordyceps: {
    install: set(2, 'virus'),
    when: {
      success: (g, p) =>
        central(g) &&
        alone(g, p) &&
        p.counters.virus > 0 &&
        ice(g).some((q) => q.server === g.run!.server && swapTargets(g, q).length),
    },
    on: {
      success: function* (g, p) {
        const a = yield* g.pick(
          'runner',
          'Spend 1 virus counter to swap ice',
          ice(g).filter((q) => q.server === g.run!.server && swapTargets(g, q).length),
          true,
          p,
        )
        if (!a) return
        const b = yield* g.pick('runner', 'Swap with which ice?', swapTargets(g, a), false, p)
        if (b) {
          p.marks.used = g.serial
          p.counters.virus--
          swap(g, a, b)
        }
      },
    },
  },
  euler: {
    ...breaker('code gate', 2, 2, 1, 1),
    abilities: customBreak('code gate', 1, currentTurn, '0 cr', free),
  },
  mantle: {
    recurring: 1,
    creditFor: (g, p, type, t) =>
      (type === 'ability' || type === 'stealth') && (rigIs(t, 'program') || rigIs(t, 'hardware')),
  },
  penrose: {
    pumpTarget: (g, p, ice) =>
      g.subtype(ice, 'code gate') || (g.subtype(ice, 'barrier') && p.installed === g.serial),

    ...breaker('code gate', 1, 1, 0, 0),
    abilities: alternatives(
      stealthPump('code gate', 3)!,
      customBreak(
        'barrier',
        1,
        (g, p) => currentTurn(g, p) && extraBreak(g, p, 1, 'ability'),
        '1 cr',
        function* (g, p) {
          yield* g.fund('runner', 1, 'ability', p)
        },
      ),
    ),
  },
  self_modifying_code: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to search for a program · 2 cr',
      function* (g, p) {
        yield* pay(g, p, 2)
        yield* g.trash(p)
        yield* stackInstall(0, program)(g, p)
      },
      (g, p) => money(g, p) >= 2 && !!g.runner.deck.length,
    ),
  },
}
