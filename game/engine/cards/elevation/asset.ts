import { ask, after, follow, resolved } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { amounts } from '../shared/events.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, RezPayment } from '../../api.ts'
import { campaignOrder } from '../shared/gateway.ts'
import { firstSteal } from '../shared/corpTiming.ts'
import { selectCards } from '../shared/selection.ts'
import {
  C,
  R,
  ability,
  adv,
  atStart,
  firstAgenda,
  gain,
  install,
  own,
  paidTrap,
  plus,
  power,
  runnerTrash,
} from '../shared/assets.ts'

const playableTransaction = (g: Game, t: Piece) => t.card.subtypes.includes('transaction') && g.canPlay(t)

const phat: Effect = function* (g, p) {
  if (p.counters.power) return yield* phatChoice({ g, p })
  return yield* increaseDamage({ g, p }, 0)
}

const phatDamage = after('phat_gioan_baotixita', 'increase-damage', increaseDamage)
function* increaseDamage({ g, p }: CardContext, n: number): Flow {
  if (n) plus(p, 'power', -n)
  yield* g.damage({ base: 1, bonus: n, reason: 'power spent' }, 'net', p)
}

const byte = { base: 3, cost: 4 } as const

export const assetCards: Record<string, Definition> = {
  humanoid_resources: {
    abilities: ability('Trash · gain 4, draw 3, install and play', msg('Trash'), 3, function* (g, p) {
      return yield* follow(g.trash(p), humanoidGainAndDraw, { g, p })
    }),
  },
  otto_campaign: {
    rez: orderAs('fixed', function* (g, p) {
      g.store(p, 6)
    }),
    ...atStart(orderAs(campaignOrder(2), function* (g, p) {
      g.gain(C, Math.min(2, p.counters.credit))
      if (g.store(p, -2) <= 0) {
        return yield* follow(g.trash(p), ottoGainClicks, { g, p })
      }
    })),
    ai: { deferredIncome: true },
  },
  byte: {
    ai: { accessDamage: byte },
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: paidTrap('byte', byte.cost, function* (g, p) {
      return yield* follow(g.tag(1), byteDealDamage, { g, p })
    }),
  },
  phat_gioan_baotixita: {
    turnLimits: [turnLimit('Agenda damage', g => g.flags.steal || g.flags.score)],
    rezBluff: { beforeSteal: true },
    smartRez: ctx => (own(ctx.game) && ctx.window === 'end-window') || firstSteal(ctx),
    when: { turnEnd: own, steal: firstAgenda, score: firstAgenda },
    on: { turnEnd: power, score: phat, steal: phat },
  },
  idiosyncresis: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(function* (g, p) {
      const n = adv(p)
      return yield* idiosyncresisTrashAssetConfirm({ g, p, n })
    }),
  },
  public_access_plaza: {
    ...atStart(gain(1)),
    trash: runnerTrash(function* (g, p) {
      if (p.marks.wasRezzed && Math.max(g.corp.points, g.runner.points) >= 2) yield* g.tag(1)
    }),
  },
  anthill_excavation_contract: {
    rez: orderAs('fixed', function* (g, p) {
      g.store(p, 8)
    }),
    ...atStart(orderAs((_g, p) => p.counters.credit > 4 ? 'corpDraw' : undefined, function* (g, p) {
      g.gain(C, Math.min(p.counters.credit, 4))
      return yield* follow(g.store(p, -4) <= 0 ? g.trash(p) : resolved(), anthillDraw, { g })
    })),
    ai: { deferredIncome: true },
  },
  plutus: {
    canRez: (g, _p, discount) =>
      discount === Infinity || g.corp.hand.length >= 3 || g.corp.scored.some((c) => !c.marks.noForfeit),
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

const humanoidGainAndDraw = after('humanoid_resources', 'gain-and-draw',
  function* ({ g, p }: CardContext): Flow {
    g.gain(C, 4)
    return yield* follow(g.draw(C, 3), humanoidFirstInstall, { g, p })
  })

const ottoGainClicks = after('otto_campaign', 'gain-clicks',
  function* ({ g, p }: CardContext): Flow {
    g.changeClicks('corp', 2, p)
  })

const byteDealDamage = after('byte', 'deal-damage',
  function* ({ g, p }: CardContext): Flow {
    yield* g.damage(byte.base, 'net', p)
  })

const idiosyncresisTrashAssetConfirm = ask('idiosyncresis', 'confirm-trash-asset',
  ({ g, p, n }: { g: Game; p: Piece; n: number }) => g.yes(C, msg('Trash to gain {0} and drain {1}?', 3 * n, 2 * n), p),
  function* ({ g, p, n }, answer): Flow {
    if (answer) return yield* follow(g.trash(p), idiosyncresisChangeCredits, { g, n })
  })

const anthillDraw = after('anthill_excavation_contract', 'draw',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw(C, 1)
  })

const plutusPayment = after('plutus', 'choose-cost', payPlutus)
function* payPlutus(data: CardContext, forfeit: boolean): Flow<RezPayment> {
  return yield* forfeit ? plutusForfeitTarget(data) : plutusCards(data)
}

const plutusForfeitTarget = ask('plutus', 'target-forfeit-agenda',
  ({ g, p }: CardContext) => g.pick(C, msg('Forfeit an agenda'), g.corp.scored.filter(c => !c.marks.noForfeit), false, p,
    { purpose: 'forfeit', verb: 'Forfeit' }),
  function* (_, q?: Piece): Flow<RezPayment> { return { kind: 'forfeit', card: q! } })
const plutusCards = selectCards('plutus',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.corp.hand, count: 3,
    prompt: msg('Reveal and trash 3 cards from HQ'),
    focus: p, purpose: 'trash', verb: 'Trash', hint: msg('This pays the extra cost to rez Plutus.'),
  }),
  function* (_: object, chosen: Piece[]): Flow<RezPayment> { return { kind: 'reveal-trash', cards: chosen } })

const plutusPlayTransactionTarget = ask('plutus', 'target-play-transaction',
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

const humanoidFirstInstall = after('humanoid_resources', 'first-install',
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(install(g, p), humanoidSecondInstall, { g, p })
  })

const idiosyncresisChangeCredits = after('idiosyncresis', 'change-credits',
  function* ({ g, n }: { g: Game; n: number }): Flow {
    g.gain(C, n * 3)
    g.gain(R, -2 * n)
  })

const humanoidSecondInstall = after('humanoid_resources', 'second-install',
  function* ({ g, p }: CardContext, answer: Piece | undefined): Flow {
    return yield* follow(answer ? install(g, p) : resolved(undefined), humanoidChooseOperation, { g, p })
  })

const humanoidChooseOperation = after('humanoid_resources', 'choose-operation',
  function* ({ g, p }: CardContext): Flow {
    return yield* humanoidOperationTarget({ g, p })
  })

const humanoidOperationTarget = ask('humanoid_resources', 'target-play-operation',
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

const phatChoice = ask('phat', 'choice',
  ({ g, p }: CardContext) => g.choose(C, msg('Remove power to increase damage'), amounts(Math.min(2, p.counters.power)), p), phatDamage)

const plutusConfirm = ask('plutus', 'confirm',
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('How will you pay the extra rez cost?'),
    yes: msg('Forfeit an agenda'), no: msg('Reveal and trash 3 from HQ'),
  }, p, 'forfeit'), plutusPayment)
