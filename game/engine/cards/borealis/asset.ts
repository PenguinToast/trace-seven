import { needOwnTurn } from '../../activated.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { describe } from '../../actionTerms.ts'
import { giveTag, removeSelf, spendCounters } from '../shared/abilityRules.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, msg, named } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { choosePrints, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { C, R, ability, adv, atStart, counterAbility, firstInstalledCorpTrash, gain, ice, plus, power } from '../shared/assets.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { selectCards, trashFromHand } from '../shared/selection.ts'

const poolCapacity = 2

const veraOffer = msg('You may reveal the grip and trash 1 card.')
const vera: Effect = optionalWhen(g => g.runner.hand.length > 0, function* (g, p) {
  return yield* veraRevealHandConfirm({ g, p })
})

const reaperDamage = publicQuestion({ card: 'reaper_function', choose: 'trash-to-deal-net-damage' }, {
  offer: ({ g, p }) => g.yes(C, msg('Trash to do {0} net damage?', 2), p),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) return yield* reaperFunctionRule.resolve({ g, p }, g.trash(p))
  },
})

const gaslightSearch = publicQuestion({ card: 'gaslight', choose: 'trash-to-search-for-operation' }, {
  offer: ({ g, p }) => g.yes(C, msg('Trash {0} to search for an operation?', cardName(p)), p),
  resolve: function* ({ g, p }, answer): Flow {
    if (!answer) return
    return yield* gaslightRule.resolve({ g, p }, g.trash(p))
  },
})

const excavatorIncome = 3
const trashForCredits = publicQuestion({ card: 'svyatogor_excavator', choose: 'card-to-trash-for-credits' }, {
  publicTargets: true,
  optionalWhen: (g, p) => g.installed(C).some(t => t !== p),
  offer: ({ g, p }) => g.pick(
    C,
    msg('Trash another card for {0} credits?', excavatorIncome),
    g.installed(C).filter((q) => q !== p),
    true,
    p,
    { purpose: 'trash', verb: 'Trash', gain: excavatorIncome },
  ),
  resolve: function* ({ g }, t): Flow {
    if (t) return yield* svyatogorExcavatorRule.resolve({ g }, g.trash(t))
  },
})

export const assetCards: Record<string, Definition> = {
  refuge_campaign: { ...atStart(gain(2)), ai: { deferredIncome: true } },
  trieste_model_bioroids: {
    rezMarkPrefix: 'trieste:',
    choice: (g, p) => {
      const card = ice(g).find(t => p.marks['trieste:' + t.uid])
      if (card) return { card, effect: msg('Runner cards can’t break subroutines on this ice.') }
    },
    ...corpTiming.encounterRez('remote', (g, ice) => ice.rezzed && g.subtype(ice, 'bioroid')),
    rez: function* (g, p) {
      return yield* triesteMarkBioroidTarget({ g, p })
    },
    mod: { preventBreak: (g, p, t) => p.marks['trieste:' + t?.uid] || 0 },
  },
  // Other mandatory payouts cannot bring the pool back under the damage threshold.
  bladderwort: {
    threatensTurnStartDamage: g => g.corp.credits < 4,
    orderText: { turnStart: g => msg('Gain 1₡. {0}', g.corp.credits < 4
      ? msg('1 net damage if resolved now. Gaining {0}₡ first stops the damage.', 4 - g.corp.credits)
      : msg('No damage above 4₡.')) },
    ...atStart(orderAs(g => g.corp.credits >= 4 ? { income: 1 } : undefined, function* (g, p) {
      g.gain(C, 1)
      if (g.corp.credits <= 4) yield* g.damage(1, 'net', p)
    })),
  },
  moon_pool: {
    ai: { recycleAdvance: poolCapacity },
    smartRez: ({ game: g, window }) => {
      if (window !== 'approach-server') return false
      const targets = corpTiming.threatenedPiles(g)
      const facedown = g.corp.discard.some(t => !t.faceup)
      return (targets.includes('archives') && facedown) || targets.includes('hq') ||
        (targets.includes('rd') && (facedown || !!g.corp.hand.length))
    },
    smartStop: (ctx) => {
      if (corpTiming.beforeDraw(ctx)) return !ctx.game.corp.deck.length || corpTiming.earlyAdvance(ctx.game)
      return corpTiming.approachingCentral(ctx) || corpTiming.threatened(ctx)
    },

    abilities: ability({
      cost: removeSelf.cost, cue: removeSelf.cue,
      effect: msg('Trash up to {0} cards from HQ', poolCapacity),
      detail: msg('Reveal and shuffle up to {0} facedown cards from Archives into R&D. You may place 1 advancement counter per agenda.', poolCapacity),
    }, msg('Remove'), 0, function* (g, p) {
      removeSelf.pay(g, p)
      return yield* moonPoolRule.resolve({ g, p }, moonPoolTrash({ g, p }))
    }),
  },
  chekist_scion: {
    advanceable: true,
    when: { access: (_g, p) => p.zone === 'installed' },
    access: function* (g, p) {
      yield* g.tag(1 + adv(p))
    },
  },
  drago_ivanov: {
    smartStop: () => false,

    advanceable: true,
    abilities: counterAbility(spendCounters('advancement', 2), giveTag, msg('Tag'), 0, needOwnTurn),
  },
  ubiquitous_vig: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(orderAs((_g, p) => ({ income: adv(p) }), function* (g, p) {
      g.gain(C, adv(p))
    })),
  },
  svyatogor_excavator: atStart(trashForCredits),
  nightmare_archive: {
    revealFromRD: true,
    access: function* (g, p) {
      return yield* nightmareResolveAccessChoice({ g, p })
    },
  },
  dr_vientiane_keeling: {
    smartRez: ({ game, window }) => window === 'response' && game.active === R && !game.runner.clicks &&
      game.runner.hand.length >= game.handSize(R),
    rez: power,
    ...atStart(power),
    mod: { opposingHandSize: (g, p) => -(p.counters.power || 0) },
  },
  reaper_function: {
    threatensTurnStartDamage: () => true,
    ...atStart(reaperDamage),
  },
  gaslight: atStart(gaslightSearch),
  vera_ivanovna_shuyskaya: {
    rezBluff: { beforeSteal: true },
    smartRez: ctx => !!ctx.game.runner.hand.length && corpTiming.beforeSteal(ctx),
    on: { score: vera, steal: vera },
    orderText: { score: veraOffer, steal: veraOffer },
  },
  hostile_architecture: {
    turnLimits: [turnLimit('Meat damage', g => g.flags.firstInstalledCorpTrash)],
    smartRez: ({ game, window }) => window === 'approach-server' && !game.flags.firstInstalledCorpTrash &&
      game.servers.some(s => s.id === game.run?.server && s.root.some(t => t.card.trash != null)),
    oncePerTrash: true,
    when: { trash: firstInstalledCorpTrash },
    on: {
      trash: function* (g, p) {
        yield* g.damage(2, 'meat', p)
      },
    },
  },
  superdeep_borehole: {
    rez: orderAs('fixed', function* (g, p) {
      plus(p, 'badPub', 6)
    }),
    ...atStart(function* (g, p) {
      return yield* superdeepBoreholeRule.resolve({ g, p }, g.badPublicity(1))
    }),
  },
}

const veraRevealHandConfirm = ask({ card: 'vera_ivanovna_shuyskaya', choose: 'reveal-grip-and-trash' },
  ({ g, p }: CardContext) => g.yes(C, msg('Reveal the grip and trash {0} card?', 1), p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    g.revealCards(C, g.runner.hand)
    return yield* veraTrashCardCard({ g, p })
  })

const triesteMarkBioroidTarget = ask({ card: 'trieste_model_bioroids', choose: 'rezzed-bioroid-to-mark' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Choose a rezzed bioroid'),
    ice(g).filter((t) => t.rezzed && g.subtype(t, 'bioroid')),
    false,
    p,
  ),
  function* ({ p }, t): Flow {
    if (t) p.marks['trieste:' + t.uid] = 1
  })

const moonPoolRule = cardRule('moon_pool', function* ({ g, p }: CardContext): Flow {
    return yield* moonPoolReveal({ g, p })
  }, { owns: child => child.choice === 'trash-from-hand' || child.trash })

const nightmarePoints = -1
const nightmareResolveAccessChoice = ask({ card: 'nightmare_archive', choose: 'negative-point-or-core-damage' },
  ({ g, p }: CardContext) => g.choose(
    R,
    cardName(p),
    [
      { value: 'score', ...describe(choiceLabels.nightmare_archive.score, {
        effect: msg('Add to your score area'), detail: named('{n} agenda point', { n: nightmarePoints }),
      }) },
      { value: 'damage', ...describe(choiceLabels.nightmare_archive.damage, {
        effect: choiceLabels.nightmare_archive.damage, detail: msg('Remove from game'),
      }), subEffect: { core: true, damage: 1 } },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.removeFromGame(p)
      yield* g.damage(1, 'core', p)
    } else {
      g.addToScore(p, R, nightmarePoints)
    }
  })

const superdeepBoreholeRule = cardRule('superdeep_borehole', function* ({ g, p }: CardContext): Flow {
    if (plus(p, 'badPub', -1) === 0) g.finish(C, 'superdeep_borehole')
  }, { owns: child => child.event === 'badPub' })

const veraTrashCardCard = ask({ card: 'vera_ivanovna_shuyskaya', choose: 'grip-card-to-trash' },
  ({ g, p }: CardContext) => choosePrints(C, msg('Trash {0} card', 1), g.runner.hand, p),
  function* ({ g }, i): Flow {
    yield* g.trash(g.runner.hand[i])
  })

const moonPoolReveal = selectCards('moon_pool',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.corp.discard.filter(t => !t.faceup), count: poolCapacity,
    prompt: msg('Reveal up to 2 facedown cards from Archives'),
    focus: p, optional: true, purpose: 'recycle', verb: 'Reveal',
    hint: msg('Shuffle them into R&D. For each agenda you reveal, you may place 1 advancement counter.'),
  }),
  function* ({ g, p }: CardContext, cards: Piece[]): Flow {
    const agendas = cards.filter(t => t.card.type === 'agenda').length
    if (cards.length) g.revealCards(C, cards)
    for (const c of cards) g.move(c, 'deck')
    g.shuffle(C, { from: 'discard', count: cards.length })
    if (agendas) return yield* moonPoolCounter(g, p, agendas, agendas)
  })

function* moonPoolCounter(g: Game, p: Piece, agendas: number, remaining: number): Flow {
  return yield* moonPoolAdvanceTarget({ g, p, agendas, remaining })
}

const moonPoolAdvanceTarget = ask({ card: 'moon_pool', choose: 'card-to-advance' },
  ({ g, p, agendas, remaining }: { g: Game; p: Piece; agendas: number; remaining: number }) => g.pick(
    C,
    agendas === 1 ? msg('Place 1 advancement counter?') : msg('Place advancement counter {0} of 2?', agendas - remaining + 1),
    [...g.installed(C), ...g.rig],
    true,
    p,
    {
      purpose: 'advance', declineLabel: 'Skip this counter',
      hint: agendas === 2 ? msg('You can choose the same card for both counters.') : undefined,
    },
  ),
  function* ({ g, p, agendas, remaining }, t?: Piece): Flow {
    if (t) g.placeAdvancement(t, 1, p)
    if (remaining > 1) return yield* moonPoolCounter(g, p, agendas, remaining - 1)
  })

const svyatogorExcavatorRule = cardRule('svyatogor_excavator', function* ({ g }: { g: Game }): Flow {
  g.gain('corp', excavatorIncome)
}, { owns: child => child.trash })

const reaperFunctionRule = cardRule('reaper_function', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.damage(2, 'net', p)
}, { owns: child => child.trash })

const gaslightRule = cardRule('gaslight', function* ({ g, p }: CardContext): Flow {
    return yield* gaslightTakeOperationTarget({ g, p })
  }, { owns: child => child.trash })

const gaslightTakeOperationTarget = ask({ card: 'gaslight', choose: 'operation-to-reveal' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Reveal an operation'),
    g.corp.deck.filter((t) => t.card.type === 'operation'),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) {
      g.revealCards(C, [t])
      g.move(t, 'hand')
    }
    g.shuffle(C)
  })

const moonPoolTrash = trashFromHand('moon_pool', () => ({
  count: poolCapacity, optional: true,
  hint: msg('Next, shuffle up to 2 facedown cards from Archives into R&D. Each agenda revealed lets you place 1 advancement counter.'),
}))
