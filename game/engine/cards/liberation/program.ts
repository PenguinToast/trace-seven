import { viruses, useVirus, needVirus } from '../shared/viruses.ts'
import { needHostIce, needIce, needIceType, needStrength, pumpTerms } from '../../breakRequirements.ts'
import { needThreat } from '../shared/events.ts'
import { needPayment } from '../../requirements.ts'
import { activated, needCounter, needOwnTurn, needCards } from '../../activated.ts'
import { addCounters } from '../shared/counters.ts'
import { describe, termsOffer } from '../../actionTerms.ts'
import { choiceLabels } from '../modeLabels.ts'
import type { Side } from '../../../types.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg, named } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit, usedThisRun } from '../../runLimits.ts'
import { declarationReason, runChoice } from '../../persistentChoices.ts'
import { publicCard } from '../../projection.ts'
import { bypass } from '../shared/runs.ts'
import { abilityMode, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  alternatives,
  breaker,
  counter,
  customBreak,
  threat,
} from '../shared/ice.ts'
import { accessBonus, once, earn, hostedIce, is, money, paid, pay, program, remove, place, spendPower } from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'
import { poolAfter } from '../../payments.ts'

// Strength is checked when the instruction resolves. Chisel or Devil Charm
// can put ice in range after the encounter has begun (CR 9.6.5d).
const bypassIce = { powerLimit: 3, removeAtThreat: 4 }
const pichacaoPass = { clicks: 1, returnOnRepeat: true } as const
const heliamphora = { trashHQ: 2 }
const canSpendOnMalandragem = (g: Game, p: Piece, ice?: Piece) =>
  !!ice && once(g, p) && p.counters.power > 0 && g.strength(ice) <= bypassIce.powerLimit
const audrey = { kind: 'break', amount: 2, counter: 'virus', gripPump: 3 } as const
const audreyPump = msg('Trash 1 grip card for +3 strength')
const audreyTerms = pumpTerms({ effect: msg('+{0} strength', audrey.gripPump), cost: msg('Trash a card from the grip') })
const bannerCost = 2
const bannerEffect = msg('This ice’s subroutines can’t end the run this encounter')
const spikeBoost = { strength: 9, cost: 2, threat: 4 }
const cupellationAccess = { cards: 2, cost: 1 }
const powerIncome = { initial: 2, gain: 2 }

const spikeOffer = describe(msg('Pay 2 credits for +9 strength'), {
  effect: msg('+{0} strength', spikeBoost.strength), cost: msg('{0}₡', spikeBoost.cost),
})
const bannerOffer = termsOffer({ effect: bannerEffect, cost: msg('Pay {0}₡', bannerCost) })

export const programCards: Record<string, Definition> = {
  audrey_v2: {
    counterBreak: { counter: audrey.counter, amount: audrey.amount, cost: 1 },
    ai: { discount: audrey },
    pumpTarget: (g, p) => viruses(g, p) > 0,
    // A private benefit affects the ordering of options only. It must never signal a pause.
    pumpBenefit: (g) => g.runner.hand.some((t) => t.id === 'strike_fund' || t.id === 'steelskin_scarring'),

    on: {
      accessTrash: orderAs('fixed', function* (g, p) {
        addCounters(g, p, 'virus')
      }),
    },
    abilities: alternatives(
      customBreak(
        '',
        audrey.amount,
        (g, p) => needVirus(g, p),
        named('{n} virus counter', { n: 1 }),
        function* (g, p) {
          return yield* useVirus(g, p, 1, undefined, undefined, true)
        },
      ),
      activated({
        kind: 'pump', publicTerms: audreyTerms, need: g => needCards(g.runner.hand, msg('Grip')),
      }, (g, p, _side, phase) => [
        {
          kind: 'ability',
          card: p.uid,
          ...labeled(joinMessages([audreyPump, ...(phase === 'encounter-ice' ? [] : [msg('expires immediately')])])),
          dynamic: 'pump',
          gripPump: audrey.gripPump,
          terms: audreyTerms(g, p, phase),
          exec: function* () {
            return yield* audreyV2AbilitiesExecTarget({ g, p })
          },
        },
      ]),
    ),
  },
  banner: {
    quickAbility: { badge: joinMessages([msg('Prevent'), msg('{0}₡', bannerCost)]),
      whenBlockedAtIce: g => !needIceType(g, 'barrier') },
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    abilities: activated({
      terms: bannerOffer.terms,
      need: (g, p, s, phase) => needIce(g, phase) ?? needIceType(g, 'barrier')
        ?? (g.run!.flags.noEtr ? declarationReason(g, 'noEnd', g.run!.ice, p) ?? msg('Already active.') : undefined)
        ?? needPayment(g, s, bannerCost, 'ability', p) ?? needStrength(g, p),
    }, (g, p, s) => [
      {
        kind: 'ability',
        card: p.uid,
        ...bannerOffer,
        exec: function* () {
          return yield* bannerRule.resolve({ g, p }, g.fund(s, bannerCost, { purpose: 'ability', target: p, receipt: 'included' }))
        },
      },
    ]),
  },
  monkeywrench: {
    hostIce: true,
    mod: {
      strength: (g, p, t) => (!is(t, 'ice') ? 0 : p.host === t ? -2 : p.host?.server === t?.server ? -1 : 0),
    },
  },
  curupira: {
    declineRest: { timing: 'encounter' },
    ai: { optional: { kind: 'bypass', cost: 'power' } },
    chargeBefore: (g, p, window) => window === 'approach-ice' && p.counters.power === 2 &&
      !!g.run?.ice && g.subtype(g.run.ice, 'barrier'),
    ...breaker('barrier', 1, 1, 1, 1),
    orderText: { encounter: msg('Spend 3 power counters to bypass this barrier.') },
    when: {
      encounter: (g, _p, t) => !!t && g.subtype(t, 'barrier'),
      fullBreak: (g, p, t) => t === p,
    },
    on: {
      encounter: optionalWhen((_g, p) => p.counters.power >= 3, function* (g, p) {
        return yield* curupiraOnEncounterConfirm({ g, p })
      }),
      fullBreak: orderAs('fixed', function* (g, p) {
        addCounters(g, p, 'power')
      }),
    },
  },
  laser_pointer: {
    declineRest: { timing: 'encounter' },
    ai: { optional: { kind: 'bypass', cost: 'trash' } },
    when: { encounter: (g, _p, t) => !!t && ['ap', 'destroyer', 'observer'].some(type =>
      g.cardPoolVersion >= 6 ? g.subtype(t, type) : is(t, type)) },
    on: {
      encounter: function* (g, p) {
        return yield* laserPointerOnEncounterConfirm({ g, p })
      },
    },
  },
  saci: {
    runnerPayoff: { credits: true },
    hostIce: true,
    installBefore: 'rez',
    when: { rez: hostedIce, derez: hostedIce },
    on: { rez: earn(3), derez: earn(3) },
  },
  shibboleth: { ...breaker('code gate', 1, 1, 2, 2), strength: (g) => (threat(g) >= 4 ? -2 : 0) },
  living_mural: {
    breaker: {
      type: 'sentry', breakCost: 1, pumpCost: 1, pump: 2,
      breaks: 1, target: 'hostServer',
    },
    hostIce: true,
    install: orderAs(g => threat(g) < 4 ? 'noTargets' : undefined, function* (g, p) {
      if (threat(g) >= 4) p.marks.pumped = g.serial
    }),
    strength: (g, p) => (p.marks.pumped === g.serial ? 3 : 0),
  },
  pichacao: {
    ai: { passHost: pichacaoPass },
    turnLimits: [turnLimit('Click without returning to grip', g => g.flags.gainedRunClick)],
    hostIce: true,
    installBefore: 'rez',
    when: { passIce: hostedIce },
    on: {
      passIce: function* (g, p) {
        return yield* pichacaoOnPassIceConfirm({ g, p })
      },
    },
  },
  slap_vandal: {
    hostIce: true,
    abilities: customBreak(
      needHostIce,
      1,
      { need: (g, p) => g.run?.boosts['used:' + p.uid] ? msg('Already used this encounter.') : undefined,
        cost: (g, p) => needPayment(g, 'runner', 1, 'ability', p) },
      1,
      function* (g, p) {
        g.run!.boosts['used:' + p.uid] = 1
        yield* g.fund('runner', 1, { purpose: 'ability', target: p })
      },
    ),
  },
  umbrella: {
    runnerPayoff: { draw: true },
    breaker: {
      type: 'code gate',
      breakCost: 2,
      breaks: 3, target: 'trojan',
      pump: 0,
      pumpCost: 0,
      onBreak: function* (g, p) {
        const first = g.active,
          second = first === 'runner' ? 'corp' : 'runner'
        return yield* umbrellaSecondChoiceConfirm({ g, p, first, second })
      },
    },
  },
  boi_tata: breaker(
    'sentry',
    (g) => (g.flags.trashedOwn ? 1 : 2),
    2,
    (g) => (g.flags.trashedOwn ? 2 : 3),
    3,
  ),
  heliamphora: {
    hosts: { side: 'corp', installed: false },
    declineRest: { timing: 'beforeArchivesAccess', hint: msg('Host this card instead of accessing it.'),
      quick: { action: 'host', question: 'host-instead-of-access' } },
    ai: { onPurge: heliamphora },
    when: {
      beforeArchivesAccess: (g, p, t) =>
        !!t && p.marks.breach !== g.serial * 10000 + g.flags['breach:archives'],
    },
    on: {
      beforeArchivesAccess: optionalWhen((_g, _p, t) => t?.zone === 'discard', function* (g, p, t) {
        return yield* heliamphoraHostConfirm({ g, p, t: t! })
      }),
      purge: function* (g, p) {
        const hand = g.corp.hand.slice(),
          chosen: Piece[] = []
        while (chosen.length < heliamphora.trashHQ && hand.length) chosen.push(hand.splice(g.random(hand.length), 1)[0])
        return yield* heliamphoraRule.resolve({ g, p }, g.trashMany(chosen, 'corp'))
      },
    },
  },
  cupellation: {
    hosts: { side: 'corp', installed: false, limit: 1, accepts: c => c.type !== 'agenda' },
    ai: { access: { server: 'hq', when: 'hosting', ...cupellationAccess } },
    accessBonus: (g, p, { server }) =>
      server === 'hq' && g.hosted(p).length ? cupellationAccess : 0,
    nonTrashAccess: true,
    declineRest: { timing: 'access', quick: { action: 'host' } },
    accessAbilities: (g, p, t) =>
      !is(t, 'agenda') && money(g, p) > 0 && !g.hosted(p).length
        ? [
            {
              kind: 'choice',
              creditCost: 1,
              poolAfter: poolAfter(g, 'runner', 1, money(g, p)),
              ...labeled(msg('Host on {0} · 1₡', cardName(p))),
              pickPurpose: 'host',
              pickVerb: 'Host · 1₡',
              exec: function* () {
                return yield* cupellationRule.resolve({ payment: 'access', g, p, t }, pay(g, p, 1))
              },
            },
          ]
        : [],
    when: { breach: g => !!g.run?.flags['breaching:hq'] },
    on: {
      breach: optionalWhen((g, p) => !!g.hosted(p).length && money(g, p) > 0, function* (g, p) {
        return yield* cupellationOnBreachConfirm({ g, p })
      }),
    },
  },
  malandragem: {
    declineRest: { timing: 'encounter' },
    ai: { bypassIce },
    turnLimits: [turnLimit('Power counter bypass')],
    install: place(2),
    orderText: { encounter: (g, p) => {
      if (!canSpendOnMalandragem(g, p, g.run?.ice)) return msg('Remove {0} from the game to bypass this ice.', cardName(p))
      if (p.counters.power === 1) return msg('Spend the last power counter to bypass this ice. Remove {0} from the game.', cardName(p))
      return threat(g) >= bypassIce.removeAtThreat ? msg('Spend 1 power counter or remove {0} from the game to bypass this ice.', cardName(p))
        : msg('Spend 1 power counter to bypass this ice.')
    } },
    on: {
      encounter: optionalWhen((g, p, t) => canSpendOnMalandragem(g, p, t) || threat(g) >= bypassIce.removeAtThreat, function* (g, p, t) {
        if (!t) return
        const spend = canSpendOnMalandragem(g, p, t)
        const banish = threat(g) >= bypassIce.removeAtThreat
        return yield* malandragemOnEncounterChoice({ g, p, spend, t, banish })
      }),
    },
  },
  physarum_entangler: {
    declineRest: { timing: 'encounter' },
    ai: { optional: { kind: 'bypass', cost: 'perSub' }, onPurge: { trashBypass: true } },
    hostIce: true,
    needsEncounterCredits: (g, p, ice) =>
      p.host === ice && !g.subtype(ice, 'barrier') && money(g, p) < g.subs(ice).length,
    when: { encounter: hostedIce },
    on: {
      encounter: optionalWhen((g, p, t) =>
        !!t && !g.subtype(t, 'barrier') && money(g, p) >= g.run!.subs.length, function* (g, p, t) {
        const cost = g.run!.subs.length
        return yield* physarumEntanglerOnEncounterConfirm({ g, p, cost, t })
      }),
      purge: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },
  coalescence: {
    quickAbility: { repeat: true, spend: { type: 'power', count: 1 }, whenBlockedAtIce: (g, p) => !needOwnTurn(g, p) },
    ai: { powerIncome },
    smartStop: runnerTiming.emergencyCredits,

    install: place(powerIncome.initial),
    abilities: paid(
      msg('Spend 1 power counter to gain 2 credits'),
      function* (g, p) {
        spendPower(g, p, 1, 'gainCredits')
        g.gain('runner', powerIncome.gain)
      },
      (g, p) => needOwnTurn(g, p) ?? needCounter(p, 'power'),
      'Gain 2₡',
    ),
  },
  lobisomem: {
    pumpTarget: (g, p, ice) =>
      g.subtype(ice, 'code gate') || (g.subtype(ice, 'barrier') && p.counters.power > 0),

    ...breaker('code gate', 1, 1, 1, 2),
    install: place(1),
    when: { fullBreak: (g, p, t) => t === p && !!g.run?.ice && g.subtype(g.run.ice, 'code gate') },
    on: { fullBreak: place(1) },
    abilities: customBreak(
      'barrier',
      999,
      (_g, p) => needCounter(p, 'power'),
      named('{n} power counter', { n: 1 }),
      'power',
    ),
  },
  muse: {
    hosts: { side: 'runner', installed: true, limit: 1,
      accepts: c => c.type === 'program' && !c.subtypes.includes('daemon') && !c.subtypes.includes('trojan') },
    install: function* (g, p) {
      return yield* museInstallChoice({ g, p })
    },
  },
  pressure_spike: {
    runLimits: [runLimit('+9 strength', undefined, g => !needThreat(g, spikeBoost.threat))],
    ...breaker('barrier', 1, 1, 2, 3),
    abilities: abilityMode('threat-pump', activated({
      kind: 'pump', publicTerms: pumpTerms(spikeOffer.terms),
      need: (g, p, side) => {
        if (!g.run) return msg('Only during a run.')
        if (usedThisRun(g, p)) return msg('Already used this run.')
        return needThreat(g, spikeBoost.threat) ?? needPayment(g, side, spikeBoost.cost, 'ability', p)
      },
    }, (g, p, side, phase) => phase !== 'encounter-ice' && phase !== 'outside-pump' ? [] : [
      {
        kind: 'ability',
        card: p.uid,
        ...spikeOffer,
        dynamic: 'pump',
        creditCost: spikeBoost.cost,
        exec: function* () {
          return yield* pressureSpikeRule.resolve({ g, p }, g.fund(side, spikeBoost.cost, { purpose: 'ability', target: p }))
        },
      },
    ]),
    ),
  },
}

const audreyV2AbilitiesExecTarget = ask({ card: 'audrey_v2', choose: 'grip-card-for-strength' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a card from the grip'), g.runner.hand, false, p, { purpose: 'trash' }),
  function* ({ g, p }, q): Flow {
    if (q) {
      return yield* audreyV2Rule.resolve({ g, p }, g.trash(q))
    }
  })

const bannerRule = cardRule('banner', function* ({ g, p }: CardContext): Flow {
    g.run!.flags.noEtr = 1
    const ice = g.run!.ice
    const entry = g.effect('payment', L.line('runner', 'economy', L.text('Runner spends {credits}', { credits: L.credits(bannerCost) }), L.card(p),
      publicCard(ice) ? L.text('{card}’s subroutines can’t end the run this encounter', { card: L.card(ice) })
        : bannerEffect))
    g.claimPayment(entry)
    const encounter = g.run!.boosts
    runChoice(g, p, { card: g.run!.ice!, rule: 'noEnd' },
      { encounter, noEtr: true })
  }, { owns: child => child.pays('runner', child.source, bannerCost, 'ability'),
    allows: (child, state) => child.pays(state.p.owner, state.p, bannerCost, 'ability') })

const curupiraOnEncounterConfirm = ask({ card: 'curupira', choose: 'spend-power-to-bypass' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Spend 3 power counters to bypass this barrier?'), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      counter(p, 'power', -3)
      bypass(g, p, L.amount('counter', L.counter(3, 'power')), { kind: 'counter', uid: p.uid, counter: 'power', amount: -3 })
    }
  })

const laserPointerOnEncounterConfirm = ask({ card: 'laser_pointer', choose: 'trash-to-bypass' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Trash {0} to bypass this ice?', cardName(p)), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* laserPointerRule.resolve({ g, p }, g.trashAsCost(p))
    }
  })

const pichacaoOnPassIceConfirm = ask({ card: 'pichacao', choose: 'gain-click' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Gain 1 click from {0}?', cardName(p)), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.changeClicks('runner', pichacaoPass.clicks, p)
      if (g.flags.gainedRunClick > 1) yield* g.uninstall(p, 'hand')
    }
  })

const umbrellaSecondChoiceConfirm = ask({ card: 'umbrella', choose: 'active-player-draw' },
  ({ g, p, first }: { g: Game; p: Piece; first: Side; second: 'corp' | 'runner' }) => g.yes(first, msg('Draw {0} card?', 1), p, 'draw'),
  function* ({ g, p, second, first }, firstDraws): Flow {
    return yield* umbrellaDrawConfirm({ g, p, second, firstDraws, first })
  })

const heliamphoraRule = cardRule('heliamphora', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.trash(p)
}, child => child.trash)

type CupellationProgress =
  | { g: Game; p: Piece; t: Piece; payment: 'access' }
  | { g: Game; p: Piece; cards: number; cost: number; payment: 'breach' }
  | { g: Game; cards: number; payment: 'hardware' }
  | Cupellation & { payment: 'hosted' }
const cupellationRule = cardRule('cupellation', function* (state: CupellationProgress): Flow {
  switch (state.payment) {
    case 'access': {
      const { g, p, t } = state
      return yield* clearCupellationHost({ g, p, t, hosted: g.hosted(t) })
    }
    case 'breach': {
      const { g, p, cards, cost } = state
      const entry = g.effect('payment', L.line('runner', 'economy', accessBonus(g, cards, L.credits(cost)), L.card(p)))
      g.claimPayment(entry)
      return yield* cupellationRule.resolve({ payment: 'hardware', g, cards }, g.trashAsCost(p))
    }
    case 'hardware': {
      const { g, cards } = state
      g.run!.extra += cards
      return
    }
    case 'hosted': {
      return yield* clearCupellationHost(state)
    }
  }
}, (child, state) =>
  state.payment === 'access' ? child.pays('runner', state.p, 1, 'ability') :
  state.payment === 'breach' ? child.pays('runner', state.p, state.cost, 'ability') : child.trash)

const cupellationOnBreachConfirm = ask({ card: 'cupellation', choose: 'pay-and-trash-for-extra-accesses' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Pay 1 and trash {0} to access 2 more cards?', cardName(p)), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      const { cards, cost } = cupellationAccess
      return yield* cupellationRule.resolve({ payment: 'breach', g, p, cards, cost }, g.fund('runner', cost, { purpose: 'ability', target: p, receipt: 'included' }))
    }
  })

const malandragemOnEncounterChoice = ask({ card: 'malandragem', choose: 'bypass-cost' },
  ({ g, p, spend, t, banish }: { g: Game; p: Piece; spend: boolean; t: Piece; banish: boolean }) => {
    const question = msg('Bypass {0}?', cardName(t))
    const prompt = spend && p.counters.power === 1
      ? joinMessages([question, msg('Spending the last counter removes {0} from the game.', cardName(p))], ' ') : question
    const opts = [
      { value: 'decline', ...labeled(msg('Don’t bypass')) },
      ...(spend ? [{ value: 'spend', ...labeled(msg(p.counters.power === 1
          ? 'Spend last counter' : 'Spend 1 power counter')) }] : []),
      ...(banish ? [{ value: 'remove', ...labeled(choiceLabels.malandragem.remove) }] : []),
    ]
    return g.choose('runner', prompt, opts, p, 'mode')
  },
  function* ({ g, p, spend }, i): Flow {
    if (!i) return
    const spentPower = i === 1 && spend
    if (spentPower) {
      p.marks.used = g.serial
      if (--p.counters.power === 0) remove(g, p)
    } else remove(g, p)
    bypass(g, p, spentPower ? L.amount('counter', L.counter(1, 'power')) : undefined,
      spentPower && p.zone === 'installed' ? { kind: 'counter', uid: p.uid, counter: 'power', amount: -1 } : undefined)
  })

const physarumEntanglerOnEncounterConfirm = ask({ card: 'physarum_entangler', choose: 'pay-to-bypass' },
  ({ g, p, cost, t }: { g: Game; p: Piece; cost: number; t: Piece | undefined }) => g.yes('runner', msg('Pay {0}₡ to bypass {1}?', cost, cardName(t!)), p, 'optional'),
  function* ({ g, p, cost }, answer): Flow {
    if (answer) {
      return yield* physarumEntanglerRule.resolve({ g, p, cost }, g.fund('runner', cost, { purpose: 'ability', target: p, receipt: 'included' }))
    }
  })

const museZones = [
  { value: 'deck', ...labeled(msg('Stack')) },
  { value: 'discard', ...labeled(msg('Heap')) },
  { value: 'hand', ...labeled(msg('Grip')) },
] as const
type MuseSearch = CardContext & { zone: typeof museZones[number]['value'] }

const museInstallChoice = ask({ card: 'muse', choose: 'search-zone' },
  ({ g, p }: CardContext) => g.choose(
    'runner',
    msg('Where should {0} search?', cardName(p)),
    [...museZones],
    p,
  ),
  function* ({ g, p }, i): Flow {
    return yield* museInstallTarget({ g, p, zone: museZones[i].value })
  })

const pressureSpikeRule = cardRule('pressure_spike', function* ({ g, p }: CardContext): Flow {
    g.run!.flags[p.uid] = 1
    g.boost(p, spikeBoost.strength)
  }, { owns: child => child.pays('runner', child.source, spikeBoost.cost, 'ability'),
    allows: (child, state) => child.pays(state.p.owner, state.p, spikeBoost.cost, 'ability') })

const audreyV2Rule = cardRule('audrey_v2', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.boost(p, audrey.gripPump)
}, { owns: child => child.trash })

const laserPointerRule = cardRule('laser_pointer', function* ({ g, p }: CardContext): Flow {
    bypass(g, p)
  }, child => child.trash)

const umbrellaDrawConfirm = ask({ card: 'umbrella', choose: 'inactive-player-draw' },
  ({ g, p, second }: { g: Game; p: Piece; second: 'corp' | 'runner'; firstDraws: boolean; first: Side }) => g.yes(second, msg('Draw {0} card?', 1), p, 'draw'),
  function* ({ g, firstDraws, first, second }, secondDraws): Flow {
    if (firstDraws && secondDraws) yield* g.drawTogether()
    else if (firstDraws || secondDraws) yield* g.draw(firstDraws ? first : second, 1)
  })

const physarumEntanglerRule = cardRule('physarum_entangler', function* ({ g, p, cost }: { g: Game; p: Piece; cost: number }): Flow {
    const entry = bypass(g, p, cost ? L.amount('credits', L.credits(cost)) : undefined)
    if (cost) g.claimPayment(entry)
  }, (child, state) => child.pays('runner', state.p, state.cost, 'ability'))

const museInstallTarget = ask({ card: 'muse', choose: 'non-daemon-program' },
  ({ g, p, zone }: MuseSearch) => {
    const source = g.runner[zone]
    return g.pick(
      'runner',
      msg('Choose a non-daemon program'),
      source.filter(
        (t) => program(t) && !is(t, 'daemon') && g.canInstall(is(t, 'trojan') ? t : t.snapshot({ host: p })),
      ),
      zone === 'deck',
      p,
      { installDiscount: 0, installHost: t => is(t, 'trojan') ? undefined : p,
        emptyHint: zone === 'deck' ? msg('No card can be installed now') : undefined },
    )
  },
  function* ({ g, p, zone }, q): Flow {
    if (zone === 'deck') g.shuffle('runner')
    if (q) {
      if (!is(q, 'trojan')) q.host = p
      return yield* museRule.resolve({ q }, g.install(q))
    }
  })

const museRule = cardRule('muse', function* ({ q }: { q: Piece }): Flow {
    if (q.zone !== 'installed') q.host = undefined
  }, { owns: child => child.install })

const heliamphoraHostConfirm = ask({ card: 'heliamphora', choose: 'host-instead-of-access' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', msg('Host {0} instead of accessing it?', t.faceup ? cardName(t) : msg('a facedown card')), p),
  function* (
    { g, p, t }, accepted,
  ): Flow {
    if (!accepted) return
    p.marks.breach = g.serial * 10000 + g.flags['breach:archives']
    g.host(p, t)
  })

type Cupellation = { g: Game; p: Piece; t: Piece; hosted: Piece[] }

function* clearCupellationHost(data: Cupellation): Flow {
  const { g, p, t, hosted } = data
  const card = hosted.shift()
  if (card) return yield* cupellationRule.resolve({ ...data, payment: 'hosted' }, g.trashAsCost(card))
  g.host(p, t)
}
