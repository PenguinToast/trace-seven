import { orderAs, type Definition, type Effect } from '../../api.ts'
import { firstInstalledCorpTrash } from '../shared/assets.ts'
import { all, both, count, gain, iceAt, paid } from '../shared/extras.ts'

const dividends = (n: number, fn: Effect): Definition => ({
  score: orderAs((_g, p) => p.marks.excess ? 'fixed' : 'inert', function* (g, p) {
    p.counters.agenda = p.marks.excess * n
  }),
  when: { turnEnd: (g, p) => g.active === 'corp' && p.counters.agenda > 0 },
  on: {
    turnEnd: function* (g, p) {
      if (yield* g.yes('corp', 'Spend an agenda counter?', p)) {
        p.counters.agenda--
        yield* fn(g, p)
      }
    },
  },
})

export const agendaCards: Record<string, Definition> = {
  aggressive_trendsetting: {
    oncePerTrash: true,
    when: {
      trash: (g, p, t) => g.active === 'runner' && firstInstalledCorpTrash(g, p, t),
    },
    on: {
      trash: function* (g, p) {
        if (g.runner.clicks && (yield* g.yes('runner', 'Spend a click to deny the Corp an extra click?', p)))
          g.runner.clicks--
        else g.flags.nextClicks = (g.flags.nextClicks || 0) + 1
      },
    },
  },
  project_ingatan: dividends(1, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Install from Archives',
      g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
      false,
      p,
      { installDiscount: Infinity },
    )
    if (t) yield* g.install(t, undefined, Infinity)
  }),
  proprionegation: {
    smartStop: ({ game, window }) =>
      (window === 'initiation' && game.run?.server !== 'archives') ||
      window === 'approach-server' ||
      (window === 'encounter-ice' && !!game.run?.flags.forcedDepth),

    score: count(1),
    abilities: paid(
      'Move the run to Archives',
      function* (g) {
        const r = g.run!
        r.flags[r.flags.forcedDepth ? 'redirectAfterEncounter' : 'redirected'] = 1
        r.server = 'archives'
        r.position = iceAt(g, 'archives').length
        g.report({ kind: 'run', side: 'runner' }, 'Run redirected to Archives')
      },
      (g) =>
        !!g.run &&
        !g.run.flags.offRun &&
        !g.run.flags.reachedServer &&
        !(
          g.run.server === 'archives' &&
          g.run.phase === 'approach-ice' &&
          g.run.position === iceAt(g, 'archives').length
        ),
    ),
  },
  sericulture_expansion: dividends(1, function* (g, p) {
    const t = yield* g.pick('corp', 'Place 2 advancement counters', all(g), false, p, { purpose: 'advance' })
    if (t) {
      t.counters.advancement = (t.counters.advancement || 0) + 2
      t.marks.noScore = g.serial
    }
  }),
  embedded_reporting: dividends(2, function* (g, p) {
    const t = yield* g.pick(
      'corp',
      'Reveal an operation',
      g.corp.deck.filter((t) => t.card.type === 'operation'),
      true,
      p,
    )
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      g.move(t, 'deck')
    }
  }),
  next_big_thing: {
    stolenActive: true,
    ...both(count(1)),
    abilities: paid(
      'Draw 4 and shuffle cards into R&D',
      function* (g, p) {
        yield* g.draw('corp', 4)
        for (;;) {
          const t = yield* g.pick('corp', 'Shuffle into R&D', g.corp.hand, true, p, { purpose: 'recycle' })
          if (!t) break
          g.move(t, 'deck')
        }
        g.shuffle('corp')
      },
      () => true,
      true,
    ),
  },
  greenmail: { score: gain(2), on: { forfeit: gain(4) }, when: { forfeit: (g, p, t) => p === t } },
  off_the_books: dividends(1, function* (g, p) {
    const t = yield* g.pick('corp', 'Search R&D', g.corp.deck, true, p)
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      if (g.canInstall(t, Infinity) && (yield* g.yes('corp', 'Install for free?', t)))
        yield* g.install(t, undefined, Infinity)
      else g.move(t, 'hand')
    }
  }),
}
