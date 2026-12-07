import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { selectCards, trashFromHand } from '../shared/selection.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import { printed } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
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
        if (yield* g.yes(R, prompt, p)) {
          p.marks.retry = 1
          if (last) last.marks['retry:' + p.uid] = 1
          yield* g.makeRun(retry.id, p, { flags: { freeRun: 1 } })
          if (last) delete last.marks['retry:' + p.uid]
        }
      },
    },
  },
  blueberry_diesel: {
    play: function* (g, p) {
      const list = g.runner.deck.slice(0, 2)
      if (list.length) g.log(L.event(L.msg('Top of stack'), L.list(list.map((c) => c.card.title))), R)
      const q = yield* g.pick(R, msg('Put one on the bottom of the stack?'), list, true, p, {
        purpose: 'discard', verb: 'Move to bottom', fromTop: list, declineLabel: 'Keep on top', hint: msg('Then draw 2 cards.'),
      })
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
      install: orderAs('soloChoice', function* (g, p) {
        yield* modes(g, p, 1, {
          'gain-1-credit': { ...labeled(msg('Gain 1₡')), effect: gain(R, 1) },
          'draw-1-card': { ...labeled(msg('Draw 1 card')), effect: draw(R, 1) },
        })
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
        const selected = yield* g.choose(R, prompt, [...costs, { value: 'unmatched', ...labeled(msg('No match · No access')) }])
        if (costs[selected]) yield* setAsideAccess(g, costs[selected].count)
        else g.log(L.source('Khusyuk', L.msg('No matching cost chosen. No cards accessed.')))
      },
    },
  },
  spec_work: additionalCost('program', 4, 2),
  direct_access: {
    blanksIdentities: true,
    play: runOn(undefined, {
      after: function* (g, p) {
        if (yield* g.yes(R, msg('Shuffle Direct Access into the stack?'), p)) {
          g.move(p, 'deck')
          g.shuffle(R)
        }
        g.flags.blank = 0
        yield* g.emit('unblanked')
      },
    }),
  },
  rejig: {
    canPlay: (g) => g.rig.some(hwProg),
    payExtra: function* (g, p) {
      const q = (yield* g.pick(R, msg('Return a card to the grip'), g.rig.filter(hwProg), false, undefined, {
        visibleVerb: t => msg('Return −{0}₡', t.card.cost ?? 0),
        hint: msg('Rejig discounts your next install by the printed cost. You can reinstall the same card.'),
      }))!
      p.marks.discount = q.card.cost ?? 0
      yield* g.uninstall(q, 'hand')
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
      const targets = yield* selectCards(g, R, msg('Shuffle up to five different cards into the stack'), g.runner.discard, 5, {
        optional: true, distinctTitles: true, verb: 'Shuffle', purpose: 'recover',
        hint: msg('Choose one copy per title. Remove Harmony AR Therapy from the game afterward.'),
      })
      for (const q of targets) g.move(q, 'deck')
      g.shuffle(R, { from: 'discard', count: targets.length })
      remove(g, p)
    },
  },
}
