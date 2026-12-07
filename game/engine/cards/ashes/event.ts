import { after, follow } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { selectCards, trashFromHand } from '../shared/selection.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import { printed } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece, Site } from '../../api.ts'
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
  defineModes,
  remove,
  freeRun,
  runOn,
  runAt,
  setAsideAccess,
} from '../shared/events.ts'

export const eventCards: Record<string, Definition> = {
  isolation: additionalCost('resource', 7, 0),
  always_have_a_backup_plan: {
    choice: (g, p) => {
      if (!p.marks.retry || g.run?.source !== p) return
      const card = g.installed(C).find(t => t.marks['retry:' + p.uid])
      if (card) return { card, effect: msg('Bypass this ice if you encounter it again this run.') }
    },
    play: freeRun,
    when: {
      runEnd: (g, p) => g.run?.source === p && !p.marks.retry && !g.run.successful,
      encounter: (g, p, q) => g.run?.source === p && !!p.marks.retry && !!q?.marks['retry:' + p.uid],
    },
    on: {
      encounter: function* (g, p) {
        bypass(g, p)
      },
      runEnd: function* (g, p) {
        const retry = g.servers.find((s) => s.id === g.run!.server)
        if (!retry) return
        const last = g.installed(C).find(t => t.marks === g.run!.lastEncountered)
        const question = msg('Run {0} again for free?', serverName(retry.label))
        const prompt = last?.rezzed
          ? joinMessages([question, msg('Bypass {0} if you encounter it again.', cardName(last.card.title))], ' ') : question
        return yield* follow(g.yes(R, prompt, p), backupPlanRetryRun, { g, p, last, retry })
      },
    },
  },
  blueberry_diesel: {
    play: function* (g, p) {
      const list = g.runner.deck.slice(0, 2)
      if (list.length) g.log(L.event(L.msg('Top of stack'), L.list(list.map((c) => c.card.title))), R)
      return yield* follow(g.pick(R, msg('Put one on the bottom of the stack?'), list, true, p, {
        purpose: 'discard', verb: 'Move to bottom', fromTop: list, declineLabel: 'Keep on top', hint: msg('Then draw 2 cards.'),
      }), blueberryDraw, { g })
    },
  },
  in_the_groove: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      p.marks.untilEndOfTurn = 1
    },
    when: { install: (_g, _p, t) => t?.owner === R && (t.card.cost ?? 0) > 0 },
    on: {
      install: orderAs('soloChoice', function* (g, p) {
        yield* inTheGrooveModes(g, p, 1)
      }),
    },
  },
  khusyuk: {
    breachPreview: {
      from: 'rd', single: 'rd',
      canAccess: g => !!g.corp.deck.length && g.rig.some(p => (printed(p)?.cost ?? 0) > 0),
    },
    play: runAt('rd'),
    when: { replaceBreach: g => g.run?.server === 'rd' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        const counts = new Map<number, number>()
        for (const t of g.rig) {
          const cost = printed(t)?.cost ?? 0
          if (cost > 0) counts.set(cost, (counts.get(cost) ?? 0) + 1)
        }
        const costs = [...counts].sort(([a], [b]) => a - b).map(([value, matches]) => {
          const count = Math.min(6, matches, g.corp.deck.length)
          return { value, count, ...labeled(joinMessages([msg('{0}₡', value), msg('Set aside {0}', count)])) }
        })
        const prompt = !costs.length
          ? msg('Khusyuk needs an installed card with a printed cost above 0₡. You can’t access any cards.')
          : msg('Match a printed cost in your rig without paying it. {0}', g.run!.flags.onlyAccess
            ? msg('You can set cards aside but not access them.') : msg('Access 1 of the cards set aside.'))
        return yield* follow(g.choose(R, prompt, [...costs, { value: 'unmatched', ...labeled(msg('No match · No access')) }]),
          khusyukAccess, { g, accessCounts: costs.map(c => c.count) })
      },
    },
  },
  spec_work: additionalCost('program', 4, 2),
  direct_access: {
    blanksIdentities: true,
    play: runOn(undefined, {
      after: function* (g, p) {
        return yield* follow(g.yes(R, msg('Shuffle Direct Access into the stack?'), p), directAccessShuffleBack, { g, p })
      },
    }),
  },
  rejig: {
    canPlay: (g) => g.rig.some(hwProg),
    payExtra: function* (g, p) {
      return yield* follow(g.pick(R, msg('Return a card to the grip'), g.rig.filter(hwProg), false, undefined, {
        visibleVerb: 'returnCost',
        hint: msg('Rejig discounts your next install by the printed cost. You can reinstall the same card.'),
      }), rejigReturnCard, { g, p })
    },
    play: function* (g, p) {
      yield* install(g, R, g.runner.hand.filter(hwProg), p.marks.discount, false)
    },
  },
  moshing: {
    canPlay: (g, p) => g.runner.hand.length >= 3 + Number(p.zone === 'hand'),
    payExtra: function* (g, p) {
      yield* trashFromHand(g, p, 3, { hint: msg('Then gain 3₡ and draw 3 cards.') })
    },
    play: function* (g) {
      g.gain(R, 3)
      yield* g.draw(R, 3)
    },
  },
  bravado: {
    playWarning: g => g.servers.some(iced) ? undefined : msg('No server with ice'),
    play: runOn(iced),
    on: {
      runEnd: orderAs('fixed', function* (g) {
        g.gain(R, 6 + Object.keys(g.run!.flags).filter((key) => key.startsWith('passed:')).length)
      }),
    },
  },
  harmony_ar_therapy: {
    play: function* (g, p) {
      return yield* follow(selectCards(g, R, msg('Shuffle up to five different cards into the stack'), g.runner.discard, 5, {
        optional: true, distinctTitles: true, verb: 'Shuffle', purpose: 'recover',
        hint: msg('Choose one copy per title. Remove Harmony AR Therapy from the game afterward.'),
      }), harmonyShuffleBack, { g, p })
    },
  },
}

const backupPlanRetryRun = after('always_have_a_backup_plan', 'retry-run',
  function* ({ g, p, last, retry }: { g: Game; p: Piece; last: Piece | undefined; retry: Site }, answer: boolean): Flow {
    if (answer) {
      p.marks.retry = 1
      if (last) last.marks['retry:' + p.uid] = 1
      return yield* follow(g.makeRun(retry.id, p, { flags: { freeRun: 1 } }), backupPlanClearRetry, { p, last })
    }
  })

const blueberryDraw = after('blueberry_diesel', 'draw',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) bottom(g, q)
    yield* g.draw(R, 2)
  })

const khusyukAccess = after('khusyuk', 'access',
  function* ({ g, accessCounts }: { g: Game; accessCounts: number[] }, selected: number): Flow {
    if (selected < accessCounts.length) yield* setAsideAccess(g, accessCounts[selected])
    else g.log(L.source('Khusyuk', L.msg('No matching cost chosen. No cards accessed.')))
  })

const directAccessShuffleBack = after('direct_access', 'shuffle-back',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.move(p, 'deck')
      g.shuffle(R)
    }
    g.flags.blank = 0
    yield* g.emit('unblanked')
  })

const rejigReturnCard = after('rejig', 'return-card',
  function* ({ g, p }: { g: Game; p: Piece }, answer: Piece | undefined): Flow {
    const q = answer!
    p.marks.discount = q.card.cost ?? 0
    yield* g.uninstall(q, 'hand')
  })

const harmonyShuffleBack = after('harmony_ar_therapy', 'shuffle-back',
  function* ({ g, p }: { g: Game; p: Piece }, targets: Piece[]): Flow {
    for (const q of targets) g.move(q, 'deck')
    g.shuffle(R, { from: 'discard', count: targets.length })
    remove(g, p)
  })

const backupPlanClearRetry = after('always_have_a_backup_plan', 'clear-retry',
  function* ({ p, last }: { p: Piece; last: Piece | undefined }): Flow {
    if (last) delete last.marks['retry:' + p.uid]
  })

const inTheGrooveModes = defineModes('in_the_groove', (g, p) => ({
  'gain-1-credit': { ...labeled(msg('Gain 1₡')), effect: gain(R, 1) },
  'draw-1-card': { ...labeled(msg('Draw 1 card')), effect: draw(R, 1) },
}))
