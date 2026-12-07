import { after, follow, resolved } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { amounts } from '../shared/events.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece, RezPayment } from '../../api.ts'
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
  const max = Math.min(2, p.counters.power ?? 0)
  return yield* follow(max ? g.choose(C, msg('Remove power to increase damage'), amounts(max), p) : resolved(0),
    phatDamage, { g, p })
}

const phatDamage = after('phat_gioan_baotixita', 'increase-damage',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    if (n) plus(p, 'power', -n)
    yield* g.damage({ base: 1, bonus: n, reason: 'power spent' }, 'net', p)
  })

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
    access: paidTrap(byte.cost, function* (g, p) {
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
      return yield* follow(g.yes(C, msg('Trash to gain {0} and drain {1}?', 3 * n, 2 * n), p), idiosyncresisTrashAsset, { g, p, n })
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
      const cost = agendas.length && g.corp.hand.length >= 3 ? g.yes(C, {
        prompt: msg('How will you pay the extra rez cost?'),
        yes: msg('Forfeit an agenda'), no: msg('Reveal and trash 3 from HQ'),
      }, p, 'forfeit') : resolved(!!agendas.length)
      return yield* follow(cost, plutusPayment, { g, p, agendas })
    },
    // A facedown card may be a transaction. Don't expose it through timing.
    ...atStart(optionalWhen(g => g.corp.discard.some(t => !t.faceup || playableTransaction(g, t)), function* (g, p) {
      return yield* follow(g.pick(
        C,
        msg('Play a transaction from Archives?'),
        g.corp.discard.filter((c) => playableTransaction(g, c)),
        true,
        p,
        { purpose: 'playOperation' },
      ), plutusPlayTransaction, { g })
    })),
  },
}

const humanoidGainAndDraw = after('humanoid_resources', 'gain-and-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.gain(C, 4)
    return yield* follow(g.draw(C, 3), humanoidFirstInstall, { g, p })
  })

const ottoGainClicks = after('otto_campaign', 'gain-clicks',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.changeClicks('corp', 2, p)
  })

const byteDealDamage = after('byte', 'deal-damage',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.damage(byte.base, 'net', p)
  })

const idiosyncresisTrashAsset = after('idiosyncresis', 'trash-asset',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, answer: boolean): Flow {
    if (answer) return yield* follow(g.trash(p), idiosyncresisChangeCredits, { g, n })
  })

const anthillDraw = after('anthill_excavation_contract', 'draw',
  function* ({ g }: { g: Game }): Flow {
    yield* g.draw(C, 1)
  })

const plutusPayment = after('plutus', 'choose-cost',
  function* ({ g, p, agendas }: { g: Game; p: Piece; agendas: Piece[] }, forfeit: boolean): Flow<RezPayment> {
    if (forfeit)
      return yield* follow(g.pick(C, msg('Forfeit an agenda'), agendas, false, p,
        { purpose: 'forfeit', verb: 'Forfeit' }), plutusForfeit, {})
    return yield* follow(selectCards(g, C, msg('Reveal and trash 3 cards from HQ'), g.corp.hand, 3, {
      focus: p, purpose: 'trash', verb: 'Trash', hint: msg('This pays the extra cost to rez Plutus.'),
    }), plutusTrash, {})
  })

const plutusForfeit = after('plutus', 'forfeit-agenda',
  function* (_: object, q?: Piece): Flow<RezPayment> { return { kind: 'forfeit', card: q! } })
const plutusTrash = after('plutus', 'reveal-trash',
  function* (_: object, chosen: Piece[]): Flow<RezPayment> { return { kind: 'reveal-trash', cards: chosen } })

const plutusPlayTransaction = after('plutus', 'play-transaction',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.play(q, true)
  })

const humanoidFirstInstall = after('humanoid_resources', 'first-install',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(install(g, p), humanoidSecondInstall, { g, p })
  })

const idiosyncresisChangeCredits = after('idiosyncresis', 'change-credits',
  function* ({ g, n }: { g: Game; n: number }): Flow {
    g.gain(C, n * 3)
    g.gain(R, -2 * n)
  })

const humanoidSecondInstall = after('humanoid_resources', 'second-install',
  function* ({ g, p }: { g: Game; p: Piece }, answer: Piece | undefined): Flow {
    return yield* follow(answer ? install(g, p) : resolved(undefined), humanoidChooseOperation, { g, p })
  })

const humanoidChooseOperation = after('humanoid_resources', 'choose-operation',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      C,
      msg('Play an operation?'),
      g.corp.hand.filter((t) => g.canPlay(t)),
      true,
      p,
      { purpose: 'playOperation' },
    ), humanoidOperation, { g })
  })

const humanoidOperation = after('humanoid_resources', 'play-operation',
  function* ({ g }: { g: Game }, q?: Piece): Flow {
    if (q) yield* g.play(q)
  })
