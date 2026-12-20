import { needPayment } from '../../requirements.ts'
import { canPumpToBreak } from '../../breakers.ts'
import { activated, needCounter } from '../../activated.ts'
import { abilityLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { describe } from '../../actionTerms.ts'
import { cardAlias, cardName, joinMessages, msg } from '../../messages.ts'
import { abilityMode, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { charge, identifyMark, searchAndInstall } from '../shared/events.ts'
import {
  alternatives,
  breaker,
  core,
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
  depletePower,
  first,
  ice,
  is as rigIs,
  runCredit,
  sabotage,
  place,
} from '../shared/rig.ts'

const hush: Effect = function* (g, p) {
  if (p.host) p.host.marks.suppressHost = (p.host.marks.suppressHost ?? 0) + 1
}

const begemotCore = 1
const gripCopy = (g: Game, p: Piece) => g.runner.hand.find(t => t.id === p.id)
const hyperbaricCost = 2
const hyperbaricOffer = describe(msg('Pay 2 credits to place 1 power counter'), {
  effect: msg('Add 1 power counter'), cost: msg('{0}₡', hyperbaricCost), cue: 'charge',
})

export const programCards: Record<string, Definition> = {
  begemot: {
    ...breaker('barrier', 1, 999, 0, 0), ai: { selfCore: begemotCore, coreStrength: true },
    install: core(begemotCore), strength: (g) => g.runner.core,
  },
  cats_cradle: {
    ai: { iceRezModifier: { amount: 1, subtype: 'code gate' } },
    ...breaker('code gate', 1, 1, 1, 1),
    mod: { rezCost: (g, p, t) => (t && g.subtype(t, 'code gate') ? 1 : 0) },
  },
  cezve: { recurring: 2, creditFor: (g) => central(g) && runCredit(g) },
  revolver: {
    counterBreak: { counter: 'power', cost: 1, amount: 1, mode: 'power' },
    ...switchPump('sentry', 2, 3),
    install: orderAs('fixed', function* (g, p) {
      g.loadCounters(p, 'power', 6, 'install')
    }),
    abilities: alternatives(
      abilityMode(
        'power',
        customBreak(
          'sentry',
          1,
          (_g, p) => needCounter(p, 'power'),
          abilityLabels.revolver.power,
          function* (g, p) {
            g.spendBreakCounter(p, 'power')
          },
        ),
      ),
      abilityMode(
        'trash',
        customBreak('sentry', 1, () => undefined, msg('trash {0}', cardAlias('Revolver')), selfTrash),
      ),
    ),
  },
  hyperbaric: {
    quickAbility: { badge: joinMessages([msg('+1 power'), hyperbaricOffer.terms.cost!]),
      repeat: true, whenBlockedAtIce: canPumpToBreak },
    smartStop: ({ game, window }) => window === 'response' && game.active === 'runner',
    pumpBenefit: (g, p, ice) => !ice,

    ...breaker('code gate', 1, 1, 0, 0),
    install: orderAs('fixed', function* (g, p) {
      g.loadCounters(p, 'power', 1, 'install')
    }),
    strength: (g, p) => p.counters.power ?? 0,
    abilities: activated({
      kind: 'pump', terms: hyperbaricOffer.terms,
      need: (g, p, side) => needPayment(g, side, hyperbaricCost, 'ability', p),
    }, (g, p, side, phase) => phase === 'outside-pump' ? [] : [
      {
        kind: 'ability',
        card: p.uid,
        ...hyperbaricOffer,
        dynamic: 'pump',
        creditCost: hyperbaricCost,
        exec: function* () {
          return yield* hyperbaricRule.resolve({ g, p }, g.fund(side, hyperbaricCost, { purpose: 'ability', target: p }))
        },
      },
    ]),
  },
  propeller: { ...breaker('barrier', 1, 1, 0, 0), ...tokenPump('power', 4) },
  abaasy: {
    runnerPayoff: { draw: true },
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
      msg('Move {0} to different ice', cardAlias('Hush')),
      msg('Move'),
      function* (g, p) {
        return yield* hushRehostTarget({ g, p })
      },
      g => ice(g).length > 1 ? undefined : msg('Requires another piece of ice.'),
    ),
  },
  nga: {
    turnLimits: [turnLimit('Sabotage', g => g.flags.success)],
    install: place(3),
    when: { success: (g, p) => first(g) && !depletePower.need(p) },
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
    breaker: {
      type: 'all', breakCost: 2, pumpCost: 2, pump: 2,
      breaks: 2, target: 'marked',
    },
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
    hosts: { side: 'runner', installed: false, face: 'either', accepts: (c, host) => c.id === host.id },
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
        for (const q of g.hosted(p)) g.turnFace(q, true)
      }),
    },
    abilities: alternatives(
      click(
        { effect: msg('Host a copy from your grip faceup'), cue: 'host' },
        msg('Host'),
        function* (g, p) { g.host(p, gripCopy(g, p)!) },
        (g, p) => gripCopy(g, p) ? undefined : msg('Requires a copy in your grip.'),
      ),
      customBreak(
        '',
        999,
        (g, p) => g.hosted(p).some(t => t.id === p.id && t.faceup) ? undefined : msg('Requires a faceup hosted copy.'),
        msg('flip one copy'),
        'flip-copy',
      ),
    ),
  },
}

const hyperbaricRule = cardRule('hyperbaric', function* ({ g, p }: CardContext): Flow {
    g.boost(p, () => g.loadCounters(p, 'power', 1, 'boost'))
  }, (child, state) => child.pays(state.p.owner, state.p, hyperbaricCost, 'ability'))

const abaasyTrashCardTarget = ask({ card: 'abaasy', choose: 'card-to-trash-for-draw' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a card to draw 1'), g.runner.hand, true, p, { purpose: 'trash' }),
  function* ({ g }, q): Flow {
    if (q) return yield* abaasyRule.resolve({ g }, g.trash(q))
  })

const hushRehostTarget = ask({ card: 'hush', choose: 'new-ice-host' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Choose a new host'),
    ice(g).filter((q) => q !== p.host),
    false,
    p,
  ),
  function* ({ g, p }, t): Flow {
    if (t) g.rehost(t, p)
  })

const ngaExpendConfirm = ask({ card: 'nga', choose: 'spend-power-to-sabotage' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Spend 1 power counter to sabotage 1?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer && !depletePower.need(p)) return yield* ngaRule.resolve({ g, p }, depletePower.pay(g, p, { sabotage: 1 }))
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
    return yield* worldTreeRule.resolve({ g, p, type, old }, g.trashAsCost(old))
  })

const abaasyRule = cardRule('abaasy', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', 1)
}, child => child.trash)

const ngaRule = cardRule('nga', function* ({ g, p }: CardContext): Flow {
    yield* sabotage(1)(g, p)
  }, child => child.trash)

type WorldTree = { g: Game; p: Piece; type?: string; old: Piece }

// The trash window enforces memory (including the minimal-set rule)
// before granting priority or returning to this ability.
const worldTreeRule = cardRule('world_tree', (state: WorldTree) => replaceWorldTreeCard(state), { owns: child => child.trash })

const replaceWorldTreeCard = searchAndInstall('world_tree', ({ g, p, type, old }: WorldTree) => ({
  cards: g.runner.deck.filter(t => type === t.card.type), discount: 3, source: p,
  prompt: msg('Replace {0} for 3₡ less', cardName(old)),
}))
