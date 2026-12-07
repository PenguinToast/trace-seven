import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg, type Message } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { redirectRun } from '../../run.ts'
import { firstInstalledCorpTrash } from '../shared/assets.ts'
import { actionChange } from '../shared/events.ts'
import { all, both, count, gain, iceAt, paid, preventScore } from '../shared/extras.ts'
import { shuffleIntoRD } from '../shared/selection.ts'

function dividends(id: string, n: number, benefit: Message, grant: Effect, hasTarget?: (g: Game) => boolean): Definition {
  // Register each benefit with its printed agenda once at startup.
  const spend = after(id, 'spend-agenda-counter',
    function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
      if (!accepted) return
      p.counters.agenda--
      g.log(L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'agenda') }), L.card(p.card.title)))
      return yield* grant(g, p)
    })
  return {
    score: orderAs((_g, p) => p.marks.excess ? 'fixed' : 'inert', function* (g, p) {
      p.counters.agenda = p.marks.excess * n
    }),
    when: { turnEnd: (g, p) => g.active === 'corp' && p.counters.agenda > 0 },
    on: {
      // Smart timing waits for a possible target. Manual play may still
      // spend the counter. Searching R&D can matter purely for the shuffle.
      turnEnd: optionalWhen(g => !hasTarget || g.manualTiming('corp') || hasTarget(g), function* (g, p) {
        return yield* follow(g.yes('corp', msg('Spend 1 agenda counter to {0}?', benefit), p), spend, { g, p })
      }),
    },
  }
}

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
        if (g.runner.clicks)
          return yield* follow(g.yes('runner', msg('Spend a click to deny the Corp an extra click?'), p),
            denyExtraClick, { g, p })
        actionChange(g, p, 1)
      },
    },
  },
  project_ingatan: dividends('project_ingatan', 1, msg('install a card from Archives for free'), function* (g, p) {
    return yield* follow(g.pick(
      'corp',
      msg('Install from Archives for free'),
      g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
      false,
      p,
      { installDiscount: Infinity },
    ), ingatanInstall, { g })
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
  sericulture_expansion: dividends('sericulture_expansion', 1, msg('place 2 advancement counters'), function* (g, p) {
    return yield* follow(g.pick('corp', msg('Place 2 advancement counters'), all(g), false, p, {
      purpose: 'advance', hint: msg('You can’t score the chosen card this turn.'),
    }), sericultureAdvance, { g, p })
  }, g => all(g).length > 0),
  embedded_reporting: dividends('embedded_reporting', 2, msg('find an operation and put it on top of R&D'), function* (g, p) {
    return yield* follow(g.pick(
      'corp',
      msg('Reveal an operation'),
      g.corp.deck.filter((t) => t.card.type === 'operation'),
      true,
      p,
      { verb: 'Reveal', hint: msg('Shuffle R&D and put the revealed operation on top.'), declineLabel: 'Shuffle only' },
    ), reportingRevealOperation, { g })
  }),
  next_big_thing: {
    stolenActive: true,
    ...both(count(1)),
    abilities: paid(
      'Spend 1 click and 1 agenda counter to draw 4 and shuffle cards into R&D',
      msg('Draw {0}', 4),
      function* (g, p) {
        return yield* follow(g.draw('corp', 4), bigThingShuffleBack, { g, p })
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
  off_the_books: dividends('off_the_books', 1, msg('find a card in R&D and install it for free or add it to HQ'), function* (g, p) {
    return yield* follow(g.pick('corp', msg('Reveal a card from R&D'), g.corp.deck, true, p, {
      verb: 'Reveal', hint: msg('Then you can install it for free or add it to HQ.'), declineLabel: 'Shuffle only',
    }), offTheBooksReveal, { g })
  }),
}

const ingatanInstall = after('project_ingatan', 'install',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.install(t, undefined, Infinity)
  })

const sericultureAdvance = after('sericulture_expansion', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) {
      g.placeAdvancement(t, 2, p)
      preventScore(g, p, t)
    }
  })

const reportingRevealOperation = after('embedded_reporting', 'reveal-operation',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      g.move(t, 'deck')
    }
  })

const bigThingShuffleBack = after('next_big_thing', 'shuffle-back',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* shuffleIntoRD(g, p, 'hand', Infinity, {
      optional: true, hint: msg('You can choose cards you just drew, too.'),
    })
  })

const offTheBooksReveal = after('off_the_books', 'reveal',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      if (g.canInstall(t, Infinity))
        return yield* follow(g.yes('corp', msg('Install for free? If you decline, add it to HQ.'), t),
          offTheBooksInstall, { g, t })
      g.move(t, 'hand')
    }
  })

const denyExtraClick = after('aggressive_trendsetting', 'deny-click',
  function* ({ g, p }: { g: Game; p: Piece }, deny: boolean): Flow {
    if (deny) g.spendClicks('runner', 1, p)
    else actionChange(g, p, 1)
  })

const offTheBooksInstall = after('off_the_books', 'install-or-keep',
  function* ({ g, t }: { g: Game; t: Piece }, install: boolean): Flow {
    if (install) yield* g.install(t, undefined, Infinity)
    else g.move(t, 'hand')
  })
