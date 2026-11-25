import type { Definition, Effect, Game, Value } from '../../api.ts'
import { canBreak } from '../../api.ts'
import { add, central, click, gain, ownerTurn, source } from '../shared/gateway.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const breakers = (g: Game) => g.rig.filter((t) => t.card.subtypes.includes('icebreaker')).length

const breaker = (
  type: string,
  pumpCost: number,
  pump: number | Value,
  breakCost: number | Value = 1,
  breaks = 1,
  onBreak?: Effect,
): Definition => ({ breaker: { type, pumpCost, pump, breakCost, breaks, onBreak } })

const virus: Effect = function* (g, p) {
  add(p, 'virus')
}

const virusCard = (fx = virus): Definition => ({
  install: fx,
  when: { turnStart: ownerTurn },
  on: { turnStart: fx },
})

export const programCards: Record<string, Definition> = {
  botulus: {
    ...virusCard(),
    hostIce: true,
    abilities: (g, p, s, ph) =>
      s === 'runner' &&
      ph === 'encounter-ice' &&
      g.run?.ice === p.host &&
      p.counters.virus > 0 &&
      canBreak(g, p)
        ? [
            {
              kind: 'ability',
              label: 'Break 1 · spend a virus',
              exec: function* () {
                add(p, 'virus', -1)
                yield* g.breakSubs(p, 1)
              },
            },
          ]
        : [],
  },
  buzzsaw: breaker('code gate', 3, 1, 1, 2),
  cleaver: breaker('barrier', 2, 1, 1, 2),
  fermenter: {
    ...virusCard(),
    abilities: click('Trash · gain twice the virus count', function* (g, p) {
      const n = p.counters.virus || 0
      yield* g.trash(p)
      yield* gain(n * 2)(g, p)
    }),
  },
  leech: {
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ reduction: p.counters.virus || 0 }),
    when: { success: (g) => central(g.run?.server) },
    on: { success: virus },
    abilities: (g, p, s, ph) =>
      s === 'runner' && ph === 'encounter-ice' && p.counters.virus
        ? [
            {
              kind: 'ability',
              label: 'Ice −1 strength · spend a virus',
              exec: function* () {
                const r = g.run!
                add(p, 'virus', -1)
                r.boosts[r.ice!.uid] = (r.boosts[r.ice!.uid] || 0) - 1
              },
            },
          ]
        : [],
  },
  carmen: { ...breaker('sentry', 2, 3), cost: (g) => (g.flags.success ? -2 : 0) },
  marjanah: breaker('barrier', 1, 1, (g) => (g.flags.success ? 1 : 2)),
  tranquilizer: {
    hostIce: true,
    ...virusCard(function* (g, p) {
      if (add(p, 'virus') >= 3 && p.host?.rezzed) {
        p.host.rezzed = false
        g.log('Derezzed ' + p.host.card.title)
      }
    }),
  },
  conduit: {
    abilities: click('Run R&D · extra access per virus', function* (g, p) {
      yield* g.makeRun('rd', p)
    }),
    mod: {
      access: (g, p) =>
        source(g, p) && g.run!.successful && g.run!.flags['breaching:rd'] ? p.counters.virus || 0 : 0,
    },
    when: { runEnd: (g) => !!g.run?.successful && g.run.server === 'rd' },
    on: {
      runEnd: function* (g, p) {
        if (yield* g.yes('runner', 'Add a virus to Conduit?', p)) {
          const total = add(p, 'virus')
          g.log('Conduit · +1 virus counter (' + total + ' total)')
        }
      },
    },
  },
  echelon: { ...breaker('sentry', 3, 2), strength: breakers },
  unity: breaker('code gate', 1, breakers),
  mayfly: {
    ...breaker('all', 1, 1, 1, 1, function* (g, p) {
      g.run!.flags[p.uid] = 1
    }),
    when: { runEnd: (g, p) => !!g.run!.flags[p.uid] },
    on: {
      runEnd: function* (g, p) {
        yield* g.trash(p)
      },
    },
  },
}
