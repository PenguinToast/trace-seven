import * as L from '../../logMessages.ts'
import { msg, type Message } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs, type Definition, type Effect, type Game } from '../../api.ts'
import { redirectRun } from '../../run.ts'
import { firstInstalledCorpTrash } from '../shared/assets.ts'
import { actionChange } from '../shared/events.ts'
import { all, both, count, gain, iceAt, paid, preventScore } from '../shared/extras.ts'
import { shuffleIntoRD } from '../shared/selection.ts'

const dividends = (n: number, benefit: Message, fn: Effect, hasTarget?: (g: Game) => boolean): Definition => ({
  score: orderAs((_g, p) => p.marks.excess ? 'fixed' : 'inert', function* (g, p) {
    p.counters.agenda = p.marks.excess * n
  }),
  when: { turnEnd: (g, p) => g.active === 'corp' && p.counters.agenda > 0 },
  on: {
    // Smart timing waits for a possible target. Manual play may still
    // spend the counter. Searching R&D can matter purely for the shuffle.
    turnEnd: optionalWhen(g => !hasTarget || g.manualTiming('corp') || hasTarget(g), function* (g, p) {
      if (yield* g.yes('corp', msg('Spend 1 agenda counter to {0}?', benefit), p)) {
        p.counters.agenda--
        g.log(L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'agenda') }), L.card(p.card.title)))
        yield* fn(g, p)
      }
    }),
  },
})

export const agendaCards: Record<string, Definition> = {
  aggressive_trendsetting: {
    turnLimits: [turnLimit('Extra click', g => g.flags.firstInstalledCorpTrash, g => g.active === 'runner')],
    scoreEffect: 'corp',
    oncePerTrash: true,
    when: {
      trash: (g, p, t) => g.active === 'runner' && firstInstalledCorpTrash(g, p, t),
    },
    on: {
      trash: function* (g, p) {
        if (g.runner.clicks && (yield* g.yes('runner', msg('Spend a click to deny the Corp an extra click?'), p)))
          g.spendClicks('runner', 1, p)
        else actionChange(g, p, 1)
      },
    },
  },
  project_ingatan: dividends(1, msg('install a card from Archives for free'), function* (g, p) {
    const t = yield* g.pick(
      'corp',
      msg('Install from Archives for free'),
      g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
      false,
      p,
      { installDiscount: Infinity },
    )
    if (t) yield* g.install(t, undefined, Infinity)
  }, g => g.corp.discard.some(t => !t.faceup || g.canInstall(t, Infinity))),
  proprionegation: {
    smartStop: ({ game, window }) =>
      (window === 'initiation' && game.run?.server !== 'archives') ||
      window === 'approach-server' ||
      (window === 'encounter-ice' && !!game.run?.flags.forcedDepth),

    score: count(1),
    abilities: paid(
      'Move the run to Archives',
      msg('Move'),
      function* (g) { redirectRun(g, 'archives', 'outside', L.run(L.text('Run redirected to {server}', { server: L.msg('Archives') }))) },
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
  sericulture_expansion: dividends(1, msg('place 2 advancement counters'), function* (g, p) {
    const t = yield* g.pick('corp', msg('Place 2 advancement counters'), all(g), false, p, {
      purpose: 'advance', hint: msg('You can’t score the chosen card this turn.'),
    })
    if (t) {
      g.placeAdvancement(t, 2, p)
      preventScore(g, p, t)
    }
  }, g => all(g).length > 0),
  embedded_reporting: dividends(2, msg('find an operation and put it on top of R&D'), function* (g, p) {
    const t = yield* g.pick(
      'corp',
      msg('Reveal an operation'),
      g.corp.deck.filter((t) => t.card.type === 'operation'),
      true,
      p,
      { verb: 'Reveal', hint: msg('Shuffle R&D and put the revealed operation on top.'), declineLabel: 'Shuffle only' },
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
      'Spend 1 click and 1 agenda counter to draw 4 and shuffle cards into R&D',
      msg('Draw {0}', 4),
      function* (g, p) {
        yield* g.draw('corp', 4)
        yield* shuffleIntoRD(g, p, 'hand', Infinity, {
          optional: true, hint: msg('You can choose cards you just drew, too.'),
        })
      },
      () => true,
      true,
    ),
  },
  greenmail: {
    scoreEffect: 'corp',
    score: gain(2),
    on: { forfeit: gain(4) },
    when: { forfeit: (g, p, t) => p === t },
  },
  off_the_books: dividends(1, msg('find a card in R&D and install it for free or add it to HQ'), function* (g, p) {
    const t = yield* g.pick('corp', msg('Reveal a card from R&D'), g.corp.deck, true, p, {
      verb: 'Reveal', hint: msg('Then you can install it for free or add it to HQ.'), declineLabel: 'Shuffle only',
    })
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      if (g.canInstall(t, Infinity) && (yield* g.yes('corp', msg('Install for free? If you decline, add it to HQ.'), t)))
        yield* g.install(t, undefined, Infinity)
      else g.move(t, 'hand')
    }
  }),
}
