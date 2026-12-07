import { after, follow, question, request } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { runChoice, turnChoice } from '../../persistentChoices.ts'
import { turnLimit } from '../../turnLimits.ts'
import { encountersThisRun, runLimit } from '../../runLimits.ts'
import { cards } from '../../../catalog.ts'
import type { Card } from '../../../catalog.ts'
import { hostedInstallChoices, hostedInstallLabel } from '../../installPlan.ts'
import { abilityMode, choosePrint, duringRun, optionalWhen, orderAs } from '../../api.ts'
import type { Decision, Definition, Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import { link } from '../shared/events.ts'
import { campaignOrder } from '../shared/gateway.ts'
import {
  C,
  R,
  ability,
  addPowerOnce,
  both,
  credit,
  earned,
  equipment,
  firstVirus,
  increase,
  loaded,
  onStart,
  once,
  own,
  power,
  startCredit,
  trash,
  used,
} from '../shared/resources.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const cafeDiscount = (g: Game, p: Piece) => once(g, p) && own(g, p)
  ? g.rig.filter(t => t.card.unique && g.subtype(t, 'connection')).length : 0

const companion = (allowed: Definition['creditFor'], excess: Effect): Definition => ({
  creditFor: allowed,
  when: { turnStart: own, turnEnd: (g, p) => own(g, p) && credit(p) >= 3 },
  on: { turnStart: startCredit, steal: startCredit, turnEnd: excess },
})

const paidTurn = (n: number): Effect =>
  function* (g, p) {
    if (g.money(R) < n) return yield* g.trash(p)
    return yield* follow(g.yes(R, msg('Pay {0} credit to keep {1}?', n, cardName(p.card.title)), p),
      companionPayment, { g, p, n })
  }

const canSpendViruses = (g: Game) => g.rig.reduce((sum, t) => sum + (t.counters.virus || 0), 0) >= 2

const nihilist = firstVirus('Virus counter gain', orderAs('fixed', function* (g, p) {
  increase(p, 'virus', 2)
}))

export const resourceCards: Record<string, Definition> = {
  climactic_showdown: {
    ...onStart(function* (g, p) {
      g.removeFromGame(p)
      const servers = g.servers.filter((s) => s.ice.length)
      if (!servers.length) return
      return yield* follow(g.choose(
            R,
            msg('Challenge a server'),
            servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
            undefined,
            'targetServer',
          ), showdownChooseIce, { g, p, servers })
    }),
  },
  fencer_fueno: companion((g) => duringRun(g) && !!g.run?.successful, paidTurn(1)),
  the_nihilist: {
    turnLimits: nihilist.turnLimits,
    purgeBefore: { 'start-window': canSpendViruses },
    readsStackAtTurnStart: canSpendViruses,
    orderText: { turnStart: g => canSpendViruses(g)
      ? msg('May spend 2 virus counters to draw 2 unless the Corp trashes the top card of R&D.')
      : msg('Needs 2 virus counters. Resolving now has no effect.') },
    when: { ...nihilist.when, turnStart: own },
    on: {
      ...nihilist.on,
      turnStart: optionalWhen(canSpendViruses, function* (g, p) {
        return yield* follow(g.yes(R, {
          prompt: msg('Spend 2 virus counters to draw 2? The Corp can stop the draw by trashing the top card of R&D.'),
          yes: msg('Spend 2 counters'), no: msg('Keep counters'),
        }, p), nihilistPayViruses, { g, p })
      }),
    },
  },
  trickster_taka: companion(
    (g, p, k, t) => duringRun(g) && (k === 'ability' || k === 'stealth') && t?.card.type === 'program',
    function* (g, p) {
      return yield* follow(g.yes(R, msg('Take a tag to keep Trickster Taka?'), p), takaPayUpkeep, { g, p })
    },
  ),
  baklan_bochkin: {
    runLimits: [runLimit('Power on first encounter', encountersThisRun)],
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ threshold: power(p) }),
    when: { encounter: g => duringRun(g) && encountersThisRun(g) === 1 },
    on: { encounter: earned },
    abilities: ability(
      'Trash Baklan · Derez if able and take 1 tag',
      function* (g, p) {
        const t = g.run!.ice!
        const total = power(p)
        const strength = g.strength(t)
        return yield* follow(g.choose(
            R,
            msg('Spend how many power counters? Trash Baklan and take 1 tag either way.'),
            Array.from({ length: total + 1 }, (_, i) => ({
              value: String(total - i), mode: total - i,
              ...labeled(joinMessages([msg('{0}', total - i), msg(total - i >= strength ? 'Derez' : 'No derez')])),
            })),
            p,
          ), bochkinSpendPower, { g, p, total, t })
      },
      0,
      (g, p) => g.run?.phase === 'encounter-ice' && !!g.run.ice,
    ),
  },
  the_class_act: {
    turnLimits: [turnLimit('Draw selection', g => g.flags['draw:runner'])],
    orderText: { beforeDraw: msg('On your first draw only, look at 1 extra card and put 1 on the bottom.') },
    couldReact: { beforeDraw: (g, _p, t) => t?.owner !== C && !g.flags['draw:runner'] },
    when: {
      turnEnd: (g, p) => p.installed === g.serial,
      beforeDraw: (g, p, t) => t?.owner === R && g.flags['draw:runner'] === 1,
    },
    on: {
      turnEnd: function* (g) {
        yield* g.draw(R, 4)
      },
      beforeDraw: function* (g, p) {
        used(g, p)
        const options = g.runner.deck.slice(0, g.flags.drawing + 1)
        if (options.length) g.log(L.event(L.msg('Top of stack'), L.list(options.map((q) => q.card.title))), R)
        return yield* follow(g.pick(R, msg('Put one card on the bottom of the stack'), options, false, p, {
          purpose: 'discard', fromTop: options, verb: 'To bottom',
          hint: g.runner.deck.length <= g.flags.drawing
            ? msg('You will still draw the whole stack, including this card.')
            : options.length === 2 ? msg('Draw the other card.') : msg('Draw the other {0} cards.', options.length - 1),
        }), classActBottomCard, { g })
      },
    },
  },
  the_artist: {
    turnLimits: [
      turnLimit('Income'),
      turnLimit('Discounted install', (g, p) => p.marks.equipped === g.serial),
    ],
    abilities: both(
      abilityMode(
        'gain',
        ability(
          'Spend 1 click to gain 2 credits',
          function* (g, p) {
            used(g, p)
            g.gain(R, 2)
          },
          1,
          once,
        ),
      ),
      abilityMode(
        'install',
        ability(
          'Spend 1 click to install equipment at a discount',
          function* (g, p) {
            p.marks.equipped = g.serial
            return yield* follow(g.pick(
              R,
              msg('Install from grip'),
              g.runner.hand.filter((t) => equipment(t) && g.canInstall(t, 1)),
              false,
              p,
              { installDiscount: 1 },
            ), artistInstall, { g })
          },
          1,
          (g, p) =>
            p.marks.equipped !== g.serial && g.runner.hand.some((t) => equipment(t) && g.canInstall(t, 1)),
        ),
      ),
    ),
  },
  whistleblower: {
    on: {
      success: function* (g, p) {
        return yield* follow(g.yes(R, msg('Trash to name an agenda?'), p), whistleblowerOfferAgendas, { g, p })
      },
    },
  },
  paladin_poemu: companion(
    (g, p, k, t) => !!t && k === 'install' && !g.subtype(t, 'connection'),
    function* (g, p) {
      return yield* follow(g.pick(R, msg('Trash one installed card'), g.rig, false, p, { purpose: 'trash' }), paladinTrashCard, { g })
    },
  ),
  penumbral_toolkit: {
    cost: (g) => (g.flags['success:hq'] ? -2 : 0),
    install: loaded(4),
    empty: trash,
    creditFor: duringRun,
  },
  the_back: {
    // A later install could reveal a private Q-Loop peek. Other viewers can
    // see this turn's new copy spend its limit only when it actually charges.
    turnLimits: [turnLimit('Power gain', g => g.flags.hardwareUsesInRun,
      (g, p, viewer) => viewer === R || viewer === 'omni' || p.installed !== g.serial || !once(g, p))],
    when: { usedHardware: (g) => duringRun(g) && g.flags.hardwareUsesInRun === 1 },
    on: { usedHardware: addPowerOnce },
    abilities: ability(
      'Spend 1 click and remove to recover cards',
      function* (g, p) {
        const n = 2 * power(p)
        g.removeFromGame(p)
        return yield* recoverWithTheBack(g, n, 0)
      },
      1,
    ),
  },
  paules_cafe: {
    turnLimits: [turnLimit('Install discount', undefined, own)],
    installCostResets: (g, p) => cafeDiscount(g, p) > 0,
    responseInstall: (g, p) => ({ targets: hostedInstallChoices(g, p, cafeDiscount(g, p), 1) }),
    smartStop: runnerTiming.installWindow,

    abilities: both(
      abilityMode(
        'host',
        ability(
          'Spend 1 click to host equipment',
          function* (g, p) {
            return yield* follow(g.pick(R, msg('Host equipment on {0}', cardName(p.card.title)), g.runner.hand.filter(equipment), false, undefined, {
              purpose: 'host', hint: msg('It stays uninstalled until you pay to install it.'),
            }), cafeHost, { g, p })
          },
          1,
          (g) => g.runner.hand.some(equipment),
        ),
      ),
      abilityMode(
        'install',
        ability(
          (g, p) => hostedInstallLabel(g, p, cafeDiscount(g, p), 1),
          function* (g, p) {
            const discount = cafeDiscount(g, p)
            return yield* follow(g.fund(R, 1), cafeChooseInstall, { g, p, discount })
          },
          0,
          (g, p) => g.money(R) >= 1 && g.hosted(p).length > 0,
        ),
      ),
    ),
  },
  daily_casts: {
    install: loaded(8),
    ...onStart(orderAs(campaignOrder(2), function* (g, p) {
      const n = Math.min(credit(p), 2)
      g.gain(R, n)
      g.store(p, -n)
      if (!credit(p)) yield* g.trash(p)
    })),
  },
  dreamnet: {
    turnLimits: [turnLimit('Successful run bonus', g => g.flags.success)],
    readsStackOnSuccess: g => !g.flags.success,
    when: { success: (g) => g.flags.success === 1 },
    on: {
      success: orderAs('runnerDraw', function* (g) {
        return yield* follow(g.draw(R, 1), dreamnetGainCredit, { g })
      }),
    },
  },
  mystic_maemi: companion(
    (g, p, k, t) => k === 'play' && t?.card.type === 'event',
    function* (g, p) {
      if (!g.runner.hand.length) return yield* g.trash(p)
      return yield* follow(g.yes(R, msg('Trash a random grip card to keep Mystic Maemi?'), p), maemiCost, { g, p })
    },
  ),
  cybertrooper_talut: {
    mod: { link: () => 1 },
    when: { install: (g, p, t) => !!t && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai') },
    on: {
      install: orderAs('fixed', function* (g, p, t) {
        if (t?.zone !== 'installed') return
        const m = t.marks
        m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + 2
        m.strengthTurn = g.serial
      }),
    },
  },
}

const showdownChooseIce = after('climactic_showdown', 'choose-ice',
  function* ({ g, p, servers }: { g: Game; p: Piece; servers: Site[] }, answer: number): Flow {
    const s = servers[answer]
    return yield* follow(g.pick(C, msg('Trash 1 ice protecting {0}?', serverName(s.label)), s.ice, true, p, {
      purpose: 'trash', hint: msg('Otherwise, the Runner accesses 2 extra cards on their next breach of HQ or R&D this turn.'),
    }), showdownResolveChallenge, { g, p })
  })

const nihilistPayViruses = after('the_nihilist', 'pay-viruses',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) return yield* nihilistSpend(g, p, 2)
  })

function* nihilistSpend(g: Game, p: Piece, remaining: number): Flow {
  return yield* follow(g.pick(R, msg('Spend virus counter {0} of 2', 3 - remaining),
    g.rig.filter((t) => t.counters.virus > 0), false, undefined, { verb: 'Spend 1' }),
    nihilistCounter, { g, p, remaining })
}

const nihilistCounter = after('the_nihilist', 'spend-counter',
  function* ({ g, p, remaining }: { g: Game; p: Piece; remaining: number }, q?: Piece): Flow {
    if (q) increase(q, 'virus', -1)
    if (remaining > 1) return yield* nihilistSpend(g, p, remaining - 1)
    g.log(L.runner(L.text('Runner spends {counter} to draw {n} cards', { counter: L.counter(2, 'virus'), n: 2 }), L.card(p.card.title)))
    if (!g.corp.deck.length) return yield* g.draw(R, 2)
    return yield* follow(g.yes(C, {
      prompt: msg('Trash the top card of R&D to stop the Runner drawing 2?'),
      yes: msg('Trash top card'), no: msg('Let Runner draw'),
    }, p), nihilistDraw, { g, p })
  })

const nihilistDraw = after('the_nihilist', 'prevent-draw',
  function* ({ g, p }: { g: Game; p: Piece }, prevent: boolean): Flow {
    if (!prevent) return yield* g.draw(R, 2)
    g.log(L.corp(L.text('Corp trashes the top card of {server} to stop the draw', { server: L.msg('R&D') }), L.card(p.card.title)))
    yield* g.trash(g.corp.deck[0])
  })

const takaPayUpkeep = after('trickster_taka', 'pay-upkeep',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) yield* g.tag(1)
    else yield* g.trash(p)
  })

const bochkinSpendPower = after('baklan_bochkin', 'spend-power',
  function* ({ g, p, total, t }: { g: Game; p: Piece; total: number; t: Piece }, answer: number): Flow {
    const x = total - answer
    return yield* follow(g.trash(p), bochkinDerez, { g, p, t, x })
  })

const classActBottomCard = after('the_class_act', 'bottom-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) {
      g.move(q, 'deck')
      g.runner.deck.push(g.runner.deck.shift()!)
    }
  })

const artistInstall = after('the_artist', 'install',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.install(q, undefined, 1)
  })

const whistleblowerOfferAgendas = after('whistleblower', 'offer-agendas',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(request(whistleblowerAgenda, { p }), whistleblowerTrashResource, { g, p })
  })

const paladinTrashCard = after('paladin_poemu', 'trash-card',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.trash(q)
  })

const cafeHost = after('paules_cafe', 'host',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.host(p, q)
  })

const cafeChooseInstall = after('paules_cafe', 'choose-install',
  function* ({ g, p, discount }: { g: Game; p: Piece; discount: number }): Flow {
    return yield* follow(g.pick(
      R,
      msg('Install a hosted card'),
      g.hosted(p).filter((t) => g.canInstall(t, discount)),
      false,
      p,
      { installDiscount: discount, installQuoted: true },
    ), cafeInstall, { g, p, discount })
  })

const dreamnetGainCredit = after('dreamnet', 'gain-credit',
  function* ({ g }: { g: Game }): Flow {
    const t = g.runner.identity
    if (
      link(g) >= 2 ||
      g.subtype(t, 'digital') ||
      (t.id === 'hoshiko_shiro_untold_protagonist' && t.marks.face)
    )
      g.gain(R, 1)
  })

const showdownResolveChallenge = after('climactic_showdown', 'resolve-challenge',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* g.trash(q)
    g.flags.nextMainAccess = (g.flags.nextMainAccess || 0) + 2
    turnChoice(g, p, { value: msg('HQ or R&D'), effect: msg('Access 2 extra cards on the next breach of either server this turn.') },
      g.serial, 'nextMainAccess')
  })

const bochkinDerez = after('baklan_bochkin', 'derez',
  function* ({ g, p, t, x }: { g: Game; p: Piece; t: Piece; x: number }): Flow {
    const derez = g.strength(t) <= x
    const outcome = derez ? L.text('Derezzed {card}', { card: publicCard(t) ? L.card(t.card.title) : L.msg('ice') }) : L.msg('No derez')
    g.log(L.runner(L.text('Runner spends {counter}', { counter: L.counter(x, 'power') }), L.card(p.card.title), outcome))
    if (derez) {
      t.rezzed = false
      return yield* follow(g.emit('derez', t), bochkinTag, { g })
    }
    yield* g.tag(1)
  })

const whistleblowerTrashResource = after('whistleblower', 'trash-resource',
  function* ({ g, p }: { g: Game; p: Piece }, { decision, index }: { decision: Decision; index: number }): Flow {
    const q = cards[decision.options[index].id!]
    return yield* follow(g.trash(p), whistleblowerMarkAgenda, { g, p, q })
  })

const cafeInstall = after('paules_cafe', 'install',
  function* ({ g, p, discount }: { g: Game; p: Piece; discount: number }, q: Piece | undefined): Flow {
    if (q) {
      used(g, p)
      yield* g.install(q, undefined, discount)
    }
  })

const whistleblowerMarkAgenda = after('whistleblower', 'mark-agenda',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Card }): Flow {
    const titles = g.run!.freeStealTitles ??= new Set()
    titles.add(q.id)
    runChoice(g, p, { value: cardName(q.title), effect: msg('Steal the next copy accessed this run, ignoring all costs.') },
      { freeSteal: q.id })
    g.log(L.runner(L.text('Runner names {card}', { card: L.card(q.title) })))
  })

const companionPayment = after('companion', 'pay-upkeep',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, pay: boolean): Flow {
    if (pay) yield* g.fund(R, n)
    else yield* g.trash(p)
  })

const maemiCost = after('mystic_maemi', 'pay-upkeep',
  function* ({ g, p }: { g: Game; p: Piece }, pay: boolean): Flow {
    yield* g.trash(pay ? g.runner.hand[g.random(g.runner.hand.length)] : p)
  })

function* recoverWithTheBack(g: Game, remaining: number, count: number): Flow {
  if (remaining <= 0) return g.shuffle(R, { from: 'discard', count })
  // The symbol must be in an ability's cost. The Back itself
  // mentions it only in the effect after the colon.
  return yield* follow(g.pick(R, msg('Shuffle back a card with a trash ability?'),
    g.runner.discard.filter((t) => /^[^:\n]*\[trash\][^:\n]*:/m.test(t.card.text)), true),
    recoverCard, { g, remaining, count })
}

const recoverCard = after('the_back', 'recover-card',
  function* ({ g, remaining, count }: { g: Game; remaining: number; count: number }, q?: Piece): Flow {
    if (!q) return g.shuffle(R, { from: 'discard', count })
    g.move(q, 'deck', R, 'shuffle')
    return yield* recoverWithTheBack(g, remaining - 1, count + 1)
  })

const bochkinTag = after('baklan_bochkin', 'take-tag', ({ g }: { g: Game }) => g.tag(1))

const whistleblowerAgenda = question('whistleblower', 'name-agenda', ({ p }: { p: Piece }) =>
  choosePrint.open({
    side: R, prompt: msg('Steal which agenda for free?'), focus: p,
    prints: Object.values(cards).filter(q => q.type === 'agenda'),
  }), true)
