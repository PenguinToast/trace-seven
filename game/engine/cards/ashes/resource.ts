import { setDerezzed } from '../../pieces.ts'
import { nameCard } from '../../cardPool.ts'
import { previewTerms } from '../shared/abilityDisplay.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { needPayment } from '../../requirements.ts'
import { needUnused, needEncounter, needHosted } from '../../activated.ts'
import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { ask, domainQuestion, reply, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, named, serverName } from '../../messages.ts'
import { combinedCost, describe } from '../../actionTerms.ts'
import { income, removeSelf, trashSelf } from '../shared/abilityRules.ts'
import { runChoice, turnChoice } from '../../persistentChoices.ts'
import { turnLimit } from '../../turnLimits.ts'
import { encountersThisRun, runLimit } from '../../runLimits.ts'
import { cards } from '../../../catalog.ts'
import type { Card } from '../../../catalog.ts'
import { hostedInstallChoices, hostedInstallOffer, hostedInstallTerms } from '../../installPlan.ts'
import { abilityMode, duringRun, orderAs } from '../../api.ts'
import type { CardContext, Decision, Definition, Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import { link } from '../shared/events.ts'
import { campaignOrder, campaignText } from '../shared/gateway.ts'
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

const artistIncome = income(R, 2), artistDiscount = 1
const recoveryPerCounter = 2
const bochkinTags = 1
const artistEquipment = (g: Game) => (t: Piece) => equipment(t) && g.canInstall(t, artistDiscount)
const cafeActivation = 1
const chooseEquipment = msg('Choose a program or hardware from your grip.')
const cafeDiscount = (g: Game, p: Piece) => once(g, p) && own(g, p)
  ? g.rig.filter(t => t.card.unique && g.subtype(t, 'connection')).length : 0

const companionLimit = 3
const companion = (allowed: Definition['creditFor'], excess: Effect, cost?: 'tag' | 'credit' | 'grip'): Definition => ({
  ai: cost && { optional: { kind: 'upkeep', cost, threshold: companionLimit, atStart: 1 } },
  creditFor: allowed,
  creditUpkeep: companionLimit,
  when: { turnStart: own, turnEnd: publicCondition((g, p) => own(g, p) && credit(p) >= companionLimit) },
  on: { turnStart: startCredit, steal: startCredit, turnEnd: excess },
})

const nihilistDraw = { drawCost: 2 }
const canSpendViruses = (g: Game) => g.rig.reduce((sum, t) => sum + (t.counters.virus || 0), 0) >= nihilistDraw.drawCost

const nihilist = firstVirus('Virus counter gain', orderAs('fixed', function* (g, p) {
  addCounters(g, p, 'virus', 2)
}))

const castsPayout = 2
const dreamnetDraw = 1

const spendViruses = publicQuestion({ card: 'the_nihilist', choose: 'spend-virus-counters-for-draw' }, {
  optionalWhen: canSpendViruses,
  offer: ({ g, p }) => g.yes(R, {
    prompt: msg('Spend 2 virus counters to draw 2? The Corp can stop the draw by trashing the top card of R&D.'),
    yes: msg('Spend 2 counters'), no: msg('Keep counters'),
  }, p),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) return yield* nihilistSpend(g, p, nihilistDraw.drawCost)
  },
})

const takaUpkeep = publicQuestion({ card: 'trickster_taka', choose: 'take-tag-to-keep' }, {
  offer: ({ g, p }) => g.yes(R, msg('Take a tag to keep {0}?', cardName(p)), p, 'optional'),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) yield* g.tag(1)
    else yield* g.trash(p)
  },
})

const fuenoUpkeep = publicQuestion({ card: 'fencer_fueno', choose: 'pay-credits-to-keep' }, {
  canAsk: g => g.money(R) >= 1,
  otherwise: (g, p) => g.trash(p),
  offer: ({ g, p }) => g.yes(R, msg('Pay {0} credit to keep {1}?', 1, cardName(p)), p, 'optional'),
  resolve: function* ({ g, p }, pay): Flow {
    if (pay) yield* g.fund(R, 1)
    else yield* g.trash(p)
  },
})

const maemiUpkeep = publicQuestion({ card: 'mystic_maemi', choose: 'trash-random-grip-card-to-keep' }, {
  canAsk: g => !!g.runner.hand.length,
  otherwise: (g, p) => g.trash(p),
  offer: ({ g, p }) => g.yes(R, msg('Trash a random grip card to keep {0}?', cardName(p)), p, 'optional'),
  resolve: function* ({ g, p }, pay): Flow {
    yield* g.trash(pay ? g.runner.hand[g.random(g.runner.hand.length)] : p)
  },
})

const poemuUpkeep = publicQuestion({ card: 'paladin_poemu', choose: 'installed-card-to-trash' }, {
  publicTargets: true,
  offer: ({ g, p }) => g.pick(R, msg('Trash one installed card'), g.rig, false, p, { purpose: 'trash' }),
  resolve: function* ({ g }, q): Flow {
    if (q) yield* g.trash(q)
  },
})

export const resourceCards: Record<string, Definition> = {
  climactic_showdown: {
    ...onStart(function* (g, p) {
      g.removeFromGame(p)
      const servers = showdownServers(g)
      if (!servers.length) return
      return yield* showdownChooseIceChoice({ g, p })
    }),
  },
  fencer_fueno: companion((g) => duringRun(g) && !!g.run?.successful, fuenoUpkeep, 'credit'),
  the_nihilist: {
    ai: { virus: nihilistDraw },
    turnLimits: nihilist.turnLimits,
    purgeBefore: { 'start-window': canSpendViruses },
    readsStackAtTurnStart: canSpendViruses,
    orderText: { turnStart: g => canSpendViruses(g)
      ? msg('May spend 2 virus counters to draw 2 unless the Corp trashes the top card of R&D.')
      : msg('Needs 2 virus counters. Resolving now has no effect.') },
    when: { ...nihilist.when, turnStart: own },
    on: {
      ...nihilist.on,
      turnStart: spendViruses,
    },
  },
  trickster_taka: companion(
    (g, p, k, t) => duringRun(g) && (k === 'ability' || k === 'stealth') && t?.card.type === 'program',
    takaUpkeep,
    'tag',
  ),
  baklan_bochkin: {
    runLimits: [runLimit('Power on first encounter', encountersThisRun)],
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ threshold: power(p) }),
    when: { encounter: g => duringRun(g) && encountersThisRun(g) === 1 },
    on: { encounter: earned },
    abilities: ability(
      {
        cost: combinedCost(trashSelf.cost, named('{n} power counters', { n: 'X' as const })),
        effect: msg('Derez this ice if its strength is X or less'),
        detail: msg('Take {0} tag either way.', bochkinTags),
      },
      function* (g, p) {
        const t = g.run!.ice!
        const total = power(p)
        const strength = g.strength(t)
        return yield* bochkinSpendPowerChoice({ g, p, total, strength, t })
      },
      0,
      g => needEncounter(g) ?? (g.run?.ice ? undefined : msg('No eligible ice')),
    ),
  },
  the_class_act: {
    runnerPayoff: { draw: true },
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
        if (options.length) g.lookAtTop(R, options)
        return yield* classActBottomCardTarget({ g, p })
      },
    },
  },
  the_artist: {
    runnerPayoff: { credits: true },
    turnLimits: [
      turnLimit('Income'),
      turnLimit('Discounted install', 'equipped'),
    ],
    abilities: both(
      abilityMode(
        'gain',
        ability(
          { ...artistIncome.terms, cue: 'credits' },
          function* (g, p) {
            used(g, p)
            artistIncome.apply(g)
          },
          1,
          needUnused,
        ),
      ),
      abilityMode(
        'install',
        ability(
          { effect: msg('Install from your grip for {0}₡ less', artistDiscount), cue: 'install', detail: chooseEquipment },
          function* (g, p) {
            p.marks.equipped = g.serial
            return yield* artistInstallTarget({ g, p })
          },
          1,
          (g, p) => {
            if (p.marks.equipped === g.serial) return msg('Already used this turn.')
            if (!g.runner.hand.some(artistEquipment(g))) return msg('No eligible hardware or program in your grip.')
          },
        ),
      ),
    ),
  },
  whistleblower: {
    on: {
      success: function* (g, p) {
        return yield* whistleblowerOfferAgendasConfirm({ g, p })
      },
    },
  },
  paladin_poemu: companion(
    (g, p, k, t) => !!t && k === 'install' && !g.subtype(t, 'connection'),
    poemuUpkeep,
  ),
  penumbral_toolkit: {
    runnerPayoff: { credits: true },
    cost: (g) => (g.flags['success:hq'] ? -2 : 0),
    install: loaded(4),
    empty: trash,
    creditFor: duringRun,
  },
  the_back: {
    creditReward: (g, p, source) => duringRun(g) && !g.flags.hardwareUsesInRun && once(g, p) && source.card.type === 'hardware',
    // A later install could reveal a private Q-Loop peek. Other viewers can
    // see this turn's new copy spend its limit only when it actually charges.
    turnLimits: [turnLimit('Power gain', g => g.flags.hardwareUsesInRun,
      (g, p, viewer) => viewer === R || viewer === 'omni' || p.installed !== g.serial || !once(g, p))],
    when: { usedHardware: (g) => duringRun(g) && g.flags.hardwareUsesInRun === 1 },
    on: { usedHardware: addPowerOnce },
    abilities: ability(
      {
        cost: removeSelf.cost, cue: removeSelf.cue, effect: msg('Shuffle heap cards into your stack'),
        detail: msg('Up to {0} with a trash ability per power counter.', recoveryPerCounter),
      },
      function* (g, p) {
        const n = recoveryPerCounter * power(p)
        removeSelf.pay(g, p)
        return yield* recoverWithTheBack(g, n, 0)
      },
      1,
    ),
  },
  paules_cafe: {
    hosts: { side: 'runner', installed: false, accepts: card => equipment({ card }) },
    turnLimits: [turnLimit('Install discount', undefined, own)],
    installCostResets: (g, p) => cafeDiscount(g, p) > 0,
    responseInstall: (g, p) => ({ targets: hostedInstallChoices(g, p, cafeDiscount(g, p), cafeActivation) }),
    smartStop: runnerTiming.installWindow,

    abilities: both(
      abilityMode(
        'host',
        ability(
          describe(msg('Spend 1 click to host equipment'), {
            effect: msg('Host a card faceup'), cue: 'host', detail: chooseEquipment,
          }),
          function* (g, p) {
            return yield* cafeHostTarget({ g, p })
          },
          1,
          g => g.runner.hand.some(equipment) ? undefined : msg('No eligible hardware or program in your grip.'),
        ),
      ),
      abilityMode(
        'install',
        ability(
          previewTerms(hostedInstallTerms(cafeActivation), (g, p) => hostedInstallOffer(g, p, cafeDiscount(g, p), { activation: cafeActivation })),
          function* (g, p) {
            const discount = cafeDiscount(g, p)
            return yield* paulesCafeRule.resolve({ g, p, discount }, g.fund(R, cafeActivation))
          },
          0,
          (g, p) => needPayment(g, R, cafeActivation) ?? needHosted(g, p),
        ),
      ),
    ),
  },
  daily_casts: {
    ai: { startPayout: castsPayout },
    orderText: campaignText(castsPayout),
    install: loaded(8),
    ...onStart(orderAs(campaignOrder(castsPayout), function* (g, p) {
      const n = Math.min(credit(p), castsPayout)
      g.withdraw(p, n, 'poolFirst')
      if (!credit(p)) yield* g.trash(p)
    })),
  },
  dreamnet: {
    runnerPayoff: { credits: true },
    ai: { firstSuccessDraw: dreamnetDraw },
    turnLimits: [turnLimit('Successful run bonus', g => g.flags.success)],
    readsStackOnSuccess: g => !g.flags.success,
    when: { success: (g) => g.flags.success === 1 },
    on: {
      success: orderAs('runnerDraw', function* (g) {
        return yield* dreamnetRule.resolve({ g }, g.draw(R, dreamnetDraw))
      }),
    },
  },
  mystic_maemi: companion(
    (g, p, k, t) => k === 'play' && t?.card.type === 'event',
    maemiUpkeep,
    'grip',
  ),
  cybertrooper_talut: {
    mod: { link: () => 1 },
    when: { install: (g, p, t) => !!t && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai') },
    on: {
      install: orderAs('fixed', function* (g, p, t) {
        if (t?.zone !== 'installed') return
        const m = t.marks
        const amount = 2
        m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + amount
        m.strengthTurn = g.serial
        turnChoice(g, p, { card: t, rule: 'strengthen', amount })
      }),
    },
  },
}

const showdownServers = (g: Game) => g.servers.filter(s => s.ice.length)
const showdownChooseIceChoice = ask({ card: 'climactic_showdown', choose: 'server-to-challenge' },
  ({ g }: CardContext) => {
    const servers = showdownServers(g)
    return g.choose(
      R,
      msg('Challenge a server'),
      servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
      undefined,
      'targetServer',
    )
  },
  function* ({ g, p }, answer): Flow {
    const site = showdownServers(g)[answer]
    return yield* showdownResolveChallengeTarget({ g, p, site })
  })

function* nihilistSpend(g: Game, p: Piece, remaining: number): Flow {
  return yield* nihilistCounterTarget({ g, p, remaining })
}

const nihilistCounterTarget = ask({ card: 'the_nihilist', choose: 'virus-counter-source' },
  ({ g, remaining }: { g: Game; p: Piece; remaining: number }) => g.pick(R, msg('Spend virus counter {0} of 2', 3 - remaining),
    g.rig.filter((t) => t.counters.virus > 0), false, undefined, { verb: 'Spend 1' }),
  function* ({ g, p, remaining }, q?: Piece): Flow {
    if (!q) return
    if (remaining > 1) {
      addCounters(g, q, 'virus', -1, p)
      return yield* nihilistSpend(g, p, remaining - 1)
    }
    // The total includes earlier decisions. Charge only this last copy here.
    q.counters.virus--
    const spent = L.text('Runner spends {counter} to draw {n} cards', { counter: L.counter(nihilistDraw.drawCost, 'virus'), n: 2 })
    g.logBoard({ kind: 'counter', uid: q.uid, counter: 'virus', amount: -1 }, L.runner(spent, L.card(p)), p)
    if (!g.corp.deck.length) return yield* g.draw(R, 2)
    return yield* nihilistDrawConfirm({ g, p })
  })

const nihilistDrawConfirm = ask({ card: 'the_nihilist', choose: 'trash-from-rd-to-prevent-draw' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Trash the top card of R&D to stop the Runner drawing 2?'),
    yes: msg('Trash top card'), no: msg('Let Runner draw'),
  }, p),
  function* ({ g, p }, prevent): Flow {
    if (!prevent) return yield* g.draw(R, 2)
    g.log(L.corp(L.text('Corp trashes the top card of {server} to stop the draw', { server: L.msg('R&D') }), L.card(p)))
    yield* g.trash(g.corp.deck[0])
  })

const bochkinSpendPowerChoice = ask({ card: 'baklan_bochkin', choose: 'power-counters-to-spend' },
  ({ g, p, total, strength }: { g: Game; p: Piece; total: number; strength: number; t: Piece }) => g.choose(
    R,
    msg('Spend how many power counters? Trash Baklan and take 1 tag either way.'),
    suggestAmount(Array.from({ length: total + 1 }, (_, i) => ({
      value: String(total - i), mode: total - i,
      ...labeled(joinMessages([msg('{0}', total - i), msg(total - i >= strength ? 'Derez' : 'No derez')])),
    })), strength <= total ? Math.max(0, strength) : 0),
    p,
  ),
  function* ({ g, p, total, t }, answer): Flow {
    const spentPower = total - answer
    return yield* baklanBochkinRule.resolve({ cost: 'trash', g, p, t, spentPower }, trashSelf.pay(g, p))
  })

const classActBottomCardTarget = ask({ card: 'the_class_act', choose: 'card-to-bottom-of-stack' },
  ({ g, p }: CardContext) => {
    const options = g.runner.deck.slice(0, g.flags.drawing + 1)
    return g.pick(R, msg('Put one card on the bottom of the stack'), options, false, p, {
      purpose: 'discard', fromTop: options, verb: 'To bottom',
      hint: g.runner.deck.length <= g.flags.drawing
        ? msg('You will still draw the whole stack, including this card.')
        : options.length === 2 ? msg('Draw the other card.') : msg('Draw the other {0} cards.', options.length - 1),
    })
  },
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'bottom')
  })

const artistInstallTarget = ask({ card: 'the_artist', choose: 'equipment-to-install' },
  ({ g, p }: CardContext) => g.pick(
    R,
    msg('Install from grip'),
    g.runner.hand.filter(artistEquipment(g)),
    false,
    p,
    { installDiscount: artistDiscount },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.install(q, undefined, artistDiscount)
  })

const whistleblowerOfferAgendasConfirm = ask({ card: 'whistleblower', choose: 'trash-to-name-agenda' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash to name an agenda?'), p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    return yield* whistleblowerAgenda({ g, p })
  })

const cafeHostTarget = ask({ card: 'paules_cafe', choose: 'equipment-to-host' },
  ({ g, p }: CardContext) => g.pick(R, msg('Host equipment on {0}', cardName(p)), g.runner.hand.filter(equipment), false, undefined, {
    purpose: 'host', hint: msg('It stays uninstalled until you pay to install it.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) g.host(p, q)
  })

const paulesCafeRule = cardRule('paules_cafe', function* ({ g, p, discount }: { g: Game; p: Piece; discount: number }): Flow {
    return yield* cafeInstallTarget({ g, p, discount })
  }, child => child.paying)

const dreamnetRule = cardRule('dreamnet', function* ({ g }: { g: Game }): Flow {
    const t = g.runner.identity
    if (link(g) >= 2 || g.subtype(t, 'digital')) g.gain(R, 1)
  }, { owns: child => child.draw })

const showdownResolveChallengeTarget = ask({ card: 'climactic_showdown', choose: 'protecting-ice-to-trash' },
  ({ g, p, site }: { g: Game; p: Piece; site: Site }) => g.pick(C, msg('Trash 1 ice protecting {0}?', serverName(site.label)), site.ice, true, p, {
    purpose: 'trash', hint: msg('Otherwise, the Runner accesses 2 extra cards on their next breach of HQ or R&D this turn.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) return yield* g.trash(q)
    g.flags.nextMainAccess = (g.flags.nextMainAccess || 0) + 2
    g.log(L.source(p, msg('HQ or R&D'), msg('Access 2 extra cards on the next breach of either server this turn.')))
    turnChoice(g, p, { rule: 'mainAccess' },
      g.serial, 'nextMainAccess')
  })

type BaklanBochkinProgress =
  | { g: Game; p: Piece; t: Piece; spentPower: number; cost: 'trash' }
  | { g: Game; cost: 'derez' }
const baklanBochkinRule = cardRule('baklan_bochkin', function* (state: BaklanBochkinProgress): Flow {
  switch (state.cost) {
    case 'trash': {
      const { g, p, t, spentPower } = state
      const derez = g.strength(t) <= spentPower
      const outcome = derez ? L.text('Derezzed {card}', { card: publicCard(t) ? L.card(t) : L.msg('ice') }) : L.msg('No derez')
      g.logBoard(derez && publicCard(t) ? [{ kind: 'derez', uid: t.uid }] : [], L.runner(L.text('Runner spends {counter}', { counter: L.counter(spentPower, 'power') }), L.card(p), outcome))
      if (derez) {
        setDerezzed(g, t, 'runner')
        return yield* baklanBochkinRule.resolve({ cost: 'derez', g }, g.emit('derez', t))
      }
      yield* g.tag(bochkinTags)
      return
    }
    case 'derez': {
      const { g } = state
      yield* g.tag(bochkinTags)
      return
    }
  }
}, child =>
  child.trash ? { cost: 'trash' } :
  child.event === 'derez' ? { cost: 'derez' } :
  false)

const whistleblowerTrashResource = reply(function* ({ g, p }: CardContext, { decision, index }: { decision: Decision; index: number }): Flow {
  const q = cards[decision.options[index].id!]
  return yield* whistleblowerRule.resolve({ g, p, q }, g.trash(p))
})

const whistleblowerAgenda = domainQuestion({ card: 'whistleblower', choose: 'agenda-to-steal-for-free' }, ({ g, p }: CardContext) =>
  nameCard(g, p, 'agenda', { prompt: msg('Steal which agenda for free?') }), whistleblowerTrashResource, true)

const cafeInstallTarget = ask({ card: 'paules_cafe', choose: 'hosted-card-to-install' },
  ({ g, p, discount }: { g: Game; p: Piece; discount: number }) => g.pick(
    R,
    msg('Install a hosted card'),
    g.hosted(p).filter((t) => g.canInstall(t, discount)),
    false,
    p,
    { installDiscount: discount, installQuoted: true },
  ),
  function* ({ g, p, discount }, q): Flow {
    if (q) {
      used(g, p)
      yield* g.install(q, undefined, discount)
    }
  })

const whistleblowerRule = cardRule('whistleblower', function* ({ g, p, q }: { g: Game; p: Piece; q: Card }): Flow {
    const titles = g.run!.freeStealTitles ??= new Set()
    titles.add(q.id)
    runChoice(g, p, { rule: 'freeSteal', print: q.id },
      { freeSteal: q.id })
    g.log(L.runner(L.text('Runner names {card}', { card: L.card(q) })))
  }, child => child.trash)

function* recoverWithTheBack(g: Game, remaining: number, count: number): Flow {
  if (remaining <= 0) return g.shuffle(R, { from: 'discard', count })
  // The symbol must be in an ability's cost. The Back itself
  // mentions it only in the effect after the colon.
  return yield* recoverCardTarget({ g, remaining, count })
}

const recoverCardTarget = ask({ card: 'the_back', choose: 'heap-card-to-shuffle-into-stack' },
  ({ g }: { g: Game; remaining: number; count: number }) => g.pick(R, msg('Shuffle back a card with a trash ability?'),
    g.runner.discard.filter((t) => /^[^:\n]*\[trash\][^:\n]*:/m.test(t.card.text)), true),
  function* ({ g, remaining, count }, q?: Piece): Flow {
    if (!q) return g.shuffle(R, { from: 'discard', count })
    g.move(q, 'deck', R, 'shuffle')
    return yield* recoverWithTheBack(g, remaining - 1, count + 1)
  })
