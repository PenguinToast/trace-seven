import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { attacked, central, gain, tag, tagUnless, trashRunner } from '../shared/gateway.ts'
import { adv, arrow, eligible, end, lockAccess, net, trash } from '../shared/ice.ts'

const bran: Effect = function* (g, p) {
  if (p.zone !== 'installed') return
  return yield* branIce({ g, p })
}

export const iceCards: Record<string, Definition> = {
  ansel_1_0: {
    iceBreakCost: -1,
    subs: [
      trash,
      risk({ installFrom: 'hqArchives' }, function* (g, p) {
        return yield* anselInstall({ g, p })
      }),
      lockAccess,
    ],
  },
  bran_1_0: { subs: [risk({ installFrom: 'hqArchives', iceOnly: 'inward' }, bran), end, end], iceBreakCost: -1 },
  diviner: {
    subs: [
      arrow(risk({ damage: 1, end: 'conditional', endOnOddCost: true }, function* (g, p) {
        return yield* divinerRule.resolve({ damage: [], g }, g.damage(1, 'net', p))
      }), child => !!child.card),
    ],
  },
  karuna: {
    subs: [
      arrow(risk({ damage: 2 }, function* (g, p) {
        return yield* karunaRule.resolve({ g, p }, g.damage(2, 'net', p))
      }), child => !!child.card || child.choice === 'jack-out' ||
        child.mechanic === 'run-interrupt' && Reflect.get(child.selection, 'event') === 'jackOut'),
      net(2),
    ],
  },
  funhouse: {
    ai: { runTag: 'encounter' },
    encounter: function* (g, p) {
      if (g.mod('preventTagCost')) return g.endRun()
      return yield* enterFunhouseChoice({ g, p })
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
        return yield* resolveBallistaChoice({ g, p })
      }),
    ],
  },
  pharos: {
    advanceable: true,
    strength: (g, p) => (adv(p, g) >= 3 ? 5 : 0),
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

const branIce = ask({ card: 'bran_1_0', choose: 'install-inward-ice-for-free' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install ice inward from {0} for free?', cardName(p)),
    [...g.corp.hand, ...g.corp.discard].filter((c) => c.card.type === 'ice'),
    true,
    p,
    { installDiscount: Infinity, server: p.server, inwardFrom: p.uid },
  ),
  function* ({ g, p }, q): Flow {
    if (q) yield* g.install(q, p.server, Infinity, g.servers.find((s) => s.id === p.server)!.ice.indexOf(p))
  })

const anselInstall = ask({ card: 'ansel_1_0', choose: 'install-from-hq-or-archives' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install from HQ or Archives?'),
    [...g.corp.hand, ...g.corp.discard].filter((c) => g.canInstall(c)),
    true,
    p,
    { installDiscount: 0 },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.install(t)
  })

const divinerRule = cardRule('diviner', function* (state: { g: Game; damage: Piece[] }): Flow {
  const { g } = state
  const answer = state.damage
  const [lost] = answer
  if ((lost?.card.cost ?? 0) % 2) g.endRun()
}, child => child.firing && child.damage, undefined, (state, event) => {
  if (event.kind === 'damage') state.damage = event.cards
})

const karunaRule = cardRule('karuna', function* ({ g, p }: CardContext): Flow {
    if (!g.run) return
    return yield* leaveKarunaConfirm({ g, p })
  }, child => child.firing && child.damage)

const leaveKarunaConfirm = ask({ card: 'karuna', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Jack out before the next subroutine?'), p, 'jackOut'),
  function* ({ g }, leave): Flow {
    if (leave) return yield* g.jackOut()
  })

const enterFunhouseChoice = ask({ card: 'funhouse', choose: 'take-tag-or-end-run' },
  ({ g, p }: CardContext) => g.choose(
    'runner',
    msg('Enter {0}?', cardName(p)),
    [
      { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
      { value: 'take-tag', ...labeled(msg('Take 1 tag')), subEffect: { tag: true } },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, takeTag): Flow {
    if (takeTag) return yield* g.tag(1, true, p)
    g.endRun()
  })

const ballistaTrash = trashRunner('ballista', ['program'])
const resolveBallistaChoice = ask({ card: 'ballista', choose: 'trash-program-or-end-run' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Resolve {0}', cardName(p)),
    [
      { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
      { value: 'trash', ...labeled(msg('Trash 1 program')) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, trashProgram): Flow {
    if (trashProgram) return yield* ballistaTrash(g, p)
    g.endRun()
  })
