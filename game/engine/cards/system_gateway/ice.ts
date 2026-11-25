import type { Definition, Effect } from '../../api.ts'
import { attacked, central, gain, tag, tagUnless, trashRunner } from '../shared/gateway.ts'

const end: Effect = function* (g) {
  g.endRun()
}

const bran: Effect = function* (g, p) {
  if (p.zone !== 'installed') return
  const q = yield* g.pick(
    'corp',
    'Install ice inward from Brân 1.0 for free?',
    [...g.corp.hand, ...g.corp.discard].filter((c) => c.card.type === 'ice'),
    true,
    p,
    { installDiscount: Infinity, server: p.server, inwardFrom: p.uid },
  )
  if (q) yield* g.install(q, p.server, Infinity, g.servers.find((s) => s.id === p.server)!.ice.indexOf(p))
}

export const iceCards: Record<string, Definition> = {
  ansel_1_0: {
    iceBreakCost: -1,
    subs: [
      trashRunner(['hardware', 'program', 'resource']),
      function* (g, p) {
        const t = yield* g.pick(
          'corp',
          'Install from HQ or Archives?',
          [...g.corp.hand, ...g.corp.discard].filter((c) => g.canInstall(c)),
          true,
          p,
          { installDiscount: 0 },
        )
        if (t) yield* g.install(t)
      },
      function* (g) {
        if (g.run) {
          g.run.flags.noSteal = 1
          g.run.flags.noTrash = 1
        }
      },
    ],
  },
  bran_1_0: { subs: [bran, end, end], iceBreakCost: -1 },
  diviner: {
    subs: [
      function* (g, p) {
        const [lost] = yield* g.damage(1, 'net', p)
        if ((lost?.card.cost ?? 0) % 2) g.endRun()
      },
    ],
  },
  karuna: {
    subs: [
      function* (g, p) {
        yield* g.damage(2, 'net', p)
        if (g.run && (yield* g.yes('runner', 'Jack out before the next subroutine?', p))) yield* g.jackOut()
      },
      function* (g, p) {
        yield* g.damage(2, 'net', p)
      },
    ],
  },
  funhouse: {
    encounter: function* (g, p) {
      if (
        !g.mod('preventTagCost') &&
        (yield* g.choose(
          'runner',
          'Enter Funhouse?',
          [
            { value: 'end', label: 'End the run' },
            { value: 'take-tag', label: 'Take 1 tag' },
          ],
          p,
        ))
      ) {
        const before = g.runner.tags
        yield* g.tag(1)
        if (g.runner.tags === before) g.endRun()
      } else g.endRun()
    },
    subs: [tagUnless(4)],
  },
  ping: {
    rez: function* (g, p) {
      if (attacked(g, p)) yield* g.tag(1, false, p)
    },
    subs: [end],
  },
  ballista: {
    subs: [
      function* (g, p) {
        const programs = g.rig.filter((c) => c.card.type === 'program')
        if (
          programs.length &&
          (yield* g.choose(
            'corp',
            'Resolve Ballista',
            [
              { value: 'end', label: 'End the run' },
              { value: 'trash', label: 'Trash 1 program' },
            ],
            p,
          ))
        )
          yield* trashRunner(['program'])(g, p)
        else g.endRun()
      },
    ],
  },
  pharos: {
    advanceable: true,
    strength: (_g, p) => (p.counters.advancement >= 3 ? 5 : 0),
    subs: [tag, end, end],
  },
  palisade: { subs: [end], strength: (_g, p) => (central(p.server) ? 0 : 2) },
  tithe: {
    subs: [
      function* (g, p) {
        yield* g.damage(1, 'net', p)
      },
      gain(1),
    ],
  },
  whitespace: {
    subs: [
      function* (g) {
        g.gain('runner', -3)
      },
      function* (g) {
        if (g.runner.credits <= 6) g.endRun()
      },
    ],
  },
}
