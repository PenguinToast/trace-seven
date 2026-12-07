import type { Side } from '../../../types.ts'
import { after, follow } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg, named } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit, usedThisRun } from '../../runLimits.ts'
import { runChoice } from '../../persistentChoices.ts'
import { publicCard } from '../../projection.ts'
import { bypass } from '../shared/runs.ts'
import { abilityMode, optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
import {
  alternatives,
  breaker,
  counter,
  customBreak,
  is as iceIs,
  threat,
} from '../shared/ice.ts'
import { accessBonus, once, earn, hostedIce, is, money, own, paid, pay, program, remove, place, spendPower } from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'
import { poolAfter } from '../../payments.ts'

// Strength is checked when the instruction resolves. Chisel or Devil Charm
// can put ice in range after the encounter has begun (CR 9.6.5d).
const bypassIce = { powerLimit: 3, removeAtThreat: 4 }
const canSpendOnMalandragem = (g: Game, p: Piece, ice?: Piece) =>
  !!ice && once(g, p) && p.counters.power > 0 && g.strength(ice) <= bypassIce.powerLimit
const audrey = { kind: 'break', amount: 2, counter: 'virus', gripPump: 3 } as const
const cupellationAccess = { cards: 2, cost: 1 }

export const programCards: Record<string, Definition> = {
  audrey_v2: {
    ai: { discount: audrey },
    pumpTarget: (g, p) => p.counters.virus > 0,
    // A private benefit affects the ordering of options only. It must never signal a pause.
    pumpBenefit: (g) => g.runner.hand.some((t) => t.id === 'strike_fund' || t.id === 'steelskin_scarring'),

    on: {
      accessTrash: orderAs('fixed', function* (g, p) {
        counter(p, 'virus', 1)
      }),
    },
    abilities: alternatives(
      customBreak(
        '',
        audrey.amount,
        (g, p) => p.counters.virus > 0,
        named('{n} virus counter', { n: 1 }),
        function* (g, p) {
          counter(p, 'virus', -1)
        },
      ),
      (g, p, side, phase) =>
        side === 'runner' && g.runner.hand.length
          ? [
              {
                kind: 'ability',
                card: p.uid,
                ...labeled(joinMessages([msg('Trash 1 grip card for +3 strength'), ...(phase === 'encounter-ice' ? [] : [msg('expires immediately')])])),
                dynamic: 'pump',
                exec: function* () {
                  return yield* follow(g.pick('runner', msg('Trash a card from the grip'), g.runner.hand, false, p, { purpose: 'trash' }), audreyV2AbilitiesExecAfterPick, { g, p })
                },
              },
            ]
          : [],
    ),
  },
  banner: {
    smartStop: ({ game }) => !!game.run?.subs.some((s) => !s.broken && !s.fired),

    abilities: (g, p, s, phase) =>
      s === 'runner' &&
      phase === 'encounter-ice' &&
      !!g.run?.ice &&
      g.subtype(g.run.ice, 'barrier') &&
      !g.run!.flags.noEtr &&
      g.money(s, 'ability', p) >= 2 &&
      g.strength(p) >= g.strength(g.run!.ice!)
        ? [
            {
              kind: 'ability',
              card: p.uid,
              ...labeled(msg('Pay 2 credits to prevent this barrier ending the run')),
              exec: function* () {
                return yield* follow(g.fund(s, 2, { purpose: 'ability', target: p, receipt: 'included' }), bannerAbilitiesExecAfterFund, { g, p })
              },
            },
          ]
        : [],
  },
  monkeywrench: {
    hostIce: true,
    mod: {
      strength: (g, p, t) => (!is(t, 'ice') ? 0 : p.host === t ? -2 : p.host?.server === t?.server ? -1 : 0),
    },
  },
  curupira: {
    chargeBefore: (g, p, window) => window === 'approach-ice' && p.counters.power === 2 &&
      !!g.run?.ice && g.subtype(g.run.ice, 'barrier'),
    ...breaker('barrier', 1, 1, 1, 1),
    orderText: { encounter: msg('Spend 3 power counters to bypass this barrier.') },
    when: {
      encounter: (g, p, t) => !!t && g.subtype(t, 'barrier') &&
        (g.replayRule !== 'funded-curupira' || p.counters.power >= 3),
      fullBreak: (g, p, t) => t === p,
    },
    on: {
      encounter: optionalWhen((_g, p) => p.counters.power >= 3, function* (g, p) {
        return yield* follow(g.yes('runner', msg('Spend 3 power counters to bypass this barrier?'), p), curupiraOnEncounterAfterYes, { g, p })
      }),
      fullBreak: orderAs('fixed', function* (g, p) {
        counter(p, 'power', 1)
      }),
    },
  },
  laser_pointer: {
    when: { encounter: (g, p, t) => is(t, 'ap') || is(t, 'destroyer') || is(t, 'observer') },
    on: {
      encounter: function* (g, p) {
        return yield* follow(g.yes('runner', msg('Trash Laser Pointer to bypass this ice?'), p), laserPointerOnEncounterAfterYes, { g, p })
      },
    },
  },
  saci: {
    hostIce: true,
    installBefore: 'rez',
    when: { rez: hostedIce, derez: hostedIce },
    on: { rez: earn(3), derez: earn(3) },
  },
  shibboleth: { ...breaker('code gate', 1, 1, 2, 2), strength: (g) => (threat(g) >= 4 ? -2 : 0) },
  living_mural: {
    ...breaker('sentry', 1, (g, p) => (p.host?.server && g.run?.ice?.server === p.host.server ? 1 : 0), 1, 2),
    hostIce: true,
    install: orderAs(g => threat(g) < 4 ? 'noTargets' : undefined, function* (g, p) {
      if (threat(g) >= 4) p.marks.pumped = g.serial
    }),
    strength: (g, p) => (p.marks.pumped === g.serial ? 3 : 0),
  },
  pichacao: {
    turnLimits: [turnLimit('Click without returning to grip', g => g.flags.gainedRunClick)],
    hostIce: true,
    installBefore: 'rez',
    when: { passIce: hostedIce },
    on: {
      passIce: function* (g, p) {
        return yield* follow(g.yes('runner', msg('Gain 1 click from Pichação?'), p), pichacaoOnPassIceAfterYes, { g, p })
      },
    },
  },
  slap_vandal: {
    hostIce: true,
    abilities: customBreak(
      '',
      1,
      (g, p) =>
        g.run?.ice === p.host && !g.run?.boosts['used:' + p.uid] && g.money('runner', 'ability', p) >= 1,
      1,
      function* (g, p) {
        g.run!.boosts['used:' + p.uid] = 1
        yield* g.fund('runner', 1, { purpose: 'ability', target: p })
      },
    ),
  },
  umbrella: {
    breaker: {
      type: 'code gate',
      breakCost: 2,
      breaks: (g, p, t) => (g.rig.some((q) => iceIs(q, 'trojan') && q.host === t) ? 3 : 0),
      pump: 0,
      pumpCost: 0,
      onBreak: function* (g, p) {
        const first = g.active,
          second = first === 'runner' ? 'corp' : 'runner'
        return yield* follow(g.yes(first, msg('Draw {0} card?', 1), p, 'draw'), umbrellaSecondChoice, { g, p, second, first })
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
    when: {
      beforeArchivesAccess: (g, p, t) =>
        !!t && p.marks.breach !== g.serial * 10000 + g.flags['breach:archives'],
    },
    on: {
      beforeArchivesAccess: function* (g, p, t) {
        if (t?.zone !== 'discard') return
        const choice = g.yes('runner', msg('Host {0} instead of accessing it?', t.faceup ? cardName(t.card.title) : msg('a facedown card')), p)
        return yield* follow(choice, heliamphoraHost, { g, p, t })
      },
      purge: function* (g, p) {
        const hand = g.corp.hand.slice(),
          chosen: Piece[] = []
        while (chosen.length < 2 && hand.length) chosen.push(hand.splice(g.random(hand.length), 1)[0])
        return yield* follow(g.trashMany(chosen, 'corp'), heliamphoraOnPurgeAfterTrashMany, { g, p })
      },
    },
  },
  cupellation: {
    ai: { access: { server: 'hq', when: 'hosting', ...cupellationAccess } },
    accessBonus: (g, p, { server }) =>
      server === 'hq' && g.hosted(p).length ? cupellationAccess : 0,
    nonTrashAccess: true,
    accessAbilities: (g, p, t) =>
      !is(t, 'agenda') && money(g, p) > 0 && !g.hosted(p).length
        ? [
            {
              kind: 'choice',
              creditCost: 1,
              poolAfter: poolAfter(g, 'runner', 1, money(g, p)),
              ...labeled(msg('Host on Cupellation · 1₡')),
              pickVerb: 'Host · 1₡',
              exec: function* () {
                return yield* follow(pay(g, p, 1), cupellationAccessAbilitiesExecAfterPay, { g, p, t })
              },
            },
          ]
        : [],
    when: { breach: g => !!g.run?.flags['breaching:hq'] },
    on: {
      breach: optionalWhen((g, p) => !!g.hosted(p).length && money(g, p) > 0, function* (g, p) {
        return yield* follow(g.yes('runner', msg('Pay 1 and trash Cupellation to access 2 more cards?'), p), cupellationOnBreachAfterYes, { g, p })
      }),
    },
  },
  malandragem: {
    ai: { bypassIce },
    turnLimits: [turnLimit('Power counter bypass')],
    install: place(2),
    orderText: { encounter: (g, p) => {
      if (!canSpendOnMalandragem(g, p, g.run?.ice)) return msg('Remove Malandragem from the game to bypass this ice.')
      if (p.counters.power === 1) return msg('Spend the last power counter to bypass this ice. Remove Malandragem from the game.')
      return threat(g) >= bypassIce.removeAtThreat ? msg('Spend 1 power counter or remove Malandragem from the game to bypass this ice.')
        : msg('Spend 1 power counter to bypass this ice.')
    } },
    on: {
      encounter: optionalWhen((g, p, t) => canSpendOnMalandragem(g, p, t) || threat(g) >= bypassIce.removeAtThreat, function* (g, p, t) {
        if (!t) return
        const spend = canSpendOnMalandragem(g, p, t)
        const banish = threat(g) >= bypassIce.removeAtThreat
        const opts = [
          { value: 'decline', ...labeled(msg('Don’t bypass')) },
          ...(spend ? [{ value: 'spend', ...labeled(msg(p.counters.power === 1
            ? 'Spend last counter' : 'Spend 1 power counter')) }] : []),
          ...(banish ? [{ value: 'remove', ...labeled(msg('Remove Malandragem from game')) }] : []),
        ]
        const question = msg('Bypass {0}?', cardName(t.card.title))
        const prompt = spend && p.counters.power === 1
          ? joinMessages([question, msg('Spending the last counter removes Malandragem from the game.')], ' ') : question
        return yield* follow(g.choose('runner', prompt, opts, p, 'mode'), malandragemOnEncounterAfterChoose, { g, p, spend })
      }),
    },
  },
  physarum_entangler: {
    hostIce: true,
    needsEncounterCredits: (g, p, ice) =>
      p.host === ice && !g.subtype(ice, 'barrier') && money(g, p) < g.subs(ice).length,
    when: { encounter: hostedIce },
    on: {
      encounter: optionalWhen((g, p, t) =>
        !!t && !g.subtype(t, 'barrier') && money(g, p) >= g.run!.subs.length, function* (g, p, t) {
        const n = g.run!.subs.length
        return yield* follow(g.yes('runner', msg('Pay {0}₡ to bypass {1}?', n, cardName(t!.card.title)), p), physarumEntanglerOnEncounterAfterYes, { g, p, n })
      }),
      purge: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },
  coalescence: {
    smartStop: runnerTiming.emergencyCredits,

    install: place(2),
    abilities: paid(
      'Spend 1 power counter to gain 2 credits',
      function* (g, p) {
        spendPower(g, p, 1, 'gainCredits')
        g.gain('runner', 2)
      },
      (g, p) => own(g) && p.counters.power > 0,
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
      (g, p) => p.counters.power > 0,
      named('{n} power counter', { n: 1 }),
      'power',
    ),
  },
  muse: {
    install: function* (g, p) {
      return yield* follow(g.choose(
        'runner',
        msg('Where should Muse search?'),
        [
          { value: 'deck', ...labeled(msg('Stack')) },
          { value: 'discard', ...labeled(msg('Heap')) },
          { value: 'hand', ...labeled(msg('Grip')) },
        ],
        p,
      ), museInstallAfterChoose, { g, p })
    },
  },
  pressure_spike: {
    runLimits: [runLimit('+9 strength', undefined, g => threat(g) >= 4)],
    ...breaker('barrier', 1, 1, 2, 3),
    abilities: abilityMode('threat-pump', (g, p, side, phase) =>
      side === 'runner' &&
      (phase === 'encounter-ice' || phase === 'outside-pump') &&
      g.run &&
      !usedThisRun(g, p) &&
      g.money(side, 'ability', p) >= 2 &&
      threat(g) >= 4
        ? [
            {
              kind: 'ability',
              card: p.uid,
              ...labeled(msg('Pay 2 credits for +9 strength')),
              dynamic: 'pump',
              creditCost: 2,
              exec: function* () {
                return yield* follow(g.fund(side, 2, { purpose: 'ability', target: p }), pressureSpikeAbilitiesExecAfterFund, { g, p })
              },
            },
          ]
        : [],
    ),
  },
}

const audreyV2AbilitiesExecAfterPick = after('audrey_v2', 'abilities-exec-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      return yield* follow(g.trash(q), audreyV2AbilitiesExecAfterTrash, { g, p })
    }
  })

const bannerAbilitiesExecAfterFund = after('banner', 'abilities-exec-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.run!.flags.noEtr = 1
    const ice = g.run!.ice
    g.log(L.line('runner', 'economy', L.text('Runner spends {credits}', { credits: L.credits(2) }), L.card(p.card.title),
      publicCard(ice) ? L.text('{card}’s subroutines can’t end the run this encounter', { card: L.card(ice.card.title) })
        : L.msg('This ice’s subroutines can’t end the run this encounter')))
    const encounter = g.run!.boosts
    runChoice(g, p, { card: g.run!.ice!, effect: msg('This ice’s subroutines can’t end the run this encounter.') },
      { encounter, noEtr: true })
  })

const curupiraOnEncounterAfterYes = after('curupira', 'on-encounter-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      counter(p, 'power', -3)
      bypass(g, p, L.amount('counter', L.counter(3, 'power')))
    }
  })

const laserPointerOnEncounterAfterYes = after('laser_pointer', 'on-encounter-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.trash(p), laserPointerOnEncounterAfterTrash, { g, p })
    }
  })

const pichacaoOnPassIceAfterYes = after('pichacao', 'on-pass-ice-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.changeClicks('runner', 1, p)
      if (g.flags.gainedRunClick > 1) yield* g.uninstall(p, 'hand')
    }
  })

const umbrellaSecondChoice = after('umbrella', 'second-choice',
  function* ({ g, p, second, first }: { g: Game; p: Piece; second: 'corp' | 'runner'; first: Side }, a: boolean): Flow {
    return yield* follow(g.yes(second, msg('Draw {0} card?', 1), p, 'draw'), umbrellaDraw, { g, a, first, second })
  })

const heliamphoraOnPurgeAfterTrashMany = after('heliamphora', 'on-purge-after-trash-many',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.trash(p)
  })

const cupellationAccessAbilitiesExecAfterPay = after('cupellation', 'access-abilities-exec-after-pay',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    return yield* clearCupellationHost({ g, p, t, hosted: g.hosted(t) })
  })

const cupellationOnBreachAfterYes = after('cupellation', 'on-breach-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      const { cards, cost } = cupellationAccess
      return yield* follow(g.fund('runner', cost, { purpose: 'ability', target: p, receipt: 'included' }), cupellationOnBreachAfterFund, { g, p, cards, cost })
    }
  })

const malandragemOnEncounterAfterChoose = after('malandragem', 'on-encounter-after-choose',
  function* ({ g, p, spend }: { g: Game; p: Piece; spend: boolean }, i: number): Flow {
    if (!i) return
    const spentPower = i === 1 && spend
    if (spentPower) {
      p.marks.used = g.serial
      if (--p.counters.power === 0) remove(g, p)
    } else remove(g, p)
    bypass(g, p, spentPower ? L.amount('counter', L.counter(1, 'power')) : undefined)
  })

const physarumEntanglerOnEncounterAfterYes = after('physarum_entangler', 'on-encounter-after-yes',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.fund('runner', n, { purpose: 'ability', target: p, receipt: 'included' }), physarumEntanglerOnEncounterAfterFund, { g, p, n })
    }
  })

const museInstallAfterChoose = after('muse', 'install-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    const source = [g.runner.deck, g.runner.discard, g.runner.hand][i]
    return yield* follow(g.pick(
      'runner',
      msg('Choose a non-daemon program'),
      source.filter(
        (t) => program(t) && !is(t, 'daemon') && g.canInstall(is(t, 'trojan') ? t : { ...t, host: p }),
      ),
      i === 0,
      p,
      { installDiscount: 0 },
    ), museInstallAfterPick, { g, p, i })
  })

const pressureSpikeAbilitiesExecAfterFund = after('pressure_spike', 'abilities-exec-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.run!.flags[p.uid] = 1
    g.boost(p, 9)
  })

const audreyV2AbilitiesExecAfterTrash = after('audrey_v2', 'abilities-exec-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.boost(p, audrey.gripPump)
  })

const laserPointerOnEncounterAfterTrash = after('laser_pointer', 'on-encounter-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    bypass(g, p)
  })

const umbrellaDraw = after('umbrella', 'resolve-draws',
  function* ({ g, a, first, second }: { g: Game; a: boolean; first: Side; second: 'corp' | 'runner' }, b: boolean): Flow {
    if (a && b) yield* g.drawTogether()
    else if (a || b) yield* g.draw(a ? first : second, 1)
  })

const cupellationOnBreachAfterFund = after('cupellation', 'on-breach-after-fund',
  function* ({ g, p, cards, cost }: { g: Game; p: Piece; cards: number; cost: number }): Flow {
    g.log(L.line('runner', 'economy', accessBonus(g, cards, L.credits(cost)), L.card(p.card.title)))
    return yield* follow(g.trash(p), cupellationOnBreachAfterTrash, { g, cards })
  })

const physarumEntanglerOnEncounterAfterFund = after('physarum_entangler', 'on-encounter-after-fund',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }): Flow {
    bypass(g, p, n ? L.amount('credits', L.credits(n)) : undefined)
  })

const museInstallAfterPick = after('muse', 'install-after-pick',
  function* ({ g, p, i }: { g: Game; p: Piece; i: number }, q: Piece | undefined): Flow {
    if (i === 0) g.shuffle('runner')
    if (q) {
      if (!is(q, 'trojan')) q.host = p
      return yield* follow(g.install(q), museInstallAfterInstall, { q })
    }
  })

const cupellationOnBreachAfterTrash = after('cupellation', 'on-breach-after-trash',
  function* ({ g, cards }: { g: Game; cards: number }): Flow {
    g.run!.extra += cards
  })

const museInstallAfterInstall = after('muse', 'install-after-install',
  function* ({ q }: { q: Piece }): Flow {
    if (q.zone !== 'installed') q.host = undefined
  })

const heliamphoraHost = after('heliamphora', 'host', function* (
  { g, p, t }: { g: Game; p: Piece; t: Piece }, accepted: boolean,
): Flow {
  if (!accepted) return
  p.marks.breach = g.serial * 10000 + g.flags['breach:archives']
  g.host(p, t)
})

type Cupellation = { g: Game; p: Piece; t: Piece; hosted: Piece[] }
const cupellationTrashed = after('cupellation', 'trashHosted', clearCupellationHost)
function* clearCupellationHost(data: Cupellation): Flow {
  const { g, p, t, hosted } = data
  const card = hosted.shift()
  if (card) return yield* follow(g.trash(card), cupellationTrashed, data)
  g.host(p, t)
}
