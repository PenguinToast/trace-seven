import type { Definition } from '../../api.ts'
import {
  C,
  R,
  additionalCost,
  bottom,
  draw,
  gain,
  hwProg,
  iced,
  install,
  modes,
  remove,
  run,
  runAt,
  select,
  setAsideAccess,
} from '../shared/events.ts'

export const eventCards: Record<string, Definition> = {
  isolation: additionalCost('resource', 7, 0),
  always_have_a_backup_plan: {
    play: function* (g, p) {
      yield* run(g, p)
      const retry = g.servers.find((s) => p.marks['server:' + s.id])
      if (retry && (yield* g.yes(R, 'Run ' + retry.label + ' again?', p))) {
        p.marks.retry = 1
        yield* g.makeRun(retry.id, p, { flags: { freeRun: 1 } })
      }
    },
    on: {
      encounter: function* (g, p, q) {
        if (!q) return
        if (p.marks.retry) {
          if (p.marks[q.uid]) g.run!.flags.bypass = 1
        } else {
          for (const t of g.installed(C)) delete p.marks[t.uid]
          p.marks[q.uid] = 1
        }
      },
      runEnd: function* (g, p) {
        if (!g.run?.successful) p.marks['server:' + g.run!.server] = 1
      },
    },
  },
  blueberry_diesel: {
    play: function* (g) {
      const list = g.runner.deck.slice(0, 2)
      if (list.length) g.log('Top of stack · ' + list.map((c) => c.card.title).join(', '), R)
      const q = yield* g.pick(R, 'Put one on the bottom?', list, true)
      if (q) bottom(g, q)
      yield* g.draw(R, 2)
    },
  },
  in_the_groove: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      p.marks.untilEndOfTurn = 1
    },
    when: { install: (_g, _p, t) => t?.owner === R && (t.card.cost ?? 0) > 0 },
    on: {
      install: function* (g, p) {
        yield* modes(g, p, 1, {
          'gain-1-credit': { label: 'Gain 1 credit', effect: gain(R, 1) },
          'draw-1-card': { label: 'Draw 1 card', effect: draw(R, 1) },
        })
      },
    },
  },
  khusyuk: {
    play: runAt('rd'),
    on: {
      replaceBreach: function* (g) {
        if (g.run?.server !== 'rd') return
        g.run.flags.noBreach = 1
        const costs = [...new Set(g.rig.map((q) => q.card.cost || 0).filter((n) => n > 0))].sort(
          (a, b) => a - b,
        )
        const label = [...costs.map((n) => String(n)), 'Unmatched cost']
        const cost =
          costs[
            yield* g.choose(
              R,
              'Choose an install cost',
              label.map((label, i) => ({ value: costs[i] ?? 'unmatched', label })),
            )
          ]
        yield* setAsideAccess(g, Math.min(6, g.rig.filter((t) => t.card.cost === cost).length))
      },
    },
  },
  spec_work: additionalCost('program', 4, 2),
  direct_access: {
    payExtra: function* (g) {
      g.flags.blank = 1
    },
    play: function* (g, p) {
      yield* run(g, p)
      if (yield* g.yes(R, 'Shuffle Direct Access into the stack?', p)) {
        g.move(p, 'deck')
        g.shuffle(R)
      }
      g.flags.blank = 0
      yield* g.emit('unblanked')
    },
  },
  rejig: {
    canPlay: (g) => g.rig.some(hwProg),
    play: function* (g) {
      const q = (yield* g.pick(R, 'Return a card to the grip', g.rig.filter(hwProg)))!
      yield* g.uninstall(q, 'hand')
      while (g.memory() > g.maxMemory()) {
        const old = yield* g.pick(
          R,
          'Free memory · Trash a program',
          g.rig.filter((t) => t.card.type === 'program'),
        )
        if (!old) break
        yield* g.trash(old)
      }
      yield* install(g, R, g.runner.hand.filter(hwProg), q.card.cost ?? 0, false)
    },
  },
  moshing: {
    canPlay: (g, p) => g.runner.hand.length >= 3 + Number(p.zone === 'hand'),
    payExtra: function* (g) {
      yield* g.trashMany(yield* select(g, R, 'Trash 3 cards', g.runner.hand, 3, false), R)
    },
    play: function* (g) {
      g.gain(R, 3)
      yield* g.draw(R, 3)
    },
  },
  bravado: {
    canPlay: (g) => g.servers.some(iced),
    play: function* (g, p) {
      yield* run(g, p, iced)
    },
    on: {
      runEnd: function* (g) {
        g.gain(R, 6 + Object.keys(g.run!.flags).filter((key) => key.startsWith('passed:')).length)
      },
    },
  },
  harmony_ar_therapy: {
    play: function* (g, p) {
      const targets = yield* select(
        g,
        R,
        'Shuffle up to five different cards into the stack',
        g.runner.discard,
        5,
        true,
        true,
      )
      for (const q of targets) g.move(q, 'deck')
      g.shuffle(R)
      remove(g, p)
    },
  },
}
