import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { amounts } from '../shared/events.ts'
import { optionalWhen, orderAs, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { forfeit } from '../shared/extras.ts'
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
  const n = max ? yield* g.choose(C, msg('Remove power to increase damage'), amounts(max), p) : 0
  if (n) plus(p, 'power', -n)
  yield* g.damage({ base: 1, bonus: n, reason: 'power spent' }, 'net', p)
}

const byte = { base: 3, cost: 4 } as const

export const assetCards: Record<string, Definition> = {
  humanoid_resources: {
    abilities: ability('Trash · gain 4, draw 3, install and play', msg('Trash'), 3, function* (g, p) {
      yield* g.trash(p)
      g.gain(C, 4)
      yield* g.draw(C, 3)
      if (yield* install(g, p)) yield* install(g, p)
      const q = yield* g.pick(
        C,
        msg('Play an operation?'),
        g.corp.hand.filter((t) => g.canPlay(t)),
        true,
        p,
        { purpose: 'playOperation' },
      )
      if (q) yield* g.play(q)
    }),
  },
  otto_campaign: {
    rez: orderAs('fixed', function* (g, p) {
      g.store(p, 6)
    }),
    ...atStart(orderAs(campaignOrder(2), function* (g, p) {
      g.gain(C, Math.min(2, p.counters.credit))
      if (g.store(p, -2) <= 0) {
        yield* g.trash(p)
        g.changeClicks('corp', 2, p)
      }
    })),
    ai: { deferredIncome: true },
  },
  byte: {
    ai: { accessDamage: byte },
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: paidTrap(byte.cost, function* (g, p) {
      yield* g.tag(1)
      yield* g.damage(byte.base, 'net', p)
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
      if (yield* g.yes(C, msg('Trash to gain {0} and drain {1}?', 3 * n, 2 * n), p)) {
        yield* g.trash(p)
        g.gain(C, n * 3)
        g.gain(R, -2 * n)
      }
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
      if (g.store(p, -4) <= 0) yield* g.trash(p)
      yield* g.draw(C, 1)
    })),
    ai: { deferredIncome: true },
  },
  plutus: {
    canRez: (g, _p, discount) =>
      discount === Infinity || g.corp.hand.length >= 3 || g.corp.scored.some((c) => !c.marks.noForfeit),
    additionalRezCost: function* (g, p) {
      const agendas = g.corp.scored.filter((c) => !c.marks.noForfeit)
      if (
        agendas.length &&
        (g.corp.hand.length < 3 || (yield* g.yes(C, {
          prompt: msg('How will you pay the extra rez cost?'),
          yes: msg('Forfeit an agenda'), no: msg('Reveal and trash 3 from HQ'),
        }, p, 'forfeit')))
      ) {
        const q = (yield* g.pick(C, msg('Forfeit an agenda'), agendas, false, p, { purpose: 'forfeit', verb: 'Forfeit' }))!
        return () => forfeit(g, q)
      }
      const chosen = yield* selectCards(g, C, msg('Reveal and trash 3 cards from HQ'), g.corp.hand, 3, {
        focus: p, purpose: 'trash', verb: 'Trash', hint: msg('This pays the extra cost to rez Plutus.'),
      })
      return function* () {
        g.revealCards(C, chosen)
        yield* g.trashMany(chosen, C, 'faceup')
      }
    },
    // A facedown card may be a transaction. Don't expose it through timing.
    ...atStart(optionalWhen(g => g.corp.discard.some(t => !t.faceup || playableTransaction(g, t)), function* (g, p) {
      const q = yield* g.pick(
        C,
        msg('Play a transaction from Archives?'),
        g.corp.discard.filter((c) => playableTransaction(g, c)),
        true,
        p,
        { purpose: 'playOperation' },
      )
      if (q) yield* g.play(q, true)
    })),
  },
}
