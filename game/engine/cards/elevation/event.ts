import { orderAs } from '../../api.ts'
import type { Definition } from '../../api.ts'
import {
  C,
  R,
  bottom,
  freeRun,
  gain,
  install,
  number,
  prog,
  runAt,
  sample,
  site,
} from '../shared/events.ts'

export const eventCards: Record<string, Definition> = {
  charm_offensive: {
    play: runAt('archives'),
    on: {
      access: function* (g, p, q) {
        if (q?.zone === 'discard') p.marks[q.id] = 1
      },
      runEnd: function* (g, p) {
        const q = yield* g.pick(
          R,
          'Trash a rezzed copy?',
          g
            .installed(C)
            .filter((t) => t.rezzed && p.marks[t.id] && !g.mod('cannotTrash', t) &&
              g.mod('trashGrip', t) <= g.runner.hand.length),
          true,
          p,
        )
        if (q) yield* g.trashMany([q], R)
      },
    },
  },
  scrounge: {
    play: function* (g) {
      yield* install(g, R, g.runner.discard.filter(prog), 0, false)
      const q = yield* g.pick(
        R,
        'Put a program on the bottom of the stack?',
        g.runner.discard.filter(prog),
        true,
        undefined,
        { purpose: 'discard' },
      )
      if (q) bottom(g, q)
    },
  },
  shred: {
    play: freeRun,
    mod: { interceptEndRun: (_g, p) => (p.marks.used ? 0 : 1) },
    on: {
      wouldEndRun: function* (g, p) {
        p.marks.used = 1
        const n = site(g)?.root.length ?? 0
        if (
          n <= g.corp.hand.length &&
          (yield* g.yes(C, 'Reveal and trash ' + n + ' random cards from HQ to end the run?', p))
        ) {
          const set = sample(g, g.corp.hand, n)
          g.revealCards(C, set)
          yield* g.trashMany(set, C, true)
        } else g.run!.flags.preventEnd = 1
      },
    },
  },
  clean_getaway: { play: freeRun, on: { success: orderAs('fixed', gain(R, 6)) } },
  lie_low: {
    play: function* (g, p) {
      if (
        (yield* g.choose(
          R,
          'Choose one effect',
          [
            { value: 'draw', label: 'Draw 4 cards' },
            { value: 'remove-tags', label: g.runner.tags ? 'Remove up to 2 tags' : 'Remove tags · no tags' },
          ],
          p, 'mode',
        )) === 0
      )
        yield* g.draw(R, 4)
      else yield* g.removeTags(yield* number(g, R, 'How many tags will you remove?', Math.min(g.runner.tags, 2)), p)
    },
  },
  maintenance_access: {
    play: runAt('archives'),
    on: {
      beforeApproach: function* (g) {
        if (g.run?.server === 'archives') {
          g.run.server = 'hq'
          g.report({ kind: 'run', side: 'runner' }, 'Runner redirects the run to HQ')
        }
      },
    },
  },
  transfer_of_wealth: {
    when: { success: (g) => g.run?.server === 'hq' },
    play: runAt('hq'),
    on: {
      success: function* (g) {
        const loss = Math.min(3, g.corp.credits)
        g.gain(C, -loss)
        yield* g.tag(1)
        g.gain(R, 2 * loss)
      },
    },
  },
  illumination: {
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: {
      success: function* (g) {
        for (let i = 0; i < 3; i++) if (!(yield* install(g, R, g.runner.hand, 1))) break
      },
    },
  },
  ritual: {
    play: function* (g) {
      yield* g.draw(R, g.runner.clicks)
    },
  },
}
