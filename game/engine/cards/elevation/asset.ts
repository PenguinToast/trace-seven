import { publicQuestion } from '../../publicQuestion.ts'
import { publishRez } from '../../effects.ts'
import { ask, reply, resolved, cardRule } from '../../effects.ts'
import { cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts } from '../shared/events.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, RezPayment } from '../../api.ts'
import { campaignOrder, campaignText } from '../shared/gateway.ts'
import { firstSteal } from '../shared/corpTiming.ts'
import { selectCards } from '../shared/selection.ts'
import { drawCards, income, trashSelf } from '../shared/abilityRules.ts'
import {
  C,
  R,
  ability,
  adv,
  atStart,
  firstAgenda,
  gain,
  own,
  paidTrap,
  power,
  runnerTrash,
} from '../shared/assets.ts'

const playableTransaction = (g: Game, t: Piece) => t.card.subtypes.includes('transaction') && g.canPlay(t)

const humanoidIncome = income(C, 4), humanoidDraw = drawCards(C, 3), humanoidInstalls = 2
const firstAgendaDamage = { base: 1, maxPower: 2, turnEndPower: 1 }
const phat: Effect = function* (g, p) {
  if (p.counters.power) return yield* phatChoice({ g, p })
  return yield* increaseDamage({ g, p }, 0)
}

const phatDamage = reply(increaseDamage)
function* increaseDamage({ g, p }: CardContext, n: number): Flow {
  if (n) addCounters(g, p, 'power', -n)
  yield* g.damage({ base: firstAgendaDamage.base, bonus: n, reason: 'power spent' }, 'net', p)
}

const byte = { kind: 'ambush', tags: 1, net: true, base: 3, cost: 4 } as const

const cashOut = publicQuestion({ card: 'idiosyncresis', choose: 'trash-to-gain-and-drain-credits' }, {
  amount: (_g, p) => adv(p),
  data: (g, p) => ({ g, p, advancements: adv(p) }),
  offer: ({ g, p, advancements = adv(p) }: CardContext & { advancements?: number }) => g.yes(C, msg('Trash to gain {0} and drain {1}?', 3 * advancements, 2 * advancements), p),
  resolve: function* ({ g, p, advancements }, answer): Flow {
    if (answer) return yield* idiosyncresisRule.resolve({ g, advancements }, g.trash(p))
  },
})

export const assetCards: Record<string, Definition> = {
  humanoid_resources: {
    interrupted(p, child) {
      if (child.origin !== 'action') return true
      if (child.card === p.id || child.ownChoice) return child.selection.p === p
      // Once both installs have settled, the operation owns its costs.
      if (child.mechanic === 'play' || child.choice === 'variable-cost') return true
      throw Error('Invalid Humanoid Resources action')
    },
    abilities: ability({
      effect: msg('Gain {0}₡, then draw {1} cards', humanoidIncome.amount, humanoidDraw.amount),
      creditGain: true, cost: trashSelf.cost,
      detail: msg('Install up to {0} cards from HQ. You may then play 1 operation from HQ.', humanoidInstalls),
    }, msg('Trash'), 3, function* (g, p) {
      return yield* humanoidResourcesRule.resolve({ g, p, cost: 'trash' }, trashSelf.pay(g, p))
    }),
  },
  otto_campaign: {
    orderText: campaignText(2, msg('{0}[click]', '+2')),
    rez: orderAs('fixed', function* (g, p) {
      g.store(p, 6, 'rez')
    }),
    ...atStart(orderAs(campaignOrder(2), function* (g, p) {
      if (g.withdraw(p, 2, 'poolFirst') <= 0) {
        return yield* ottoCampaignRule.resolve({ g, p }, g.trash(p))
      }
    })),
    ai: { deferredIncome: true },
  },
  byte: {
    ai: { accessDamage: byte, optional: byte },
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: paidTrap('byte', byte.cost),
    ambush: function* (g, p) {
      return yield* byteRule.resolve({ g, p }, g.tag(byte.tags))
    },
  },
  phat_gioan_baotixita: {
    ai: { firstAgendaDamage },
    turnLimits: [turnLimit('Agenda damage', g => g.flags.steal || g.flags.score)],
    rezBluff: { beforeSteal: true },
    smartRez: ctx => (own(ctx.game) && ctx.window === 'end-window') || firstSteal(ctx),
    when: { turnEnd: own, steal: firstAgenda, score: firstAgenda },
    on: { turnEnd: power, score: phat, steal: phat },
  },
  idiosyncresis: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(cashOut),
  },
  public_access_plaza: {
    ...atStart(gain(1)),
    trash: runnerTrash(function* (g, p) {
      if (p.marks.wasRezzed && Math.max(g.corp.points, g.runner.points) >= 2) yield* g.tag(1)
    }),
  },
  anthill_excavation_contract: {
    rez: orderAs('fixed', function* (g, p) {
      g.store(p, 8, 'rez')
    }),
    ...atStart(orderAs((_g, p) => p.counters.credit > 4 ? 'corpDraw' : undefined, function* (g, p) {
      return yield* anthillExcavationContractRule.resolve({ g }, g.withdraw(p, 4, 'poolFirst') <= 0 ? g.trash(p) : resolved())
    })),
    ai: { deferredIncome: true },
  },
  plutus: {
    rezRestriction: (g, _p, discount) =>
      discount === Infinity || g.corp.hand.length >= 3 || g.corp.scored.some(c => !c.marks.noForfeit)
        ? undefined : msg('Requires 3 cards in HQ or an agenda to forfeit.'),
    additionalRezCost: function* (g, p) {
      const agendas = g.corp.scored.filter((c) => !c.marks.noForfeit)
      if (agendas.length && g.corp.hand.length >= 3) return yield* plutusConfirm({ g, p })
      return yield* payPlutus({ g, p }, !!agendas.length)
    },
    // A facedown card may be a transaction. Don't expose it through timing.
    ...atStart(optionalWhen(g => g.corp.discard.some(t => !t.faceup || playableTransaction(g, t)), function* (g, p) {
      return yield* plutusPlayTransactionTarget({ g, p })
    })),
  },
}

// Each direct installation belongs to this action. Installs triggered by
// A Teia or another ability belong to that ability instead.
type Humanoid = CardContext & (
  | { cost: 'trash' }
  | { creditsGained: true }
  | { installations: 0 | 1 | 2 }
)

const humanoidResourcesRule = cardRule('humanoid_resources', function* (state: Humanoid): Flow {
  const { g, p } = state
  if ('cost' in state) {
    humanoidIncome.apply(g)
    return yield* humanoidResourcesRule.resolve({ g, p, creditsGained: true }, humanoidDraw.apply(g))
  }
  const installations = 'installations' in state ? state.installations : 0
  if (installations === humanoidInstalls) return yield* humanoidOperationTarget({ g, p })
  return yield* humanoidInstall({ g, p, installations })
}, (child, state) => {
  const action = child.game.actionInProgress
  if (state.p.id !== 'humanoid_resources' || action?.target?.id === state.p.id &&
      (child.index !== 0 || state.p !== action.target)) throw Error('Invalid Humanoid Resources source')
  if ('cost' in state) {
    if (!child.trash) throw Error('Invalid Humanoid Resources trash cost')
    return true
  }
  if ('creditsGained' in state) {
    if (!child.draw || child.selection.side && child.selection.side !== 'corp') throw Error('Invalid Humanoid Resources draw')
    return true
  }
  if (child.placed ? state.installations > 0 : child.installing && state.installations < humanoidInstalls) return true
  throw Error('Invalid Humanoid Resources direct install count')
}, undefined, (state, event) => {
  if ('installations' in state && event.kind === 'installed') {
    if (state.installations === humanoidInstalls) throw Error('Extra Humanoid Resources install')
    state.installations = state.installations === 0 ? 1 : humanoidInstalls
  }
})

// A declined offer ends this part of the ability immediately. Only a
// selected installation can be interrupted by costs or trigger windows.
const humanoidInstall = ask({ card: 'humanoid_resources', choose: 'install' },
  ({ g, p }: CardContext & { installations: 0 | 1 }) =>
    g.pick(C, msg('Choose a card to install'), g.corp.hand.filter(t => g.canInstall(t)), true, p, { installDiscount: 0 }),
  function* ({ g, p, installations }, card): Flow {
    if (!card) return yield* humanoidOperationTarget({ g, p })
    return yield* humanoidResourcesRule.resolve({ g, p, installations }, g.install(card))
  })

const ottoCampaignRule = cardRule('otto_campaign', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.changeClicks('corp', 2, p)
}, { owns: child => child.trash })

const byteRule = cardRule('byte', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.damage(byte.base, 'net', p)
}, { owns: child => child.tag })

const anthillExcavationContractRule = cardRule('anthill_excavation_contract', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('corp', 1)
}, { owns: child => child.trash })

const plutusPayment = reply(payPlutus)
function* payPlutus(data: CardContext, forfeit: boolean): Flow<RezPayment> {
  return yield* forfeit ? plutusForfeitTarget(data) : plutusCards(data)
}

const plutusForfeitTarget = ask({ card: 'plutus', choose: 'agenda-to-forfeit' },
  ({ g, p }: CardContext) => g.pick(C, msg('Forfeit an agenda'), g.corp.scored.filter(c => !c.marks.noForfeit), false, p,
    { purpose: 'forfeit', verb: 'Forfeit' }),
  function* (_, q?: Piece): Flow<RezPayment> { return publishRez({ kind: 'forfeit', card: q! }) })
const plutusCards = selectCards('plutus',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.corp.hand, count: 3,
    prompt: msg('Reveal and trash 3 cards from HQ'),
    focus: p, purpose: 'trash', verb: 'Trash', hint: msg('This pays the extra cost to rez {0}.', cardName(p)),
  }),
  function* (_: object, chosen: Piece[]): Flow<RezPayment> { return publishRez({ kind: 'reveal-trash', cards: chosen }) })

const plutusPlayTransactionTarget = ask({ card: 'plutus', choose: 'play-transaction-from-archives' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Play a transaction from Archives?'),
    g.corp.discard.filter((c) => playableTransaction(g, c)),
    true,
    p,
    { purpose: 'playOperation' },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.play(q, true)
  })

const idiosyncresisRule = cardRule('idiosyncresis', function* ({ g, advancements }: { g: Game; advancements: number }): Flow {
    g.gain(C, advancements * 3)
    g.gain(R, -2 * advancements)
  }, { owns: child => child.trash })

const humanoidOperationTarget = ask({ card: 'humanoid_resources', choose: 'operation-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Play an operation?'),
    g.corp.hand.filter((t) => g.canPlay(t)),
    true,
    p,
    { purpose: 'playOperation' },
  ),
  function* ({ g }, q?: Piece): Flow {
    if (q) yield* g.play(q)
  })

const phatChoice = ask({ card: 'phat_gioan_baotixita', choose: 'power-for-damage' },
  ({ g, p }: CardContext) => g.choose(C, msg('Remove power to increase damage'), amounts(Math.min(firstAgendaDamage.maxPower, p.counters.power)), p), phatDamage)

const plutusConfirm = ask({ card: 'plutus', choose: 'additional-rez-cost' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('How will you pay the extra rez cost?'),
    yes: msg('Forfeit an agenda'), no: msg('Reveal and trash 3 from HQ'),
  }, p, 'forfeit'), plutusPayment)
