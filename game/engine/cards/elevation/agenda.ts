import { spentAgenda } from '../shared/counters.ts'
import { legacyRDSearch, placeOnDeck } from '../shared/deck.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { msg, type Message } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { redirectRun } from '../../run.ts'
import { setCounters } from '../shared/counters.ts'
import { firstInstalledCorpTrash } from '../shared/assets.ts'
import { actionChange } from '../shared/events.ts'
import { all, both, count, gain, iceAt, paid, preventScore, scoreCredits } from '../shared/extras.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { drawCards } from '../shared/abilityRules.ts'

const nextBigDraw = drawCards('corp', 4)
type DividendAgenda = 'project_ingatan' | 'sericulture_expansion' | 'embedded_reporting' | 'off_the_books'
function dividends(id: DividendAgenda, n: number, benefit: Message, grant: Effect, hasTarget?: (g: Game) => boolean): Definition {
  // Register each benefit with its printed agenda once at startup.
  const spendConfirm = publicQuestion({ card: id, choose: 'spend-agenda-counter' }, {
    // Smart timing waits for a possible target. Manual play may still
    // spend the counter. Searching R&D can matter purely for the shuffle.
    optionalWhen: g => !hasTarget || g.manualTiming('corp') || hasTarget(g),
    offer: ({ g, p }) => g.yes('corp', msg('Spend 1 agenda counter to {0}?', benefit), p),
    resolve: function* ({ g, p }, accepted): Flow {
      if (!accepted) return
      p.counters.agenda--
      g.logBoard({ kind: 'counter', uid: p.uid, counter: 'agenda', amount: -1 }, L.corp(L.text('Corp spends {counter}', { counter: L.counter(1, 'agenda') }), L.card(p)))
      spentAgenda(g)
      return yield* grant(g, p)
    },
  })
  return {
    declineRest: { timing: 'turnEnd' },
    overadvanceBenefit: true,
    score: orderAs((_g, p) => p.marks.excess ? 'fixed' : 'inert', function* (g, p) {
      setCounters(g, p, 'agenda', p.marks.excess * n)
    }),
    when: { turnEnd: publicCondition((g, p) => g.active === 'corp' && p.counters.agenda > 0) },
    on: { turnEnd: spendConfirm },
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
          return yield* denyExtraClickConfirm({ g, p })
        actionChange(g, p, 1)
      },
    },
  },
  project_ingatan: dividends('project_ingatan', 1, msg('install a card from Archives for free'), function* (g, p) {
    return yield* ingatanInstallTarget({ g, p })
  }, g => g.corp.discard.some(t => !t.faceup || g.canInstall(t, Infinity))),
  proprionegation: {
    smartStop: ({ game, window }) =>
      (window === 'initiation' && game.run?.server !== 'archives') ||
      window === 'approach-server' ||
      (window === 'encounter-ice' && !!game.run?.flags.forcedDepth),

    score: count(1),
    abilities: paid(
      { effect: msg('Move the run to the outermost position of Archives'), cue: 'move' },
      msg('Move'),
      function* (g) { redirectRun(g, 'archives', 'outside') },
      g => {
        if (!g.run || g.run.flags.offRun) return msg('Only during a run.')
        if (g.run.flags.reachedServer) return msg('The Runner has reached the server.')
        if (g.run.server === 'archives' && g.run.phase === 'approach-ice' && g.run.position === iceAt(g, 'archives').length)
          return msg('Already at the outermost position of Archives.')
      },
    ),
  },
  sericulture_expansion: dividends('sericulture_expansion', 1, msg('place 2 advancement counters'), function* (g, p) {
    return yield* sericultureAdvanceTarget({ g, p })
  }, g => all(g).length > 0),
  embedded_reporting: dividends('embedded_reporting', 2, msg('find an operation and put it on top of R&D'), function* (g, p) {
    return yield* reportingRevealOperationTarget({ g, p })
  }),
  next_big_thing: {
    stolenActive: true,
    ...both(count(1)),
    abilities: paid(
      { ...nextBigDraw.terms, detail: msg('Shuffle any number of cards from HQ into R&D.') },
      msg('Draw {0}', nextBigDraw.amount),
      function* (g, p) {
        return yield* nextBigThingRule.resolve({ g, p }, nextBigDraw.apply(g))
      },
      undefined,
      true,
    ),
  },
  greenmail: {
    scoreEffect: 'corp',
    ...scoreCredits(2),
    on: { forfeit: gain(4) },
    when: { forfeit: (g, p, t) => p === t },
  },
  off_the_books: dividends('off_the_books', 1, msg('find a card in R&D and install it for free or add it to HQ'), function* (g, p) {
    return yield* offTheBooksRevealTarget({ g, p })
  }),
}

const ingatanInstallTarget = ask({ card: 'project_ingatan', choose: 'install-from-archives' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install from Archives for free'),
    g.corp.discard.filter((t) => g.canInstall(t, Infinity)),
    false,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.install(t, undefined, Infinity)
  })

const sericultureAdvanceTarget = ask({ card: 'sericulture_expansion', choose: 'place-advancements' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Place 2 advancement counters'), all(g), false, p, {
    purpose: 'advance', hint: msg('You can’t score the chosen card this turn.'),
  }),
  function* ({ g, p }, t): Flow {
    if (t) {
      g.placeAdvancement(t, 2, p)
      preventScore(g, p, t)
    }
  })

const reportingRevealOperationTarget = ask({ card: 'embedded_reporting', choose: 'operation-for-top-of-rd' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Reveal an operation'),
    g.corp.deck.filter((t) => t.card.type === 'operation'),
    true,
    p,
    { verb: 'Reveal', hint: msg('Shuffle R&D and put the revealed operation on top.'), declineLabel: 'Shuffle only' },
  ),
  function* ({ g }, t): Flow {
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      placeOnDeck(g, t, 'top')
    }
  })

const nextBigThingRule = cardRule('next_big_thing', function* ({ g, p }: CardContext): Flow {
    yield* bigThingRecycle({ g, p })
  }, child => child.draw)

const offTheBooksRevealTarget = ask({ card: 'off_the_books', choose: 'reveal-from-rd' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Reveal a card from R&D'), g.corp.deck, legacyRDSearch(g), p, {
    verb: 'Reveal', hint: msg('Then you can install it for free or add it to HQ.'), declineLabel: 'Shuffle only',
  }),
  function* ({ g }, t): Flow {
    g.shuffle('corp')
    if (t) {
      g.revealCards('corp', [t])
      if (g.canInstall(t, Infinity))
        return yield* offTheBooksInstallConfirm({ g, t })
      g.move(t, 'hand')
    }
  })

const denyExtraClickConfirm = ask({ card: 'aggressive_trendsetting', choose: 'spend-click-to-deny-extra-click' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Spend a click to deny the Corp an extra click?'), p),
  function* ({ g, p }, deny): Flow {
    if (deny) g.spendClicks('runner', 1, p)
    else actionChange(g, p, 1)
  })

const offTheBooksInstallConfirm = ask({ card: 'off_the_books', choose: 'install-or-add-to-hq' },
  ({ g, t }: { g: Game; t: Piece }) => g.yes('corp', msg('Install for free? If you decline, add it to HQ.'), t),
  function* ({ g, t }, install): Flow {
    if (install) yield* g.installRevealed(t, undefined, Infinity)
    else g.move(t, 'hand')
  })

const bigThingRecycle = shuffleIntoRD('next_big_thing', 'hand', () => ({
  count: Infinity, optional: true, hint: msg('You can choose cards you just drew, too.'),
}))
