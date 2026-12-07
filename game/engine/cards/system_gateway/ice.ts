import { after, follow } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { attacked, central, gain, tag, tagUnless, trashRunner } from '../shared/gateway.ts'
import { eligible, end, lockAccess, net, trash } from '../shared/ice.ts'

const bran: Effect = function* (g, p) {
  if (p.zone !== 'installed') return
  return yield* follow(g.pick(
    'corp',
    msg('Install ice inward from Brân 1.0 for free?'),
    [...g.corp.hand, ...g.corp.discard].filter((c) => c.card.type === 'ice'),
    true,
    p,
    { installDiscount: Infinity, server: p.server, inwardFrom: p.uid },
  ), branSelected, { g, p })
}

export const iceCards: Record<string, Definition> = {
  ansel_1_0: {
    iceBreakCost: -1,
    subs: [
      trash(),
      function* (g, p) {
        return yield* follow(g.pick(
          'corp',
          msg('Install from HQ or Archives?'),
          [...g.corp.hand, ...g.corp.discard].filter((c) => g.canInstall(c)),
          true,
          p,
          { installDiscount: 0 },
        ), ansel10SubsAfterPick, { g })
      },
      lockAccess,
    ],
  },
  bran_1_0: { subs: [bran, end, end], iceBreakCost: -1 },
  diviner: {
    subs: [
      risk({ damage: 1, end: 'conditional' }, function* (g, p) {
        return yield* follow(g.damage(1, 'net', p), divinerSubsAfterDamage, { g })
      }),
    ],
  },
  karuna: {
    subs: [
      risk({ damage: 2 }, function* (g, p) {
        return yield* follow(g.damage(2, 'net', p), karunaSubsAfterDamage, { g, p })
      }),
      net(2),
    ],
  },
  funhouse: {
    encounter: function* (g, p) {
      if (g.mod('preventTagCost')) return g.endRun()
      const choice = g.choose(
        'runner',
        msg('Enter Funhouse?'),
        [
          { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
          { value: 'take-tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
        ],
        p,
        'mode',
      )
      return yield* follow(choice, enterFunhouse, { g, p })
    },
    subs: [tagUnless(4)],
  },
  ping: {
    ai: { runTag: 'rez' },
    rez: orderAs((g, p) => attacked(g, p) ? undefined : 'noTargets', function* (g, p) {
      if (attacked(g, p)) yield* g.tag(1, false, p)
    }),
    subs: [end],
  },
  ballista: {
    subs: [
      risk({ trash: true, end: 'run' }, function* (g, p) {
        if (!eligible(g, 'program').length) return g.endRun()
        const choice = g.choose(
          'corp',
          msg('Resolve Ballista'),
          [
            { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
            { value: 'trash', ...labeled(msg('Trash 1 program')) },
          ],
          p,
          'mode',
        )
        return yield* follow(choice, resolveBallista, { g, p })
      }),
    ],
  },
  pharos: {
    advanceable: true,
    strength: (_g, p) => (p.counters.advancement >= 3 ? 5 : 0),
    subs: [tag, end, end],
  },
  palisade: { subs: [end], strength: (_g, p) => (central(p.server) ? 0 : 2) },
  tithe: { subs: [net(1), gain(1)] },
  whitespace: {
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('runner', -3)
      }),
      risk({ end: 'conditional' }, function* (g) {
        if (g.runner.credits <= 6) g.endRun()
      }),
    ],
  },
}

const branSelected = after('bran_1_0', 'install-inward',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) yield* g.install(q, p.server, Infinity, g.servers.find((s) => s.id === p.server)!.ice.indexOf(p))
  })

const ansel10SubsAfterPick = after('ansel_1_0', 'subs-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.install(t)
  })

const divinerSubsAfterDamage = after('diviner', 'subs-after-damage',
  function* ({ g }: { g: Game }, answer: Piece[]): Flow {
    const [lost] = answer
    if ((lost?.card.cost ?? 0) % 2) g.endRun()
  })

const karunaSubsAfterDamage = after('karuna', 'subs-after-damage',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    if (!g.run) return
    const leave = g.yes('runner', msg('Jack out before the next subroutine?'), p, 'jackOut')
    return yield* follow(leave, leaveKaruna, { g })
  })

const leaveKaruna = after('karuna', 'jack-out', function* ({ g }: { g: Game }, leave: boolean): Flow {
  if (leave) return yield* g.jackOut()
})

const enterFunhouse = after('funhouse', 'enter',
  function* ({ g, p }: { g: Game; p: Piece }, takeTag: number): Flow {
    if (takeTag) return yield* g.tag(1, true, p)
    g.endRun()
  })

const resolveBallista = after('ballista', 'resolve',
  function* ({ g, p }: { g: Game; p: Piece }, trashProgram: number): Flow {
    if (trashProgram) return yield* trashRunner(['program'])(g, p)
    g.endRun()
  })
