import { creditText } from '../../pieces.ts'
import type { Definition, Effect } from '../../api.ts'
import { abilityMode, orderAs } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import {
  alone,
  at,
  both,
  earn,
  faced,
  firstTrash,
  ice,
  is,
  money,
  mu,
  oneCard,
  own,
  paid,
  pay,
  program,
  remove,
} from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const keiko: Effect = orderAs('fixed', function* (g, p) {
  g.gain('runner', 1)
  p.marks.used = g.serial
})

export const hardwareCards: Record<string, Definition> = {
  demolisher: { mod: { mu, trashCost: () => -1 }, when: { trash: firstTrash }, on: { trash: earn(1) } },
  flip_switch: {
    smartStop: (ctx) =>
      runnerTiming.tagRemoval(ctx) ||
      (ctx.window === 'approach-ice' && runnerTiming.encounterEffect(ctx.game, ctx.game.run?.ice)),
    onSmartPass: runnerTiming.passTagRemoval,

    abilities: both(
      abilityMode(
        'jack-out',
        paid(
          'Trash to jack out',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.jackOut()
          },
          (g) => own(g) && !!g.run,
        ),
      ),
      abilityMode(
        'remove-tag',
        paid(
          'Trash to remove a tag',
          function* (g, p) {
            yield* g.trash(p)
            yield* g.removeTags(1, p)
          },
          (g) => own(g) && g.runner.tags > 0,
        ),
      ),
    ),
    when: { beforeTrace: own },
    on: {
      beforeTrace: function* (g, p) {
        if (yield* g.yes('runner', 'Trash Flip Switch to reduce the base trace to 0?', p)) {
          yield* g.trash(p)
          g.flags.trace = 0
        }
      },
    },
  },
  lucky_charm: {
    mod: { interceptEndRun: (g) => (g.flags['success:hq'] ? 1 : 0) },
    when: {
      wouldEndRun: (g) => !!g.flags['success:hq'] && !g.run?.flags.runnerEnd && !g.run?.flags.preventEnd,
    },
    on: {
      wouldEndRun: orderAs(g => g.run?.flags.preventEnd ? 'inert' : undefined, function* (g, p) {
        if (
          !g.run?.flags.preventEnd &&
          (yield* g.yes('runner', 'Remove Lucky Charm to prevent ending the run?', p))
        ) {
          remove(g, p)
          g.run!.flags.preventEnd = 1
        }
      }),
    },
  },
  masterwork_v37: {
    mod: { mu },
    when: { install: (g, p, t) => is(t, 'hardware') && g.flags['install:hardware'] === 1 },
    on: {
      install: oneCard,
      runStart: orderAs(g => g.runner.hand.length ? undefined : 'noTargets', function* (g, p) {
        const q = yield* g.pick(
          'runner',
          'Install hardware for 1 credit more?',
          g.runner.hand.filter((t) => is(t, 'hardware') && g.canInstall(t, -1)),
          true,
          p,
          { installDiscount: -1 },
        )
        if (q) yield* g.install(q, undefined, -1)
      }),
    },
  },
  supercorridor: {
    mod: { mu: () => 2, handSize: () => 1 },
    when: { turnEnd: own },
    on: {
      turnEnd: orderAs((g) => g.corp.credits === g.runner.credits ? undefined : 'dormant', function* (g, p) {
        if (g.corp.credits === g.runner.credits && (yield* g.yes('runner', 'Gain 2 credits?', p)))
          g.gain('runner', 2)
      }),
    },
  },
  devil_charm: {
    on: {
      encounter: function* (g, p, t) {
        if (t && (yield* g.yes('runner', 'Remove Devil Charm to reduce ice strength by 6 this run?', p))) {
          remove(g, p)
          const key = 'strength:' + t.uid,
            r = g.run!
          r.flags[key] = (r.flags[key] ?? 0) - 6
        }
      },
    },
  },
  gachapon: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to set aside 6 stack cards',
      function* (g, p) {
        yield* g.trash(p)
        const options = g.runner.deck.slice(0, 6)
        for (const t of options) faced(g, t)
        const q = yield* g.pick(
          'runner',
          'Install for 2 credits less',
          options.filter(
            (t) => (program(t) || (is(t, 'resource') && is(t, 'virtual'))) && g.canInstall(t, 2),
          ),
          true,
          p,
          { installDiscount: 2 },
        )
        if (q) {
          options.splice(options.indexOf(q), 1)
          yield* g.install(q, undefined, 2)
        }
        const n = Math.min(3, options.length)
        for (let i = 0; i < n; i++) {
          const q = (yield* g.pick(
            'runner',
            'Shuffle into stack · ' + (n - i) + ' remaining',
            options,
            false,
            p,
          ))!
          options.splice(options.indexOf(q), 1)
          g.move(q, 'deck')
        }
        g.shuffle('runner')
        for (const t of options) remove(g, t)
      },
      (g) => !!g.runner.deck.length,
    ),
  },
  keiko: {
    mod: { mu: () => 2 },
    when: {
      install: (g, p, t) => is(t, 'companion') && g.flags.companion === 1 && alone(g, p),
      spendInstalled: (g, p) => g.flags.spentCompanion === 1 && alone(g, p),
    },
    on: { install: keiko, spendInstalled: keiko },
  },
  boomerang: {
    playWarning: g => ice(g).length ? undefined : 'No ice to choose',
    install: function* (g, p) {
      const q = yield* g.pick('runner', 'Mark ice for Boomerang', ice(g), false, p, { purpose: 'markIce' })
      // Resolving the install ability restricts use even when there was
      // no ice to choose. Turning faceup without installing is different.
      p.marks.chosen = 1
      if (q) p.marks[q.uid] = 1
    },
    abilities: toolBreak(
      'Trash Boomerang to break up to 2 subroutines', 2, 'Trash',
      function* (g, p) {
        yield* g.trash(p)
        ;(g.run!.deferred ??= []).push({ ...p, marks: { returnCopy: 1 } })
      },
      (g, p) => !p.marks.chosen || !!p.marks[g.run!.ice!.uid],
    ),
    when: { runEnd: (g, p) => !!g.run?.successful && !!p.marks.returnCopy },
    on: {
      runEnd: function* (g, p) {
        const q = yield* g.pick(
          'runner',
          'Shuffle a copy of Boomerang into the stack',
          g.runner.discard.filter((t) => t.id === p.id),
          true,
          p,
        )
        if (q) {
          g.move(q, 'deck')
          g.shuffle('runner')
        }
      },
    },
  },
  mu_safecracker: {
    when: {
      success: (g, p) => (at('hq')(g) && money(g, p, true) >= 1) || (at('rd')(g) && money(g, p, true) >= 2),
    },
    on: {
      success: function* (g, p) {
        const n = at('rd')(g) ? 2 : 1
        if (
          money(g, p, true) >= n &&
          (yield* g.yes('runner', 'Pay ' + creditText(n, 'stealth') + ' for an extra access?', p))
        ) {
          yield* pay(g, p, n, true)
          const key = 'bonus:' + g.run!.server
          g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
        }
      },
    },
  },
  prognostic_q_loop: {
    smartStop: runnerTiming.installWindow,

    when: { runStart: (g) => g.flags.runs === 1 && g.runner.deck.length > 0 },
    on: {
      runStart: function* (g, p) {
        if (yield* g.yes('runner', 'Look at the top 2 cards of the stack?', p))
          g.log(
            'Stack · ' +
              g.runner.deck
                .slice(0, 2)
                .map((q) => q.card.title)
                .join(', '),
            'runner',
          )
      },
    },
    abilities: paid(
      'Reveal the top stack card · 1₡',
      function* (g, p) {
        p.marks.used = g.serial
        yield* pay(g, p, 1)
        const q = g.runner.deck[0]
        g.revealCards('runner', [q])
        if (
          (program(q) || is(q, 'hardware')) &&
          g.canInstall(q) &&
          (yield* g.yes('runner', 'Install ' + q.card.title + '?', q))
        )
          yield* g.install(q)
      },
      (g, p) => alone(g, p) && money(g, p) > 0 && !!g.runner.deck.length,
    ),
  },
  aniccam: {
    mod: { mu },
    when: { trash: (g, p, t) => is(t, 'event') && g.flags.trashedEvents === 1 },
    on: { trash: oneCard },
  },
  simulchip: {
    smartStop: (ctx) =>
      runnerTiming.installWindow(ctx, ({ game: g }) =>
        [...g.runner.discard, ...(g.flags.trashedProgram ? [] : g.rig)].filter(
          (p) => p.card.type === 'program',
        ),
      ),

    abilities: paid(
      'Trash to install a program from the heap',
      function* (g, p) {
        if (!g.flags.trashedProgram) {
          const q = yield* g.pick('runner', 'Trash an installed program', g.rig.filter(program), false, p, { purpose: 'trash' })
          if (q) yield* g.trash(q)
        }
        yield* g.trash(p)
        const q = yield* g.pick(
          'runner',
          'Install a program for 3 credits less',
          g.runner.discard.filter((q) => program(q) && g.canInstall(q, 3)),
          false,
          p,
          { installDiscount: 3 },
        )
        if (q) yield* g.install(q, undefined, 3)
      },
      (g) => !!g.flags.trashedProgram || g.rig.some(program),
    ),
  },
  buffer_drive: {
    smartStop: runnerTiming.beforeStackDraw,

    oncePerTrash: true,
    abilities: paid(
      'Remove Buffer Drive to recover a card from the heap',
      function* (g, p) {
        remove(g, p)
        const q = yield* g.pick(
          'runner',
          'Return a card to the top of your stack',
          g.runner.discard,
          false,
          p,
          { purpose: 'recover' },
        )
        if (q) g.move(q, 'deck')
      },
      (g) => !!g.runner.discard.length,
    ),
    when: {
      trash: (g, p, t) =>
        t?.owner === 'runner' && !!t.marks.trashedFromHandOrDeck &&
        t.marks.trashBatch === g.flags.firstStackOrGripTrash,
    },
    on: {
      trash: function* (g, p) {
        const batch = g.flags.firstStackOrGripTrash
        const q = yield* g.pick(
          'runner',
          'Return a trashed card to the bottom of your stack',
          g.runner.discard.filter((c) => c.marks.trashedFromHandOrDeck && c.marks.trashBatch === batch),
          true,
          p,
          { purpose: 'recover' },
        )
        if (q) {
          g.move(q, 'deck')
          g.runner.deck.push(g.runner.deck.shift()!)
        }
      },
    },
  },
  swift: {
    mod: { mu },
    when: { played: (g, p, t) => is(t, 'event') && is(t, 'run') && g.flags.playedRunEvent === 1 },
    on: {
      played: orderAs('fixed', function* (g) {
        g.runner.clicks++
      }),
    },
  },
}
