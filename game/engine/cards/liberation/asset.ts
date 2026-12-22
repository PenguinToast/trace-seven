import { hostedCredits } from '../shared/hostedCredits.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { prototypePayouts, prototypeReward } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { income, removeTag, spendCounters, trashSelf } from '../shared/abilityRules.ts'
import { markDerezzed, preventScore } from '../shared/extras.ts'
import { printed } from '../../pieces.ts'
import { abilityMode, duringRun, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { central } from '../../state.ts'
import { needTag, defineRDOrder } from '../shared/events.ts'
import { advanceable, both, credit } from '../shared/resources.ts'
import { C, ability, adv, atStart, counterAbility, install, own, paidTrap, power } from '../shared/assets.ts'
import * as corpTiming from '../shared/corpTiming.ts'

const repeatClick = 3
const predictionIncome = 2
const charlotteIncome = income(C, 3)
const charlotteCost = spendCounters('advancement', 1)
const harvesterIncome = (p: Piece) => income(C, p.counters.credit || 0)
const bare = (g: Game, p: Piece) => !g.servers.find((s) => s.id === p.server)?.ice.length

const returnResource = {
  targets: (g: Game) => g.rig.filter(t => printed(t)?.type === 'resource'),
  detail(g: Game) {
    return this.targets(g).length
      ? msg('Put an installed resource on top of the Runner’s stack.') : msg('No installed resource to return')
  },
  resolve: (g: Game, p: Piece) => workingPrototypeAbilitiesTarget({ g, p }),
}

function prototypeAbility(mode: keyof typeof prototypePayouts) {
  const { clicks, credits, power, returns } = prototypePayouts[mode]
  const payment = spendCounters('power', power)
  const reward = income(C, credits)
  const after = returns ? returnResource : undefined
  return abilityMode(mode, counterAbility(payment, {
    terms: prototypeReward(prototypePayouts[mode]),
    detail: after && (g => after.detail(g)),
    apply: function* (g, p) {
      reward.apply(g)
      if (after) return yield* after.resolve(g, p)
    },
  }, msg('Gain {0}', reward.amount), clicks))
}

function advancementSources(g: Game, targets: Piece[]) {
  return [...g.installed(C), ...g.rig].filter(t => adv(t) && targets.some(q => q !== t))
}

// A facedown card might be advanceable. Check the actual type only when
// the Corp picks a card, never when deciding whether to open an order menu.
function heartsReady(g: Game, p: Piece) {
  const possible = g.installed(C).filter(t => (!t.rezzed && !t.faceup) || advanceable(t))
  return possible.length > 0 && (bare(g, p) || !!advancementSources(g, possible).length)
}

const behold = { kind: 'ambush', tags: 2, cost: 4 } as const

const charlottePayout = publicQuestion({ card: 'charlotte_cacador', choose: 'spend-advancement-for-credits-and-draw' }, {
  optionalWhen: (_g, p) => adv(p) > 0,
  offer: ({ g, p }) => g.yes(C, msg('Remove an advancement to gain 4 and draw 1?'), p, 'draw'),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) {
      charlotteCost.pay(g, p)
      g.gain(C, 4)
      yield* g.draw(C, 1)
    }
  },
})

const predictType = publicQuestion({ card: 'balanced_coverage', choose: 'predict-top-card-type' }, {
  canAsk: g => !!g.corp.deck.length,
  order: g => g.corp.deck.length ? 'soloChoice' : 'unavailable',
  offer: ({ g, p }) => g.choose(
    C,
    msg('Predict the type of the top card of R&D'),
    [...coverageTypes.map(value => ({ value, ...labeled(msg(value)) })), { value: 'decline', ...labeled(msg('Decline')) }],
    p,
    'mode',
  ),
  resolve: function* ({ g }, i): Flow {
    const t = g.corp.deck[0]
    if (i === coverageTypes.length) return
    g.lookAtTop(C, [t], { text: L.event(L.msg('Top card'), L.card(t)) })
    if (t.card.type === coverageTypes[i]) return yield* balancedRevealConfirm({ g, t })
  },
})

const federalLook = publicQuestion({ card: 'federal_fundraising', choose: 'rearrange-rd' }, {
  optionalWhen: (g, p) => !!g.corp.deck.length || bare(g, p),
  canAsk: g => !!g.corp.deck.length,
  otherwise: (g, p) => offerFederalDraw({ g, p }),
  offer: ({ g, p }) => g.yes(C, msg('Look at and arrange the top 3 of R&D?'), p),
  resolve: function* (data, accepted): Flow {
    if (!accepted) return yield* offerFederalDraw(data)
    const { g, p } = data
    const list = g.corp.deck.slice(0, 3)
    g.lookAtTop(C, list, { text: L.event(L.msg('R&D'), L.list(list)) })
    const order = federalOrder({ g, top: list, source: p })
    return yield* federalFundraisingRule.resolve(data, order)
  },
})

export const assetCards: Record<string, Definition> = {
  wage_workers: {
    ai: { repeatClick },
    when: { action: (g) => own(g) && g.flags.actionRepeat === repeatClick },
    on: {
      action: orderAs('fixed', function* (g, p) {
        g.changeClicks('corp', 1, p)
      }),
    },
  },
  front_company: {
    ai: { requiresCentralRun: true },
    turnLimits: [
      turnLimit('Remote restriction', g => g.flags.runs),
      turnLimit('Archives damage', g => g.flags['ran:archives']),
    ],
    rezRestriction: g => own(g) ? undefined : msg('Only during your turn.'),
    smartRez: ({ window }) => window === 'end-window',
    runRestriction: (g, _p, server) => g.flags.runs || central(server) ? undefined
      : msg('The first run each turn cannot be made against a remote server.'),
    when: { runStart: (g, p) => g.run?.server === 'archives' && g.flags['ran:archives'] === 1 },
    on: {
      runStart: orderAs((g, p) => bare(g, p) ? undefined : 'noTargets', function* (g, p) {
        if (bare(g, p)) yield* g.damage(2, 'net', p)
      }),
    },
  },
  balanced_coverage: {
    ai: { predictRDType: predictionIncome, rdTop: 'look' },
    ...atStart(predictType),
  },
  behold: {
    ai: { optional: behold },
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: paidTrap('behold', behold.cost),
    ambush: function* (g) {
      yield* g.tag(behold.tags)
    },
  },
  federal_fundraising: {
    ai: { optionalStartDraw: 'afterOrder', rdTop: 'order' },
    ...atStart(federalLook),
  },
  cybersand_harvester: {
    smartStop: ctx => !!ctx.source.counters.credit &&
      (corpTiming.threatened(ctx) || corpTiming.approachShortfall(ctx, 'credits')),

    creditFor: (g, p, use) => use === 'install',
    when: { rez: (g, p, t) => t?.card.type === 'ice' },
    on: {
      rez: orderAs('fixed', function* (g, p) {
        g.store(p, 2)
      }),
    },
    abilities: ability(
      publicQuote((_g, p) => ({ ...harvesterIncome(p).terms, cost: trashSelf.cost })),
      msg('Cash out'), 0, function* (g, p) {
        const { amount } = harvesterIncome(p)
        return yield* cybersandHarvesterRule.resolve({ g, amount }, trashSelf.pay(g, p))
      },
    ),
  },
  b_1001: {
    ai: { spendTagToStopOtherServer: true },
    smartRez: (ctx) => ctx.game.runner.tags > 0 && corpTiming.endRunWindow(ctx) &&
      ctx.game.run?.server !== ctx.source.server,
    smartStop: ({ game, window }) =>
      !!game.run &&
      (window === 'approach-server' || game.run.flags.passedTag !== (game.flags.tagged || 0)),
    onSmartPass: ({ game }) => {
      // Count tag events so removing one tag and gaining another restores the stop.
      if (game.run) game.run.flags.passedTag = game.flags.tagged || 0
    },

    abilities: ability(
      { effect: msg('End the run'), cost: removeTag.terms.effect },
      msg('End the run'),
      0,
      function* (g, p) {
        return yield* b1001Rule.resolve({ g }, g.removeTags(removeTag.amount, p, 'endRun'))
      },
      (g, p) => duringRun(g) && !g.run!.ended && p.server !== g.run!.server ? needTag(g) : msg('Only during a run on another server.'),
    ),
  },
  warm_reception: atStart(optionalWhen((g, p) =>
    !!g.corp.hand.length || (bare(g, p) && g.installed(C).some(t => t.rezzed && t !== p)), function* (g, p) {
    return yield* warmReceptionRule.resolve({ action: 'install', installed: null, g, p }, install(g, p))
  })),
  working_prototype: {
    on: { rez: power },
    abilities: both(
      prototypeAbility('gain'),
      prototypeAbility('return-resource'),
    ),
  },
  charlotte_cacador: {
    fundsRez: true,
    usesAdvancementsAtTurnStart: true,
    smartStop: ctx => corpTiming.threatened(ctx) || corpTiming.approachShortfall(ctx, 'credits'),

    advanceable: true,
    ...atStart(charlottePayout),
    abilities: counterAbility(charlotteCost, {
      terms: { ...charlotteIncome.terms, cue: 'credits', cost: trashSelf.cost },
      apply: (g, p) => charlotteCacadorRule.resolve({ g }, trashSelf.pay(g, p)),
    }, msg('Trash')),
  },
  cohort_guidance_program: {
    changesTurnStartAdvancements: g => g.corp.discard.some(t => !t.faceup),
    ...atStart(optionalWhen(g =>
      !!g.corp.hand.length || g.corp.discard.some(t => !t.faceup), function* (g, p) {
      return yield* cohortGuidanceProgramTarget({ g, p })
    })),
  },
  janaina_jk_dumont_kindelan: {
    ...atStart(orderAs('fixed', function* (g, p) {
      g.store(p, 3)
    })),
    abilities: ability(publicQuote((_g, p) => ({
      effect: msg('Take {0}₡', credit(p)), creditGain: true, cue: 'credits',
      cost: msg('Return this card to HQ'), detail: msg('You may install 1 card from HQ.'),
    })), msg('Return'), 1, (g, p) =>
      hostedCredits(g, p, { kind: 'dumont', follow: () => install(g, p) })),
  },
  hearts_and_minds: {
    changesTurnStartAdvancements: heartsReady,
    ...atStart(optionalWhen(heartsReady, function* (g, p) {
      return yield* heartsAndMindsTarget({ g, p })
    })),
  },
  the_powers_that_be: {
    on: {
      score: optionalWhen(g => !!g.corp.hand.length || !!g.corp.discard.length, function* (g, p) {
        yield* install(g, p, Infinity, true)
      }),
    },
  },
}

const coverageTypes = ['agenda', 'asset', 'ice', 'operation', 'upgrade', 'program', 'resource', 'hardware', 'event', 'identity'] as const
const cybersandHarvesterRule = cardRule('cybersand_harvester', function* ({ g, amount }: { g: Game; amount: number }): Flow {
  income(C, amount).apply(g)
}, { owns: child => child.trash })

const b1001Rule = cardRule('b_1001', function* ({ g }: { g: Game }): Flow {
  g.endRun()
}, child => child.event === 'removeTag')

type WarmReceptionProgress =
  | CardContext & { action: 'install'; installed: Piece | null }
  | { g: Game; q: Piece | undefined; action: 'derez' }
const warmReceptionRule = cardRule('warm_reception', function* (state: WarmReceptionProgress): Flow {
  switch (state.action) {
    case 'install': {
      const { g, p } = state
      const t = state.installed ?? undefined
      if (t) preventScore(g, p, t)
      if (bare(g, p)) {
        return yield* warmReceptionTarget({ g, p })
      }
      return
    }
    case 'derez': {
      const { g, q } = state
      yield* g.emit('derez', q)
      return
    }
  }
}, { owns: child => child.install || child.choice === 'install', allows: child =>
  child.install || child.choice === 'install' ? { action: 'install' } :
  child.event === 'derez' ? { action: 'derez' } : false }, undefined, (state, event) => {
  if (state.action === 'install' && event.kind === 'installed') state.installed = event.card
})

const workingPrototypeAbilitiesTarget = ask({ card: 'working_prototype', choose: 'return-resource-to-stack' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Return a resource to the top of the stack'),
    returnResource.targets(g),
    false,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.uninstall(t, 'deck')
  })

const charlotteCacadorRule = cardRule('charlotte_cacador', function* ({ g }: { g: Game }): Flow {
  charlotteIncome.apply(g)
}, { owns: child => child.trash })

const cohortGuidanceProgramTarget = ask({ card: 'cohort_guidance_program', choose: 'trash-from-hq-or-reveal-in-archives' },
  ({ g, p }: CardContext) => {
    const held = g.corp.hand
    const archived = g.corp.discard.filter(t => !t.faceup)
    const fromArchives = msg('Turn a card faceup in Archives to place 1 advancement.')
    const fromHQ = msg('Trash from HQ to gain 2₡ and draw 1.')
    return g.pick(
      C,
      held.length && archived.length ? msg('Choose 1 card in HQ or Archives') : msg('Choose 1 card'),
      [...held, ...archived],
      true,
      p,
      {
        purpose: 'trash', declineLabel: 'Skip',
        visibleVerb: 'trashOrReveal',
        hint: !held.length ? fromArchives : !archived.length ? fromHQ : joinMessages([fromHQ, fromArchives], ' '),
      },
    )
  },
  function* ({ g, p }, t): Flow {
    if (t?.zone === 'hand') {
      return yield* cohortGuidanceProgramRule.resolve({ g }, g.trash(t))
    } else if (t) {
      g.turnFace(t, true)
      g.disclose()
      return yield* advanceRevealedTargetTarget({ g, p })
    }
  })

const heartsAndMindsTarget = ask({ card: 'hearts_and_minds', choose: 'advancement-source' },
  ({ g, p }: HeartsAndMinds) => g.pick(
    C,
    msg('Move 1 advancement from a card?'),
    advancementSources(g, advancementTargets(g)),
    true,
    p,
    { purpose: 'removeAdvancement' },
  ),
  function* ({ g, p }, t): Flow {
    if (!t) return yield* extraAdvancement({ g, p })
    return yield* moveAdvancementTarget({ g, p, t })
  })

type HeartsAndMinds = CardContext
const advancementTargets = (g: Game) => g.installed(C).filter(advanceable)
const moveAdvancementTarget = ask({ card: 'hearts_and_minds', choose: 'advancement-destination' },
  ({ g, p, t }: HeartsAndMinds & { t: Piece }) => g.pick(C, msg('Move the advancement to'), advancementTargets(g).filter(c => c !== t), false, p, { purpose: 'advance' }),
  function* (
    { g, p, t }, q?: Piece,
  ): Flow {
    if (q) g.moveAdvancement(t, q, 1)
    return yield* extraAdvancement({ g, p })
  })

function* extraAdvancement({ g, p }: HeartsAndMinds): Flow {
  if (bare(g, p)) {
    return yield* placeExtraAdvancementTarget({ g, p })
  }
}

const balancedRevealConfirm = ask({ card: 'balanced_coverage', choose: 'reveal-for-credits' },
  ({ g, t }: { g: Game; t: Piece }) => g.yes(C, msg('Reveal for 2 credits?'), t),
  function* ({ g, t }, accepted): Flow {
    if (!accepted) return
    g.revealCards(C, [t])
    g.gain(C, predictionIncome)
  })

const federalOrder = defineRDOrder('federal_fundraising', C, {
  inPlace: true,
  hint: ({ g, source }) => source && bare(g, source) ? msg('Next, you may draw the top card.') : undefined,
})

type Federal = CardContext
const federalFundraisingRule = cardRule('federal_fundraising', function* (data: Federal): Flow {
  return yield* offerFederalDraw(data, true)
}, { owns: child => child.choice === 'arrange-rd' })

function* offerFederalDraw({ g, p }: Federal, lookedAtTop = false): Flow {
  if (!bare(g, p)) return
  return yield* federalDrawConfirm({ g, p, lookedAtTop })
}

const federalDrawConfirm = ask({ card: 'federal_fundraising', choose: 'draw-extra-card' },
  ({ g, p, lookedAtTop }: Federal & { lookedAtTop: boolean }) => {
    const known = lookedAtTop && g.corp.deck[0]
    const prompt = msg('Draw {0} before your mandatory draw?', known ? cardName(known) : msg('a card'))
    return g.yes(C, prompt, p, 'draw')
  },
  function* ({ g }, accepted): Flow {
    if (accepted) return yield* g.draw(C, 1)
  })

const warmReceptionTarget = ask({ card: 'warm_reception', choose: 'derez-partner' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Derez {0} and another card?', cardName(p)),
    g.installed(C).filter((t) => t.rezzed && t !== p),
    true,
    p,
    { purpose: 'derez' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      markDerezzed(g, p)
      markDerezzed(g, q)
      return yield* warmReceptionRule.resolve({ action: 'derez', g, q }, g.emit('derez', p))
    }
  })

const cohortGuidanceProgramRule = cardRule('cohort_guidance_program', function* ({ g }: { g: Game }): Flow {
  g.gain('corp', 2)
  yield* g.draw('corp', 1)
}, child => child.trash)

const advanceRevealedTargetTarget = ask({ card: 'cohort_guidance_program', choose: 'place-advancement' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Place 1 advancement'),
    [...g.installed(C), ...g.rig],
    false,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const placeExtraAdvancementTarget = ask({ card: 'hearts_and_minds', choose: 'place-extra-advancement' },
  ({ g, p }: HeartsAndMinds) => g.pick(C, msg('Place 1 advancement?'), advancementTargets(g), true, p, { purpose: 'advance' }),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })
