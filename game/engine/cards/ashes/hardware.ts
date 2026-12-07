import { cardName, creditMessage, joinMessages, msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { selectCards } from '../shared/selection.ts'
import { runChoice } from '../../persistentChoices.ts'
import { def, prevented, preventRunEnd } from '../../pieces.ts'
import { installFee } from '../../installPlan.ts'
import type { Definition, Effect, Game } from '../../api.ts'
import { abilityMode, optionalWhen, orderAs, registry } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { turnLimit } from '../../turnLimits.ts'
import {
  accessBonus,
  once,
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

// Flip Switch is a paid interrupt. Choosing the copy pays the trash cost.
const switches = (g: Game) =>
  g.activeCards('runner').filter(q => q.id === 'flip_switch' && def(q).on?.beforeTrace)

const keiko: Effect = orderAs('fixed', function* (g, p) {
  g.gain('runner', 1)
  p.marks.used = g.serial
})

const heapSwapDiscount = 3
const devilCharm = { kind: 'weaken', amount: 6, onEncounter: true } as const
const boomerang = { kind: 'break', amount: 2, target: 'marked' } as const

export const hardwareCards: Record<string, Definition> = {
  demolisher: {
    turnLimits: [turnLimit('Trash refund', g => g.flags.runnerTrash)],
    mod: { mu, trashCost: () => -1 },
    when: { trash: firstTrash },
    on: { trash: earn(1) },
  },
  flip_switch: {
    smartStop: ctx => ctx.option.abilityMode === 'remove-tag'
      ? runnerTiming.tagRemoval(ctx)
      : runnerTiming.jackOut(ctx),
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
    when: { beforeTrace: (g, p) => own(g) && !!g.flags.trace && switches(g)[0] === p },
    on: {
      beforeTrace: function* (g, p, t) {
        const copies = switches(g)
        const question = msg('Trash Flip Switch to reduce base trace {0} to 0? The Corp can still boost it.', g.flags.trace)
        const prompt = t ? joinMessages([cardName(t.card.title), question]) : question
        const tool = copies.length > 1
          ? yield* g.pick('runner', prompt, copies, true, p, { purpose: 'trash', verb: 'Trash', declineLabel: 'Keep all' })
          : (yield* g.yes('runner', { prompt, yes: msg('Trash Flip Switch'), no: msg('Keep it') }, p)) ? p : undefined
        if (!tool) return
        yield* g.trash(tool)
        g.flags.trace = 0
        prevented(g, tool, L.text('Base trace reduced to {n}', { n: 0 }))
      },
    },
  },
  lucky_charm: {
    orderText: { wouldEndRun: msg('May remove from the game to continue.') },
    mod: { interceptEndRun: (g) => (g.flags['success:hq'] ? 1 : 0) },
    when: {
      wouldEndRun: (g) => !!g.flags['success:hq'] && !g.run?.flags.runnerEnd && !g.run?.preventEnd,
    },
    on: {
      wouldEndRun: orderAs(g => g.run?.preventEnd ? 'inert' : undefined, function* (g, p, t) {
        if (
          !g.run?.preventEnd &&
          (yield* g.yes('runner', {
            prompt: msg('{0} would end the run. Remove Lucky Charm from the game to stop this effect only?', t ? cardName(t.card.title) : msg('The Corp')),
            yes: msg('Remove · continue'), no: msg('Keep Lucky Charm'),
          }, p))
        ) {
          preventRunEnd(g, p, t)
          remove(g, p)
        }
      }),
    },
  },
  masterwork_v37: {
    turnLimits: [turnLimit('Draw on hardware install', g => g.flags['install:hardware'])],
    mod: { mu },
    when: { install: (g, p, t) => is(t, 'hardware') && g.flags['install:hardware'] === 1 },
    on: {
      install: oneCard,
      runStart: orderAs(g => g.runner.hand.length ? undefined : 'unavailable', function* (g, p) {
        const q = yield* g.pick(
          'runner',
          msg('Install hardware for 1 credit more?'),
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
      turnEnd: optionalWhen(g => g.corp.credits === g.runner.credits, function* (g, p) {
        if (yield* g.yes('runner', msg('Gain 2 credits?'), p))
          g.gain('runner', 2)
      }),
    },
  },
  devil_charm: {
    ai: { discount: devilCharm },
    on: {
      encounter: function* (g, p, t) {
        if (t && (yield* g.yes('runner', msg('Remove Devil Charm to reduce ice strength by 6 this run?'), p))) {
          remove(g, p)
          const key = 'strength:' + t.uid,
            r = g.run!
          r.flags[key] = (r.flags[key] ?? 0) - devilCharm.amount
          runChoice(g, p, { card: t, effect: msg('This ice gets −6 strength for the rest of the run.') })
        }
      },
    },
  },
  gachapon: {
    responseInstall: 'top',
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash Gachapon · Choose which of the top 6 to keep',
      function* (g, p) {
        yield* g.trash(p)
        const options = g.runner.deck.slice(0, 6)
        for (const t of options) faced(g, t)
        const q = yield* g.pick(
          'runner',
          msg('Install one for 2₡ less?'),
          options.filter(
            (t) => (program(t) || (is(t, 'resource') && is(t, 'virtual'))) && g.canInstall(t, 2),
          ),
          true,
          p,
          {
            installDiscount: 2, declineLabel: 'Skip install',
            hint: options.length > 3 ? msg('Next, shuffle 3 back into your stack. Remove any cards left over from the game.') : msg('Any cards left over go back into your stack.'),
          },
        )
        if (q) {
          options.splice(options.indexOf(q), 1)
          yield* g.install(q, undefined, 2)
        }
        const n = Math.min(3, options.length)
        const removed = options.length - n
        const kept = yield* selectCards(g, 'runner', msg('Shuffle {0} back into your stack', n), options, n, {
          focus: p, verb: 'Shuffle', remainder: 'Remove from game',
          hint: !removed ? undefined : removed === 1 ? msg('The other card is removed from the game.')
            : msg('The other {0} cards are removed from the game.', removed),
        })
        for (const t of kept) g.move(t, 'deck')
        g.shuffle('runner')
        for (const t of options) if (!kept.includes(t)) remove(g, t)
      },
      (g) => !!g.runner.deck.length,
      'See top 6',
    ),
  },
  keiko: {
    turnLimits: [turnLimit('Companion credit', g => g.flags.companion)],
    mod: { mu: () => 2 },
    when: {
      install: (g, p, t) => is(t, 'companion') && g.flags.companion === 1 && once(g, p),
      spendInstalled: (g, p) => g.flags.spentCompanion === 1 && once(g, p),
    },
    on: { install: keiko, spendInstalled: keiko },
  },
  boomerang: {
    ai: { discount: boomerang },
    choice: (g, p) => {
      const card = ice(g).find(t => p.marks[t.uid])
      if (!card) return
      if (g.mod('preventBreak', card))
        return { card, effect: msg('Still linked. {0} can’t break this ice while it’s protected from Runner cards.', cardName('Boomerang')) }
      if (g.run?.flags['noBreak' + p.uid] || g.mod('nonBreaker', p))
        return { card, effect: msg('Still linked. {0} can’t break subroutines right now.', cardName('Boomerang')) }
      return { card, effect: msg('Trash to break up to 2 subroutines on this ice.') }
    },
    playWarning: g => ice(g).length ? undefined : msg('No ice to choose'),
    install: orderAs(g => ice(g).length ? 'assignment' : 'fixed', function* (g, p) {
      const q = yield* g.pick('runner', msg('Mark ice for Boomerang'), ice(g), false, p, { purpose: 'markIce' })
      // Resolving the install ability restricts use even when there was
      // no ice to choose. Turning faceup without installing is different.
      p.marks.chosen = 1
      if (q) p.marks[q.uid] = 1
    }),
    abilities: toolBreak(
      'Trash Boomerang to break up to 2 subroutines', boomerang.amount, 'Trash',
      function* (g, p) {
        yield* g.trash(p)
        ;(g.run!.deferred ??= []).push({ ...p, marks: { returnCopy: 1 } })
      },
      (g, p) => !p.marks.chosen || !!p.marks[g.run!.ice!.uid],
    ),
    when: { runEnd: (g, p) => !!g.run?.successful && !!p.marks.returnCopy },
    on: {
      runEnd: orderAs((g, p) => g.runner.discard.some(t => t.id === p.id) ? undefined : 'unavailable', function* (g, p) {
        const q = yield* g.pick(
          'runner',
          msg('Shuffle a copy of Boomerang into the stack'),
          g.runner.discard.filter((t) => t.id === p.id),
          true,
          p,
        )
        if (q) {
          g.move(q, 'deck')
          g.shuffle('runner', { from: 'discard', count: 1 })
        }
      }),
    },
  },
  mu_safecracker: {
    accessBonus: (g, p, { success, server }) => {
      const cost = server === 'hq' ? 1 : 2
      return server === success && money(g, p, true) >= cost ? { cards: 1, cost } : 0
    },
    when: { success: g => at('hq')(g) || at('rd')(g) },
    on: {
      success: optionalWhen((g, p) => money(g, p, true) >= (at('rd')(g) ? 2 : 1), function* (g, p) {
        const n = at('rd')(g) ? 2 : 1
        if (yield* g.yes('runner', msg('Pay {0} for an extra access?', creditMessage(n, 'stealth')), p)) {
          yield* g.fund('runner', n, { purpose: 'stealth', target: p, receipt: 'included' })
          g.log(L.line('runner', 'economy', accessBonus(g, 1, L.credits(n, true)), L.card(p.card.title)))
          const key = 'bonus:' + g.run!.server
          g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
        }
      }),
    },
  },
  prognostic_q_loop: {
    turnLimits: [
      turnLimit('Stack preview', g => g.flags.runs),
      turnLimit('Reveal and install'),
    ],
    responseInstall: 'top',
    smartStop: runnerTiming.installWindow,

    when: { runStart: (g) => g.flags.runs === 1 },
    on: {
      runStart: optionalWhen(g => g.runner.deck.length > 0, function* (g, p) {
        if (yield* g.yes('runner', msg('Privately look at the top 2 cards of your stack?'), p))
          g.report(
            { kind: 'reveal', side: 'runner' },
            L.event(L.msg('Top of stack'), L.list(g.runner.deck.slice(0, 2).map(q => q.card.title))),
            'runner',
          )
      }),
    },
    abilities: paid(
      'Pay 1₡ · Reveal your top card to the Corp. You may install it if it’s a program or hardware.',
      function* (g, p) {
        p.marks.used = g.serial
        yield* pay(g, p, 1)
        const q = g.runner.deck[0]
        g.revealCards('runner', [q])
        if (
          (program(q) || is(q, 'hardware')) &&
          g.canInstall(q) &&
          (yield* g.yes('runner', {
            prompt: msg('Install {0}?', cardName(q.card.title)),
            yes: msg('Install · {0}₡', installFee(g, q)),
            no: msg('Keep on top'),
          }, q))
        )
          yield* g.install(q)
      },
      (g, p) => once(g, p) && money(g, p) > 0 && !!g.runner.deck.length,
      'Reveal 1₡',
    ),
  },
  aniccam: {
    turnLimits: [turnLimit('Draw on event trash', g => g.flags.trashedEvents)],
    mod: { mu },
    when: { trash: (g, p, t) => is(t, 'event') && g.flags.trashedEvents === 1 },
    on: { trash: oneCard },
  },
  simulchip: {
    ai: { heapSwapDiscount },
    responseInstall: g => ({
      targets: [...g.runner.discard, ...(g.flags.trashedProgram ? [] : g.rig)].filter(program),
      costWaived: !!g.flags.trashedProgram,
    }),
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      (g, p) => joinMessages([msg(g.flags.trashedProgram ? 'Trash {0}' : 'Trash {0} and a program', cardName(p.card.title)),
        msg('Install from heap for {0}₡ less', heapSwapDiscount)]),
      function* (g, p) {
        if (!g.flags.trashedProgram) {
          const q = yield* g.pick('runner', msg('Trash a program with Simulchip'), g.rig.filter(program), false, p, {
            purpose: 'trash',
            hint: msg('Then install a program from your heap for 3₡ less. You can pick the one you just trashed.'),
          })
          if (q) yield* g.trash(q)
        }
        yield* g.trash(p)
        const q = yield* g.pick(
          'runner',
          msg('Install from your heap for 3₡ less'),
          g.runner.discard.filter((q) => program(q) && g.canInstall(q, heapSwapDiscount)),
          false,
          p,
          { installDiscount: heapSwapDiscount },
        )
        if (q) yield* g.install(q, undefined, heapSwapDiscount)
      },
      (g) => !!g.flags.trashedProgram || g.rig.some(program),
      'Install',
    ),
  },
  buffer_drive: {
    turnLimits: [turnLimit('Return to stack bottom', g => g.flags.firstStackOrGripTrash)],
    smartStop: runnerTiming.beforeStackDraw,

    oncePerTrash: true,
    abilities: paid(
      'Remove Buffer Drive from the game · Put a heap card on top of your stack',
      function* (g, p) {
        remove(g, p)
        const q = yield* g.pick(
          'runner',
          msg('Return a card to the top of your stack'),
          g.runner.discard,
          false,
          p,
          { purpose: 'recover', verb: 'To top' },
        )
        if (q) g.move(q, 'deck')
      },
      (g) => !!g.runner.discard.length,
      'To stack',
    ),
    when: {
      trash: (g, p, t) =>
        t?.owner === 'runner' && !!t.marks.trashedFromHandOrDeck &&
        t.marks.trashBatch === g.flags.firstStackOrGripTrash,
    },
    on: {
      trash: function* (g, p) {
        const batch = g.flags.firstStackOrGripTrash
        const cards = g.runner.discard.filter(c => c.marks.trashedFromHandOrDeck && c.marks.trashBatch === batch)
        const q = yield* g.pick(
          'runner',
          msg('Move one to the bottom of your stack?'),
          cards,
          true,
          p,
          {
            purpose: 'recover', verb: 'To bottom', declineLabel: 'Leave in heap',
            hint: cards.some(t => registry[t.id].trash) ? msg('Moving it now cancels any unresolved trash ability on that card.') : undefined,
          },
        )
        if (q) {
          g.move(q, 'deck')
          g.runner.deck.push(g.runner.deck.shift()!)
        }
      },
    },
  },
  swift: {
    turnLimits: [turnLimit('Click refund', g => g.flags.playedRunEvent)],
    mod: { mu },
    when: { played: (g, p, t) => is(t, 'event') && is(t, 'run') && g.flags.playedRunEvent === 1 },
    on: {
      played: orderAs('fixed', function* (g, p) {
        g.changeClicks('runner', 1, p)
      }),
    },
  },
}
