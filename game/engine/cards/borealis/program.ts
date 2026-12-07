import { ask, after, follow, result } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg, named } from '../../messages.ts'
import { abilityMode, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { charge, identifyMark, rehostTrojan, searchAndInstall } from '../shared/events.ts'
import {
  alternatives,
  breaker,
  core,
  counter,
  customBreak,
  eligible,
  expel,
  firstFullBreak,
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
  ice,
  is as rigIs,
  program,
  runCredit,
  sabotage,
  place,
} from '../shared/rig.ts'

const hush: Effect = function* (g, p) {
  if (p.host) p.host.marks.suppressHost = (p.host.marks.suppressHost ?? 0) + 1
}

export const programCards: Record<string, Definition> = {
  begemot: { ...breaker('barrier', 1, 999, 0, 0), install: core(), strength: (g) => g.runner.core },
  cats_cradle: {
    ai: { iceRezModifier: { amount: 1, subtype: 'code gate' } },
    ...breaker('code gate', 1, 1, 1, 1),
    mod: { rezCost: (g, p, t) => (t && g.subtype(t, 'code gate') ? 1 : 0) },
  },
  cezve: { recurring: 2, creditFor: (g) => central(g) && runCredit(g) },
  revolver: {
    ...switchPump('sentry', 2, 3),
    install: orderAs('fixed', function* (g, p) {
      counter(p, 'power', 6)
    }),
    abilities: alternatives(
      abilityMode(
        'power',
        customBreak(
          'sentry',
          1,
          (g, p) => p.counters.power > 0,
          named('{n} power counter', { n: 1 }),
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
    install: orderAs('fixed', function* (g, p) {
      counter(p, 'power', 1)
    }),
    strength: (g, p) => p.counters.power ?? 0,
    abilities: (g, p, side, phase) =>
      side === 'runner' && phase !== 'outside-pump' && g.money(side, 'ability', p) >= 2
        ? [
            {
              kind: 'ability',
              card: p.uid,
              ...labeled(msg('Pay 2 credits to place 1 power counter')),
              dynamic: 'pump',
              creditCost: 2,
              exec: function* () {
                return yield* follow(g.fund(side, 2, { purpose: 'ability', target: p }), hyperbaricBoost, { g, p })
              },
            },
          ]
        : [],
  },
  propeller: { ...breaker('barrier', 1, 1, 0, 0), ...tokenPump('power', 4) },
  abaasy: {
    ...breaker('code gate', 1, 1, 2, 2),
    ...firstFullBreak('Grip exchange', orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g, p) {
      return yield* abaasyTrashCardTarget({ g, p })
    })),
  },
  hush: {
    hostIce: true,
    installBefore: 'encounter',
    suppressHost: true,
    install: hush,
    abilities: click(
      'Move Hush to different ice',
      msg('Move'),
      function* (g, p) {
        return yield* hushRehostTarget({ g, p })
      },
      (g) => ice(g).length > 1,
    ),
  },
  nga: {
    turnLimits: [turnLimit('Sabotage', g => g.flags.success)],
    install: place(3),
    when: { success: first },
    on: {
      success: function* (g, p) {
        return yield* ngaExpendConfirm({ g, p })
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
    ...breaker('all', 2, (g) => (g.flags['mark:' + g.run?.ice?.server] ? 2 : 0), 2, 2),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: identifyMark,
    },
  },
  flux_capacitor: {
    hostIce: true,
    when: { break: (g, p) => g.run?.ice === p.host && g.run?.boosts.breaks === 1 },
    on: { break: charge },
  },
  nanuq: { ...breaker('all', 2, 2, 1, 1), removeOnUninstall: true, on: { score: expel, steal: expel } },
  orca: {
    ...breaker('sentry', 2, 999, 2, 3),
    ...firstFullBreak('Charge', charge),
  },
  k2cp_turbine: { mod: { strength: (g, p, t) => (rigIs(t, 'icebreaker') && !rigIs(t, 'ai') ? 2 : 0) } },
  world_tree: {
    turnLimits: [turnLimit('Replacement install', g => g.flags.success)],
    when: { success: first },
    on: {
      success: orderAs(g => g.rig.length > 1 ? undefined : 'unavailable', function* (g, p) {
        return yield* worldTreeTrashCardTarget({ g, p })
      }),
    },
  },
  matryoshka: {
    pumpTarget: (g, p) => g.hosted(p).some((t) => t.id === p.id && t.faceup),

    ...switchPump('all', 1, 1),
    when: { turnStart: (g) => g.active === 'runner' },
    on: {
      turnStart: orderAs((g, p) => {
        const hosted = g.hosted(p)
        // A turn-start run can flip a copy facedown. Adding the first
        // copy, however, requires a click action outside this window.
        if (!hosted.length) return 'inert'
        if (!hosted.some(q => !q.faceup)) return 'noTargets'
      }, function* (g, p) {
        for (const q of g.hosted(p)) q.faceup = true
      }),
    },
    abilities: alternatives(
      (g, p, s, phase) => {
        const copies = g.runner.hand.filter((t) => t.id === p.id)
        return s === 'runner' && phase === 'action' && g.runner.clicks && copies.length
          ? [
              {
                kind: 'ability',
                ...labeled(msg('Host a copy of Matryoshka · 1 click')), pickVerb: 'Host',
                exec: function* () {
                  g.spendClicks('runner', 1, p)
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
        'flip-copy',
      ),
    ),
  },
}

const hyperbaricBoost = after({ card: 'hyperbaric', do: 'boost-with-power-counter', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    g.boost(p, () => counter(p, 'power', 1))
  })

const abaasyTrashCardTarget = ask({ card: 'abaasy', choose: 'card-to-trash-for-draw' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a card to draw 1'), g.runner.hand, true, p, { purpose: 'trash' }),
  function* ({ g }, q): Flow {
    if (q) return yield* follow(g.trash(q), abaasyDraw, { g })
  })

const hushRehostTarget = ask({ card: 'hush', choose: 'new-ice-host' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Choose a new host'),
    ice(g).filter((q) => q !== p.host),
    false,
    p,
  ),
  function* ({ p }, t): Flow {
    if (t) rehostTrojan(p, t)
  })

const ngaExpendConfirm = ask({ card: 'nga', choose: 'spend-power-to-sabotage' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Spend 1 power counter to sabotage 1?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) return yield* follow(expend(g, p, { sabotage: 1 }), ngaSabotage, { g, p })
  })

const worldTreeTrashCardTarget = ask({ card: 'world_tree', choose: 'card-to-trash-for-replacement' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Trash a card to search your stack?'),
    g.rig.filter((t) => p !== t),
    true,
    p,
    {
      purpose: 'trash', declineLabel: 'Keep your cards',
      hint: joinMessages([
        msg('Install a card of the same type for 3₡ less.'),
        ...(g.rig.some(t => !t.faceup) ? [msg('Facedown cards have no type.')] : []),
      ], ' '),
    },
  ),
  function* ({ g, p }, old): Flow {
    if (!old) return
    const type = old.faceup ? old.card.type : undefined
    return yield* follow(g.trash(old), worldTreeCheckMemory, { g, p, type, old })
  })

const abaasyDraw = result({ card: 'abaasy', do: 'draw', side: 'runner', amount: 1 })

const ngaSabotage = after({ card: 'nga', do: 'sabotage', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    yield* sabotage(1)(g, p)
  })

type WorldTree = { g: Game; p: Piece; type?: string; old: Piece }

const worldTreeCheckMemory = after({ card: 'world_tree', do: 'free-memory-and-replace-card', discount: 3 },
  function* (state: WorldTree): Flow {
    const { g } = state
    if (g.memory() > g.maxMemory())
      return yield* worldTreeProgramTarget(state)
    yield* replaceWorldTreeCard(state)
  })

const worldTreeProgramTarget = ask({ card: 'world_tree', choose: 'program-to-trash-for-memory' },
  ({ g, p }: WorldTree) => g.pick('runner', msg('Free memory · Trash a program'),
    g.rig.filter(program), false, p, { purpose: 'trash' }),
  function* (state, over?: Piece): Flow {
    if (over) return yield* follow(state.g.trash(over), worldTreeCheckMemory, state)
    yield* replaceWorldTreeCard(state)
  })

const replaceWorldTreeCard = searchAndInstall('world_tree', ({ g, p, type, old }: WorldTree) => ({
  cards: g.runner.deck.filter(t => type === t.card.type), discount: 3, source: p,
  prompt: msg('Replace {0} for 3₡ less', cardName(old.card.title)),
}))
