import type { Definition, Effect, Piece } from '../../api.ts'
import {
  C,
  R,
  ability,
  adv,
  atStart,
  gain,
  install,
  once,
  own,
  paidTrap,
  plus,
  power,
  runnerTrash,
} from '../shared/assets.ts'

const phat: Effect = function* (g, p) {
  if (!once(g, p)) return
  p.marks.used = g.serial
  const n = yield* g.choose(
    C,
    'Remove power to increase damage',
    ['0', '1', '2'].slice(0, 1 + (p.counters.power || 0)),
    p,
  )
  plus(p, 'power', -n)
  yield* g.damage(1 + n, 'net', p)
}

export const assetCards: Record<string, Definition> = {
  humanoid_resources: {
    abilities: ability('Trash · gain 4, draw 3, install and play', 3, function* (g, p) {
      yield* g.trash(p)
      g.gain(C, 4)
      yield* g.draw(C, 3)
      if (yield* install(g, p)) yield* install(g, p)
      const q = yield* g.pick(
        C,
        'Play an operation?',
        g.corp.hand.filter((t) => g.canPlay(t)),
        true,
        p,
      )
      if (q) yield* g.play(q)
    }),
  },
  otto_campaign: {
    rez: function* (g, p) {
      plus(p, 'credit', 6)
    },
    ...atStart(function* (g, p) {
      g.gain(C, Math.min(2, p.counters.credit))
      if (plus(p, 'credit', -2) <= 0) {
        yield* g.trash(p)
        g.corp.clicks += 2
      }
    }),
  },
  byte: {
    access: paidTrap(4, function* (g, p) {
      yield* g.tag(1)
      yield* g.damage(3, 'net', p)
    }),
  },
  phat_gioan_baotixita: {
    when: { turnEnd: own, steal: once, score: once },
    on: { turnEnd: power, score: phat, steal: phat },
  },
  idiosyncresis: {
    usesAdvancementsAtTurnStart: true,

    advanceable: true,
    ...atStart(function* (g, p) {
      const n = adv(p)
      if (yield* g.yes(C, 'Trash to gain ' + 3 * n + ' and drain ' + 2 * n + '?', p)) {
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
    rez: function* (g, p) {
      plus(p, 'credit', 8)
    },
    ...atStart(function* (g, p) {
      g.gain(C, Math.min(p.counters.credit, 4))
      if (plus(p, 'credit', -4) <= 0) yield* g.trash(p)
      yield* g.draw(C, 1)
    }),
  },
  plutus: {
    canRez: (g) => !!g.corp.scored.length || g.corp.hand.length >= 3,
    payRez: function* (g, p, cost) {
      const agendas = g.corp.scored.filter((c) => !c.marks.noForfeit)
      if (
        agendas.length &&
        (g.corp.hand.length < 3 || (yield* g.yes(C, 'Forfeit an agenda instead of 3 HQ cards?', p)))
      ) {
        const q = (yield* g.pick(C, 'Forfeit an agenda', agendas, false, p))!
        g.move(q, 'other')
      } else {
        if (g.corp.hand.length < 3) return -1
        const chosen: Piece[] = []
        for (let i = 0; i < 3; i++)
          chosen.push(
            (yield* g.pick(
              C,
              'Choose 3 HQ cards',
              g.corp.hand.filter((t) => !chosen.includes(t)),
              false,
              p,
            ))!,
          )
        g.revealCards(C, chosen)
        yield* g.trashMany(chosen, C, true)
      }
      return cost
    },
    ...atStart(function* (g, p) {
      const q = yield* g.pick(
        C,
        'Play a transaction from Archives?',
        g.corp.discard.filter((c) => c.card.subtypes.includes('transaction') && g.canPlay(c)),
        true,
        p,
      )
      if (q) yield* g.play(q, true)
    }),
  },
}
