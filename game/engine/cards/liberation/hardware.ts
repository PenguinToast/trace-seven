import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { encountersThisRun, runLimit, isRunSource } from '../../runLimits.ts'
import { prevented } from '../../pieces.ts'
import { installFee } from '../../installPlan.ts'
import { arrangeRD } from '../shared/events.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import {
  at,
  click,
  derez,
  expend,
  faced,
  firstTrash,
  increment,
  is,
  mu,
  own,
  paid,
  remove,
  runCredit,
  spendPower,
  place,
} from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const mayDraw: Effect = orderAs('soloChoice', function* (g, p) {
  if (yield* g.yes('runner', msg('Draw {0} card?', 1), p)) yield* g.draw('runner', 1)
})

const facedownCorpCard = (t: Piece) => !t.rezzed && !t.faceup

const hermes: Effect = orderAs(
  g => g.installed('corp').some(facedownCorpCard) ? undefined : 'noTargets',
  function* (g, p) {
    const q = yield* g.pick(
      'runner',
      msg('Add an unrezzed card to HQ'),
      g.installed('corp').filter(facedownCorpCard),
      false,
      p,
    )
    if (q) {
      for (const h of g.hosted(q)) yield* g.trash(h)
      g.move(q, 'hand')
    }
  },
)

const all = (g: Game) => ['hq', 'rd', 'archives'].every((s) => !!g.flags['success:' + s])

export const hardwareCards: Record<string, Definition> = {
  solidarity_badge: {
    turnLimits: [turnLimit('Power gain', g => g.flags.runnerTrash)],
    readsStackAtTurnStart: (_g, p) => p.counters.power > 0,
    when: { trash: firstTrash, turnStart: (g, p) => own(g) && p.counters.power > 0 },
    on: {
      trash: increment,
      turnStart: function* (g, p) {
        const labels = [
          { value: 'decline', ...labeled(msg('Decline')) },
          { value: 'draw', ...labeled(msg('Draw 1')) },
          ...(g.runner.tags ? [{ value: 'untag', ...labeled(msg('Remove 1 tag')) }] : []),
        ]
        const i = yield* g.choose('runner', msg('Spend 1 power counter?'), labels, p, 'mode')
        if (i === 0) return
        spendPower(g, p, 1, i === 1 ? { draw: 1 } : 'removeTag')
        if (i === 1) yield* g.draw('runner', 1)
        else yield* g.removeTags(1, p)
      },
    },
  },
  capybara: {
    on: {
      bypass: optionalWhen((_g, _p, t) => !!t?.rezzed, function* (g, p, t) {
        if (yield* g.yes('runner', msg('Remove Capybara from the game to derez {0}?', cardName(t!.card.title)), p)) {
          g.run!.flags['bypassedRezzed:' + t!.uid] = 1
          remove(g, p)
          yield* derez(g, t!)
        }
      }),
    },
  },
  hermes: { mod: { mu }, on: { score: hermes, steal: hermes } },
  airbladex_jsrf_ed: {
    paidPrevention: true,
    install: place(3),
    when: {
      beforeDamage: (g, p) => !!p.counters.power && runCredit(g) && g.flags['damage:net'] > 0,
      beforeEncounter: (g, p) => !!p.counters.power && !g.run?.flags.preventEncounter,
    },
    on: {
      beforeDamage: function* (g, p) {
        const n = Math.min(p.counters.power, g.flags['damage:net'])
        if (!n) return
        const i = yield* g.choose(
          'runner',
          msg('1 power per damage. Spending all {0} trashes this card.', p.counters.power),
          Array.from({ length: n + 1 }, (_, i) => ({
            value: String(i), mode: i,
            ...labeled(i ? msg(i === p.counters.power ? 'Prevent {0} [trash]' : 'Prevent {0}', i) : msg('Spend none')),
          })),
          p, 'preventDamage',
        )
        g.flags['damage:net'] -= i
        p.counters.power -= i
        if (i) yield* g.emit('usedHardware', p)
        if (!p.counters.power) yield* g.trash(p)
      },
      beforeEncounter: orderAs(g => g.run?.flags.preventEncounter ? 'inert' : undefined, function* (g, p, t) {
        if (
          !g.run?.flags.preventEncounter &&
          (yield* g.yes('runner', {
            prompt: msg('Prevent the encounter ability on {0}? {1}', cardName(t!.card.title), g.run?.encounterInstruction ?? msg('This does not break subroutines.')),
            yes: p.counters.power === 1 ? msg('Spend last power · trash') : msg('Spend 1 power'),
            no: msg('Let it resolve'),
          }, p))
        ) {
          prevented(g, p, L.text('Prevented encounter ability on {card}', { card: L.card(t!.card.title) }), p.owner, 'encounter')
          yield* expend(g, p)
          g.run!.flags.preventEncounter = 1
        }
      }),
    },
  },
  lilypad: {
    turnLimits: [turnLimit('Draw on program install', g => g.flags['install:program'])],
    mod: { mu: () => 2 },
    when: { install: (g, p, t) => is(t, 'program') && g.flags['install:program'] === 1 },
    on: { install: mayDraw },
  },
  amanuensis: {
    mod: { mu },
    when: {
      turnEnd: (g) => own(g) && !!g.runner.tags,
      removeTag: (g, p) => !g.flags.corpRemovedTag && !!p.counters.power,
    },
    on: {
      turnEnd: increment,
      removeTag: orderAs('soloChoice', function* (g, p) {
        if (yield* g.yes('runner', msg('Remove {0} power counter to draw {1}?', 1, 2), p)) {
          spendPower(g, p, 1, { draw: 2 })
          yield* g.draw('runner', 2)
        }
      }),
    },
  },
  the_wizards_chest: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to find and install a card for free',
      function* (g, p) {
        yield* g.trash(p)
        const types = ['hardware', 'program', 'resource']
        const type = types[yield* g.choose('runner', msg('Choose a card type'),
          types.map(value => ({ value, ...labeled(msg(value)) })), p)]
        const held: Piece[] = []
        let n = 0
        while (n < 2 && g.runner.deck.length) {
          const q = g.runner.deck[0]
          faced(g, q)
          held.push(q)
          if (is(q, type)) n++
        }
        const q = yield* g.pick(
          'runner',
          msg('Install at no cost'),
          held.filter((t) => is(t, type) && g.canInstall(t, Infinity)),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (q) yield* g.install(q, undefined, Infinity)
        for (const t of held) if (t !== q) g.move(t, 'deck')
        g.shuffle('runner')
      },
      all,
      'Find card',
    ),
  },
  alarm_clock: {
    runLimits: [runLimit('First ice bypass', encountersThisRun, isRunSource)],
    when: { turnStart: own, encounter: (g, p) => isRunSource(g, p) && encountersThisRun(g) === 1 },
    on: {
      turnStart: optionalWhen(g => g.money('runner') >= g.runFee('hq'), function* (g, p) {
        if (yield* g.yes('runner', msg('Run HQ?'), p)) yield* g.makeRun('hq', p)
      }),
      encounter: optionalWhen(g => g.runner.clicks >= 2, function* (g, p) {
        if (yield* g.yes('runner', msg('Spend 2 clicks to bypass {0}?', cardName(g.run!.ice!.card.title)), p)) {
          g.changeClicks('runner', -2, p, 'included')
          bypass(g, p, L.amount('clicks', L.clicks(2)))
        }
      }),
    },
  },
  jeitinho: {
    discardTriggers: ['bypass'],
    when: {
      turnEnd: (g) => own(g) && all(g),
      bypass: (g, p) => p.zone === 'discard' && Math.max(g.runner.points, g.corp.points) >= 3,
    },
    on: {
      turnEnd: function* (g, p) {
        if (yield* g.yes('runner', msg('Score Jeitinho as an assassination agenda?'), p)) {
          g.move(p, 'scored')
          g.report({ kind: 'score', side: 'runner', id: p.id, uid: p.uid, points: 0 }, L.line('runner', 'score', L.text('Runner scores {card}', { card: L.card('Jeitinho') })))
          if (g.runner.scored.filter((t) => is(t, 'assassination') || t.id === 'jeitinho').length >= 3)
            g.finish('runner', 'jeitinho')
        }
      },
      bypass: optionalWhen((g, p) => p.zone === 'discard' && g.runner.clicks > 0 && g.canInstall(p), function* (g, p) {
        if (yield* g.yes('runner', {
          prompt: msg('Install Jeitinho from the heap?'),
          yes: msg('Install · 1 click + {0}₡', installFee(g, p)),
          no: msg('Leave in heap'),
        }, p)) {
          g.spendClicks('runner', 1, p)
          yield* g.install(p)
        }
      }),
    },
  },
  cataloguer: {
    install: place(2),
    abilities: click(
      'Spend a power counter to breach R&D',
      msg('Breach R&D'),
      function* (g, p) {
        yield* expend(g, p, 'breachRD')
        yield* g.breach('rd')
      },
      (g) => !!g.flags['success:rd'],
      { additionalCost: true },
    ),
    when: { replaceBreach: (g) => at('rd')(g) && !g.run!.flags.noBreach },
    on: {
      replaceBreach: function* (g, p) {
        if (
          g.run!.flags.noBreach ||
          !(yield* g.yes('runner', {
            prompt: p.counters.power === 1
              ? msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D? Spending the last counter trashes {2}.', 1, 4, cardName(p.card.title))
              : msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D?', 1, 4),
            yes: msg('Reorder R&D'),
            no: msg('Keep breach'),
          }, p))
        )
          return
        replaceBreach(g, p, undefined, L.text('{counter} to reorder {server}', { counter: L.counter(1, 'power'), server: L.msg('R&D') }))
        yield* expend(g, p)
        const top = g.corp.deck.slice(0, 4)
        g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(top.map((t) => t.card.title))), 'runner')
        const result = yield* arrangeRD(g, 'runner', top, p, undefined, { hint: msg('This replaces the breach. You won’t access these cards now.') })
        for (const t of result.reverse()) g.move(t, 'deck')
      },
    },
  },
}
