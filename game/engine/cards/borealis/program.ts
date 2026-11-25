import type { Definition, Effect } from '../../api.ts'
import { abilityMode } from '../../api.ts'
import { mark } from '../shared/events.ts'
import {
  alternatives,
  breaker,
  core,
  counter,
  customBreak,
  eligible,
  expel,
  full,
  is,
  selfTrash,
  switchPump,
  tokenPump,
} from '../shared/ice.ts'
import {
  central,
  click,
  expend,
  first,
  hostedIce,
  ice,
  increment,
  is as rigIs,
  program,
  runCredit,
  sabotage,
  set,
} from '../shared/rig.ts'

const holdCharge: Effect = function* (g, p) {
  const t = yield* g.pick(
    'runner',
    'Charge an installed card',
    g.rig.filter((q) => q.counters.power > 0),
    true,
    p,
  )
  if (t) yield* increment(g, t)
}

const hush: Effect = function* (g, p) {
  if (p.host) p.host.marks.suppressHost = (p.host.marks.suppressHost ?? 0) + 1
}

export const programCards: Record<string, Definition> = {
  begemot: { ...breaker('barrier', 1, 999, 0, 0), install: core(), strength: (g) => g.runner.core },
  cats_cradle: {
    ...breaker('code gate', 1, 1, 1, 1),
    mod: { rezCost: (g, p, t) => (t && g.subtype(t, 'code gate') ? 1 : 0) },
  },
  cezve: { recurring: 2, creditFor: (g) => central(g) && runCredit(g) },
  revolver: {
    ...switchPump('sentry', 2, 3),
    install: function* (g, p) {
      counter(p, 'power', 6)
    },
    abilities: alternatives(
      abilityMode(
        'power',
        customBreak(
          'sentry',
          1,
          (g, p) => p.counters.power > 0,
          '1 power counter',
          function* (g, p) {
            counter(p, 'power', -1)
          },
        ),
      ),
      abilityMode(
        'trash',
        customBreak('sentry', 1, () => true, 'trash Revolver', selfTrash),
      ),
    ),
  },
  hyperbaric: {
    smartStop: ({ game, window }) => window === 'response' && game.active === 'runner',
    pumpBenefit: (g, p, ice) => !ice,

    ...breaker('code gate', 1, 1, 0, 0),
    install: function* (g, p) {
      counter(p, 'power', 1)
    },
    strength: (g, p) => p.counters.power ?? 0,
    abilities: (g, p, side, phase) =>
      side === 'runner' && phase !== 'outside-pump' && g.money(side, 'ability', p) >= 2
        ? [
            {
              kind: 'ability',
              card: p.uid,
              label: 'Pay 2 credits to place 1 power counter',
              dynamic: 'pump',
              exec: function* () {
                yield* g.fund(side, 2, 'ability', p)
                counter(p, 'power', 1)
              },
            },
          ]
        : [],
  },
  propeller: { ...breaker('barrier', 1, 1, 0, 0), ...tokenPump('power', 4) },
  abaasy: {
    ...breaker('code gate', 1, 1, 2, 2),
    ...full(function* (g, p) {
      const q = yield* g.pick('runner', 'Trash a card to draw 1', g.runner.hand, true, p)
      if (q) {
        yield* g.trash(q)
        yield* g.draw('runner', 1)
      }
    }, true),
  },
  hush: {
    hostIce: true,
    suppressHost: true,
    install: hush,
    abilities: click(
      'Move Hush to different ice',
      function* (g, p) {
        const t = yield* g.pick(
          'runner',
          'Choose a new host',
          ice(g).filter((q) => q !== p.host),
          false,
          p,
        )
        if (t) {
          if (p.host?.marks.suppressHost) p.host.marks.suppressHost--
          p.host = t
          yield* hush(g, p)
        }
      },
      (g) => ice(g).length > 1,
    ),
  },
  nga: {
    install: set(3),
    when: { success: first },
    on: {
      success: function* (g, p) {
        if (yield* g.yes('runner', 'Spend 1 power counter to sabotage 1?', p)) {
          yield* expend(g, p)
          yield* sabotage(1)(g, p)
        }
      },
    },
  },
  num: breaker('sentry', 2, 1, 0, 0),
  tremolo: breaker(
    'barrier',
    (g) => Math.max(0, 3 - eligible(g, 'hardware').filter((t) => is(t, 'cybernetic')).length),
    2,
    2,
    2,
  ),
  tunnel_vision: {
    ...breaker('all', 2, (g) => (g.flags['mark:' + g.run?.server] ? 2 : 0), 2, 2),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: function* (g) {
        mark(g)
      },
    },
  },
  flux_capacitor: {
    hostIce: true,
    when: {
      encounter: hostedIce,
      break: (g, p) => g.run?.ice === p.host && !p.marks.used,
    },
    on: {
      encounter: function* (g, p) {
        p.marks.used = 0
      },
      break: function* (g, p) {
        p.marks.used = 1
        yield* holdCharge(g, p)
      },
    },
  },
  nanuq: { ...breaker('all', 2, 2, 1, 1), removeOnUninstall: true, on: { score: expel, steal: expel } },
  orca: {
    ...breaker('sentry', 2, 999, 2, 3),
    ...full(function* (g, p) {
      const q = yield* g.pick(
        'runner',
        'Add a power counter',
        g.rig.filter((t) => t.counters.power > 0),
        true,
        p,
      )
      if (q) counter(q, 'power', 1)
    }, true),
  },
  k2cp_turbine: { mod: { strength: (g, p, t) => (rigIs(t, 'icebreaker') && !rigIs(t, 'ai') ? 2 : 0) } },
  world_tree: {
    when: { success: first },
    on: {
      success: function* (g, p) {
        const old = yield* g.pick(
          'runner',
          'Trash an installed card to replace it',
          g.rig.filter((t) => p !== t),
          true,
          p,
        )
        if (!old) return
        const type = old.faceup ? old.card.type : undefined
        yield* g.trash(old)
        while (g.memory() > g.maxMemory()) {
          const over = yield* g.pick(
            'runner',
            'Free memory · Trash a program',
            g.rig.filter(program),
            false,
            p,
          )
          if (!over) break
          yield* g.trash(over)
        }
        const q = yield* g.pick(
          'runner',
          'Install from the stack with a 3-credit discount',
          g.runner.deck.filter((t) => type === t.card.type && g.canInstall(t, 3)),
          true,
          p,
          { installDiscount: 3 },
        )
        g.shuffle('runner')
        if (q) yield* g.install(q, undefined, 3)
      },
    },
  },
  matryoshka: {
    pumpTarget: (g, p) => g.hosted(p).some((t) => t.id === p.id && t.faceup),

    ...switchPump('all', 1, 1),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: function* (g, p) {
        for (const q of g.hosted(p)) q.faceup = true
      },
    },
    abilities: alternatives(
      (g, p, s, phase) => {
        const copies = g.runner.hand.filter((t) => t.id === p.id)
        return s === 'runner' && phase === 'action' && g.runner.clicks && copies.length
          ? [
              {
                kind: 'ability',
                label: 'Host a copy of Matryoshka · 1 click',
                exec: function* () {
                  g.runner.clicks--
                  g.host(p, copies[0])
                },
              },
            ]
          : []
      },
      customBreak(
        '',
        999,
        (g, p) => g.hosted(p).some((t) => t.id === p.id && t.faceup),
        'flip one copy',
        function* (g, p) {
          g.hosted(p).find((t) => t.id === p.id && t.faceup)!.faceup = false
        },
        true,
      ),
    ),
  },
}
