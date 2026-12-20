import { viruses, useVirus, needVirus } from '../shared/viruses.ts'
import { needPayment } from '../../requirements.ts'
import { needUnused, needEncounter, needCards } from '../../activated.ts'
import { addCounters } from '../shared/counters.ts'
import { combinedCost } from '../../actionTerms.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import type { CardContext, Definition, Flow, Game, Piece, Site } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, msg, serverName, type Message } from '../../messages.ts'
import { choiceLabel, programRunEffects, subtypeName } from '../../gameplayMessages.ts'
import { cardPool } from '../../cardPool.ts'
import { runAt, searchAndInstall } from '../shared/events.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import { runChoice } from '../../persistentChoices.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit, usedThisRun } from '../../runLimits.ts'
import { abilityMode, choosePrints, optionalWhen, registry } from '../../api.ts'
import {
  alternatives,
  breaker,
  customBreak,
  eligible,
  extraBreak,
  firstFullBreakRefund,
  is,
  stealthPump,
  swapIce,
  switchPump,
} from '../shared/ice.ts'
import {
  once,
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
  place,
  turn,
} from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const threeVirtual = (g: Game) => eligible(g, 'resource').filter(q => is(q, 'virtual')).length >= 3
  ? undefined : msg('Requires 3 installed virtual resources.')

const stackSearchCost = 2
const installFromStack = msg('Install a program from your stack')
const currentTurn = (g: Game, p: Piece) => p.installed === g.serial

// Saci and Pichação need to be installed before a rez or pass. Both cost
// 1 and use the same funding rules as SMC. Never search the stack to decide
// whether to prompt. Reserve the activation from any shared credits.
function canSetUpTrojan(g: Game, p: Piece) {
  const install = g.money('runner', 'install', p)
  const abilityOnly = money(g, p) - g.money('runner')
  return install - Math.max(0, 2 - abilityOnly) >= Math.max(0, 1 + g.mod('installCost', p))
}

const installedNow = (g: Game, p: Piece) => currentTurn(g, p) ? undefined : msg('Only on the turn this card was installed.')

function repeatableBreak(type: string, cost: number, need: (g: Game, p: Piece) => Message | undefined, mode?: string) {
  const enabled = (g: Game, p: Piece) => !need(g, p)
  const manual = customBreak(type, 1, { need, cost: (g, p) => needPayment(g, 'runner', cost, 'ability', p) }, cost,
    function* (g, p) {
      if (cost) yield* g.fund('runner', cost, { purpose: 'ability', target: p })
    })
  return { alternateBreak: { type, cost, enabled, mode }, abilities: mode ? abilityMode(mode, manual) : manual }
}

const utaeVirtual = repeatableBreak('code gate', 1, threeVirtual, 'virtual')
const penroseBarrier = repeatableBreak('barrier', 1, installedNow)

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

export const programCards: Record<string, Definition> = {
  chisel: {
    ai: { virus: { weakensIce: true, trashAtZero: 'encounter' } },
    hostIce: true,
    mod: { strength: (g, p, t) => (t === p.host ? -viruses(g, p) : 0) },
    when: { encounter: hostedIce },
    on: {
      encounter: function* (g, p, t) {
        if (!t) return
        if (g.strength(t) > 0) addCounters(g, p, 'virus')
        else if (!g.mod('cannotTrash', t)) yield* g.trash(t, true)
      },
    },
  },
  stargate: {
    ai: { rdTop: 'trashOne' },
    turnLimits: [turnLimit('R&D run')],
    breachPreview: { from: 'rd', revealsPile: true },
    abilities: click(
      { effect: msg('Run R&D'), cue: 'run', detail: programRunEffects.stargate },
      msg('Run R&D'),
      runAt('rd', { oncePerTurn: true }),
      needUnused,
    ),
    when: { replaceBreach: (g, p) => g.run?.source === p && at('rd')(g) },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        const top = g.corp.deck.slice(0, 3)
        if (!top.length) return
        g.revealCards('runner', top, { by: p })
        return yield* stargateTrashCardCard({ g, p })
      },
    },
  },
  utae: {
    runLimits: [runLimit('Break X code gate subroutines')],
    ...switchPump('code gate', 1, 1),
    alternateBreak: utaeVirtual.alternateBreak,
    abilities: alternatives(
      utaeVirtual.abilities,
      abilityMode(
        'paid',
        customBreak(
          'code gate',
          999,
          { need: (g, p) => usedThisRun(g, p) ? msg('Already used this run.') : undefined },
          msg('once per run'),
          'once-per-run',
        ),
      ),
    ),
  },
  bukhgalter: { ...breaker('sentry', 1, 1, 1, 1), ...firstFullBreakRefund(2) },
  gauss: { ...breaker('barrier', 1, 1, 2, 2), strength: (g, p) => (currentTurn(g, p) ? 3 : 0) },
  pelangi: {
    spentVirus: (g, p) => pelangiChangeSubtypeChoice({ g, p, target: g.run!.ice! }),
    quickAbility: { spend: { type: 'virus', count: 1 }, whenBlockedAtIce: () => true },
    turnLimits: [turnLimit('Add ice subtype')],
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    install: place(2, 'virus'),
    abilities: paid(
      msg('Spend a virus counter to add an ice subtype'),
      function* (g, p) {
        p.marks.used = g.serial
        return yield* useVirus(g, p, 1)
      },
      (g, p) => needEncounter(g) ?? needUnused(g, p) ?? needVirus(g, p),
      'Add type',
    ),
  },
  rezeki: { runnerPayoff: { credits: true }, ...turn(earn(1)) },
  odore: { ...breaker('sentry', 2, 999, 3, 3), ...repeatableBreak('sentry', 0, threeVirtual) },
  afterimage: {
    declineRest: { timing: 'encounter' },
    ai: { optional: { kind: 'bypass', cost: { credits: 2 } } },
    turnLimits: [turnLimit('Sentry bypass')],
    ...breaker('sentry', 1, 2, 0, 0),
    ...stealthPump('sentry', 2),
    when: {
      encounter: (g, p, t) => !!t && g.subtype(t, 'sentry') && once(g, p),
    },
    on: {
      encounter: optionalWhen((g, p) => extraBreak(g, p, 2, 'stealth'), function* (g, p) {
        return yield* afterimagePayConfirm({ g, p })
      }),
    },
  },
  makler: { ...breaker('barrier', 2, 2, 2, 2), ...firstFullBreakRefund(1) },
  cordyceps: {
    spentVirus: function* (g, _p, a, b) { swapIce(g, a!, b!, 'runner') },
    turnLimits: [turnLimit('Ice swap')],
    install: place(2, 'virus'),
    when: {
      success: (g, p) =>
        central(g) &&
        once(g, p) &&
        viruses(g, p) > 0 &&
        ice(g).some((q) => q.server === g.run!.server && swapTargets(g, q).length),
    },
    on: {
      success: function* (g, p) {
        return yield* cordycepsChooseSecondIceTarget({ g, p })
      },
    },
  },
  euler: {
    ...breaker('code gate', 2, 2, 1, 1),
    ...repeatableBreak('code gate', 0, installedNow),
  },
  mantle: {
    recurring: 1,
    creditFor: (g, p, type, t) =>
      (type === 'ability' || type === 'stealth') && (rigIs(t, 'program') || rigIs(t, 'hardware')),
  },
  penrose: {
    ...breaker('code gate', 1, 1, 0, 0),
    alternateBreak: penroseBarrier.alternateBreak,
    ...stealthPump('code gate', 3, penroseBarrier.abilities),
  },
  self_modifying_code: {
    interrupted: (p, child) => child.origin === 'trigger' || (child.card === p.id ? child.selection.p === p :
      child.ownChoice && child.choice === 'install-card' || child.install),
    ai: { stackSearchCost },
    responseInstall: 'search',
    smartStop: ctx => {
      const { game: g, source, window } = ctx
      const r = g.run
      if (window !== 'approach-ice' || !r?.ice || r.ice.rezzed) return runnerTiming.installWindow(ctx)
      return !r.flags.passedTrojanSetup && canSetUpTrojan(g, source)
    },
    onSmartPass: ({ game: g, source, window }) => {
      // Remember the first affordable setup only. A newly rezzed ice
      // still gets the ordinary chance to install before the encounter.
      if (window === 'approach-ice' && g.run?.ice && !g.run.ice.rezzed && canSetUpTrojan(g, source))
        g.run.flags.passedTrojanSetup = 1
    },

    abilities: paid(
      {
        cost: combinedCost(msg('Pay {0}₡', stackSearchCost), trashSelf.cost),
        cue: 'install', effect: installFromStack, detail: msg('Pay the program’s install cost.'),
      },
      function* (g, p) {
        return yield* selfModifyingCodeRule.resolve({ cost: 'credits', g, p }, pay(g, p, stackSearchCost))
      },
      (g, p) => needPayment(g, 'runner', stackSearchCost, 'ability', p) ?? needCards(g.runner.deck, msg('Stack')),
      'Find program',
    ),
  },
}

const stargateTrashCardCard = ask({ card: 'stargate', choose: 'rd-card-to-trash' },
  ({ g, p }: CardContext) => {
    const top = g.corp.deck.slice(0, 3)
    return choosePrints('runner', msg('Trash one of these cards'), top, p, undefined, {
      fromTop: top,
      hint: msg('Both players see these cards. This replaces the breach, so you can’t steal an agenda here. The rest stay in order on R&D.'),
    })
  },
  function* ({ g }, i): Flow {
    yield* g.trash(g.corp.deck[i], true)
  })

const pelangiChangeSubtypeChoice = ask({ card: 'pelangi', choose: 'ice-subtype' },
  ({ g, p, target }: { g: Game; p: Piece; target: Piece }) => g.choose('runner', msg('Which subtype should {0} gain for this encounter?', cardName(target)),
    cardPool(g).iceSubtypes.map(type => {
      const present = g.subtype(target, type)
      return { value: type, ...choiceLabel({ kind: 'iceType', type, present }),
        ...(present && { terms: { effect: subtypeName(type), detail: msg('already present') } }) }
    }), p),
  function* ({ g, p, target }, i): Flow {
    const encounter = g.run!.boosts
    const subtype = cardPool(g).iceSubtypes[i]
    encounter['type:' + subtype + ':' + target.uid] = 1
    runChoice(g, p, { card: target, rule: 'iceType', subtype },
      { encounter })
    g.logBoard({ kind: 'subtype', uid: target.uid }, L.line('corp', 'ice', L.text('{card} gains {types} this encounter',
      { card: L.card(target), types: subtypeName(subtype) }), L.card(p)))
  })

const afterimagePayConfirm = ask({ card: 'afterimage', choose: 'pay-stealth-to-bypass' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Pay 2 stealth credits to bypass {0}?', cardName(g.run!.ice!)), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      p.marks.used = g.serial
      return yield* afterimageRule.resolve({ g, p }, g.fund('runner', 2, { purpose: 'stealth', target: p, receipt: 'included' }))
    }
  })

const cordycepsChooseSecondIceTarget = ask({ card: 'cordyceps', choose: 'ice-on-attacked-server' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Spend 1 virus counter to swap ice?'),
    ice(g).filter((q) => q.server === g.run!.server && swapTargets(g, q).length),
    true,
    p,
    { verb: 'Swap', declineLabel: 'Keep counter', hint: msg('Pick ice here, then the ice it trades places with.') },
  ),
  function* ({ g, p }, firstIce): Flow {
    if (!firstIce) return
    const site = g.servers.find(s => s.id === firstIce.server)!
    return yield* cordycepsSwapIceTarget({ g, p, firstIce, site })
  })

type SelfModifyingCodeProgress =
  | CardContext & { cost: 'credits' }
  | CardContext & { cost: 'trash' }
const selfModifyingCodeRule = cardRule('self_modifying_code', function* (state: SelfModifyingCodeProgress): Flow {
  switch (state.cost) {
    case 'credits': {
      const { g, p } = state
      return yield* selfModifyingCodeRule.resolve({ cost: 'trash', g, p }, trashSelf.pay(g, p))
    }
    case 'trash': {
      const { g, p } = state
      yield* smcProgram({ g, p })
      return
    }
  }
}, (child, state) =>
  state.p.id === 'self_modifying_code' && (
    child.pays('runner', state.p, stackSearchCost, 'ability') ? { cost: 'credits' } :
    child.trash ? { cost: 'trash' } : false))

const afterimageRule = cardRule('afterimage', function* ({ g, p }: CardContext): Flow {
    const entry = bypass(g, p, L.amount('credits', L.credits(2, true)))
    g.claimPayment(entry)
  }, { owns: child => child.pays('runner', child.source, 2, 'stealth'),
    allows: (child, state) => child.pays('runner', state.p, 2, 'stealth') })

const cordycepsSwapIceTarget = ask({ card: 'cordyceps', choose: 'ice-to-swap' },
  ({ g, p, firstIce, site }: { g: Game; p: Piece; firstIce: Piece; site: Site }) => {
    const from = joinMessages([serverName(site.label), msg('ice {0}', site.ice.indexOf(firstIce) + 1)])
    return g.pick('runner', firstIce.rezzed ? msg('Swap with {0} on {1}', cardName(firstIce), from) : msg('Swap with {0}', from),
      swapTargets(g, firstIce), false, p, { verb: 'Swap' })
  },
  function* ({ g, p, firstIce }, b): Flow {
    if (b) {
      p.marks.used = g.serial
      if (viruses(g, p) > (p.counters.virus || 0)) return yield* useVirus(g, p, 1, firstIce, b)
      p.counters.virus--
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'virus', amount: -1 }, L.runner(L.text('Runner spends {counter} to swap ice', { counter: L.counter(1, 'virus') }), L.card(p)))
      swapIce(g, firstIce, b, 'runner')
    }
  })

const smcProgram = searchAndInstall('self_modifying_code', ({ g, p }: CardContext) => ({
  cards: g.runner.deck.filter(program), source: p, prompt: installFromStack,
}))
