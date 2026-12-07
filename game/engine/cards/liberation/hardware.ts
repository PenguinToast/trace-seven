import { after, follow, resolved } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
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
  return yield* follow(g.yes('runner', msg('Draw {0} card?', 1), p), liberationHardwareMayDrawAfterYes, { g })
})

const facedownCorpCard = (t: Piece) => !t.rezzed && !t.faceup

const hermes: Effect = orderAs(
  g => g.installed('corp').some(facedownCorpCard) ? undefined : 'noTargets',
  function* (g, p) {
    return yield* follow(g.pick(
      'runner',
      msg('Add an unrezzed card to HQ'),
      g.installed('corp').filter(facedownCorpCard),
      false,
      p,
    ), hermesAfterPick, { g })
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
        return yield* follow(g.choose('runner', msg('Spend 1 power counter?'), labels, p, 'mode'), solidarityBadgeOnTurnStartAfterChoose, { g, p })
      },
    },
  },
  capybara: {
    on: {
      bypass: optionalWhen((_g, _p, t) => !!t?.rezzed, function* (g, p, t) {
        return yield* follow(g.yes('runner', msg('Remove Capybara from the game to derez {0}?', cardName(t!.card.title)), p), capybaraOnBypassAfterYes, { g, p, t })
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
        return yield* follow(g.choose(
          'runner',
          msg('1 power per damage. Spending all {0} trashes this card.', p.counters.power),
          Array.from({ length: n + 1 }, (_, i) => ({
            value: String(i), mode: i,
            ...labeled(i ? msg(i === p.counters.power ? 'Prevent {0} [trash]' : 'Prevent {0}', i) : msg('Spend none')),
          })),
          p, 'preventDamage',
        ), airbladexJsrfEdOnBeforeDamageAfterChoose, { g, p })
      },
      beforeEncounter: orderAs(g => g.run?.flags.preventEncounter ? 'inert' : undefined, function* (g, p, t) {
        if (g.run?.flags.preventEncounter) return
        return yield* follow(g.yes('runner', {
            prompt: msg('Prevent the encounter ability on {0}? {1}', cardName(t!.card.title), g.run?.encounterInstruction ?? msg('This does not break subroutines.')),
            yes: p.counters.power === 1 ? msg('Spend last power · trash') : msg('Spend 1 power'),
            no: msg('Let it resolve'),
        }, p), airbladePrevent, { g, p, t: t! })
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
        return yield* follow(g.yes('runner', msg('Remove {0} power counter to draw {1}?', 1, 2), p), amanuensisOnRemoveTagAfterYes, { g, p })
      }),
    },
  },
  the_wizards_chest: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      'Trash to find and install a card for free',
      function* (g, p) {
        return yield* follow(g.trash(p), theWizardsChestAbilitiesAfterTrash, { g, p })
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
        return yield* follow(g.yes('runner', msg('Run HQ?'), p), alarmClockOnTurnStartAfterYes, { g, p })
      }),
      encounter: optionalWhen(g => g.runner.clicks >= 2, function* (g, p) {
        return yield* follow(g.yes('runner', msg('Spend 2 clicks to bypass {0}?', cardName(g.run!.ice!.card.title)), p), alarmClockOnEncounterAfterYes, { g, p })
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
        return yield* follow(g.yes('runner', msg('Score Jeitinho as an assassination agenda?'), p), jeitinhoOnTurnEndAfterYes, { g, p })
      },
      bypass: optionalWhen((g, p) => p.zone === 'discard' && g.runner.clicks > 0 && g.canInstall(p), function* (g, p) {
        return yield* follow(g.yes('runner', {
          prompt: msg('Install Jeitinho from the heap?'),
          yes: msg('Install · 1 click + {0}₡', installFee(g, p)),
          no: msg('Leave in heap'),
        }, p), jeitinhoOnBypassAfterYes, { g, p })
      }),
    },
  },
  cataloguer: {
    install: place(2),
    abilities: click(
      'Spend a power counter to breach R&D',
      msg('Breach R&D'),
      function* (g, p) {
        return yield* follow(expend(g, p, 'breachRD'), cataloguerAbilitiesAfterExpend, { g })
      },
      (g) => !!g.flags['success:rd'],
      { additionalCost: true },
    ),
    when: { replaceBreach: (g) => at('rd')(g) && !g.run!.flags.noBreach },
    on: {
      replaceBreach: function* (g, p) {
        if (g.run!.flags.noBreach) return
        return yield* follow(g.yes('runner', {
            prompt: p.counters.power === 1
              ? msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D? Spending the last counter trashes {2}.', 1, 4, cardName(p.card.title))
              : msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D?', 1, 4),
            yes: msg('Reorder R&D'),
            no: msg('Keep breach'),
        }, p), cataloguerReorder, { g, p })
      },
    },
  },
}

const liberationHardwareMayDrawAfterYes = after('liberation-hardware', 'may-draw-after-yes',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.draw('runner', 1)
  })

const hermesAfterPick = after('hermes', 'after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) return yield* returnHermesHost({ g, q, hosted: g.hosted(q) })
  })

const solidarityBadgeOnTurnStartAfterChoose = after('solidarity_badge', 'on-turn-start-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    if (i === 0) return
    spendPower(g, p, 1, i === 1 ? { draw: 1 } : 'removeTag')
    if (i === 1) yield* g.draw('runner', 1)
    else yield* g.removeTags(1, p)
  })

const capybaraOnBypassAfterYes = after('capybara', 'on-bypass-after-yes',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }, answer: boolean): Flow {
    if (answer) {
      g.run!.flags['bypassedRezzed:' + t!.uid] = 1
      remove(g, p)
      yield* derez(g, t!)
    }
  })

const airbladexJsrfEdOnBeforeDamageAfterChoose = after('airbladex_jsrf_ed', 'on-before-damage-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    g.flags['damage:net'] -= i
    p.counters.power -= i
    return yield* follow(i ? g.emit('usedHardware', p) : resolved(), airbladexJsrfEdOnBeforeDamageAfterEmit, { g, p })
  })

const amanuensisOnRemoveTagAfterYes = after('amanuensis', 'on-remove-tag-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      spendPower(g, p, 1, { draw: 2 })
      yield* g.draw('runner', 2)
    }
  })

const theWizardsChestAbilitiesAfterTrash = after('the_wizards_chest', 'abilities-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    const types = ['hardware', 'program', 'resource']
    return yield* follow(g.choose('runner', msg('Choose a card type'),
      types.map(value => ({ value, ...labeled(msg(value)) })), p), theWizardsChestAbilitiesAfterChoose, { g, p, types })
  })

const alarmClockOnTurnStartAfterYes = after('alarm_clock', 'on-turn-start-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) yield* g.makeRun('hq', p)
  })

const alarmClockOnEncounterAfterYes = after('alarm_clock', 'on-encounter-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.changeClicks('runner', -2, p, 'included')
      bypass(g, p, L.amount('clicks', L.clicks(2)))
    }
  })

const jeitinhoOnTurnEndAfterYes = after('jeitinho', 'on-turn-end-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.move(p, 'scored')
      g.report({ kind: 'score', side: 'runner', id: p.id, uid: p.uid, points: 0 }, L.line('runner', 'score', L.text('Runner scores {card}', { card: L.card('Jeitinho') })))
      if (g.runner.scored.filter((t) => is(t, 'assassination') || t.id === 'jeitinho').length >= 3)
        g.finish('runner', 'jeitinho')
    }
  })

const jeitinhoOnBypassAfterYes = after('jeitinho', 'on-bypass-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.spendClicks('runner', 1, p)
      yield* g.install(p)
    }
  })

const cataloguerAbilitiesAfterExpend = after('cataloguer', 'abilities-after-expend',
  function* ({ g }: { g: Game }): Flow {
    yield* g.breach('rd')
  })

const cataloguerOnReplaceBreachAfterExpend = after('cataloguer', 'on-replace-breach-after-expend',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    const top = g.corp.deck.slice(0, 4)
    g.log(L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(top.map((t) => t.card.title))), 'runner')
    return yield* follow(arrangeRD(g, 'runner', top, p, undefined, { hint: msg('This replaces the breach. You won’t access these cards now.') }), cataloguerOnReplaceBreachAfterArrangeRdResult, { g })
  })

const airbladexJsrfEdOnBeforeDamageAfterEmit = after('airbladex_jsrf_ed', 'on-before-damage-after-emit',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    if (!p.counters.power) yield* g.trash(p)
  })

const theWizardsChestAbilitiesAfterChoose = after('the_wizards_chest', 'abilities-after-choose',
  function* ({ g, p, types }: { g: Game; p: Piece; types: string[] }, answer: number): Flow {
    const type = types[answer]
    const held: Piece[] = []
    let n = 0
    while (n < 2 && g.runner.deck.length) {
      const q = g.runner.deck[0]
      faced(g, q)
      held.push(q)
      if (is(q, type)) n++
    }
    return yield* follow(g.pick(
      'runner',
      msg('Install at no cost'),
      held.filter((t) => is(t, type) && g.canInstall(t, Infinity)),
      true,
      p,
      { installDiscount: Infinity },
    ), theWizardsChestAbilitiesAfterPick, { g, held })
  })

const cataloguerOnReplaceBreachAfterArrangeRdResult = after('cataloguer', 'on-replace-breach-after-arrange-rd-result',
  function* ({ g }: { g: Game }, result: Piece[]): Flow {
    for (const t of result.reverse()) g.move(t, 'deck')
  })

const theWizardsChestAbilitiesAfterPick = after('the_wizards_chest', 'abilities-after-pick',
  function* ({ g, held }: { g: Game; held: Piece[] }, q: Piece | undefined): Flow {
    return yield* follow(q ? g.install(q, undefined, Infinity) : resolved(), theWizardsChestAbilitiesAfterInstall, { g, held, q })
  })

const theWizardsChestAbilitiesAfterInstall = after('the_wizards_chest', 'abilities-after-install',
  function* ({ g, held, q }: { g: Game; held: Piece[]; q: Piece | undefined }): Flow {
    for (const t of held) if (t !== q) g.move(t, 'deck')
    g.shuffle('runner')
  })

type Hermes = { g: Game; q: Piece; hosted: Piece[] }
const hermesTrashed = after('hermes', 'trashHosted', returnHermesHost)
function* returnHermesHost(data: Hermes): Flow {
  const card = data.hosted.shift()
  if (card) return yield* follow(data.g.trash(card), hermesTrashed, data)
  data.g.move(data.q, 'hand')
}

const airbladePrevent = after('airbladex_jsrf_ed', 'preventEncounter', function* (
  { g, p, t }: { g: Game; p: Piece; t: Piece }, accepted: boolean,
): Flow {
  if (!accepted) return
  prevented(g, p, L.text('Prevented encounter ability on {card}', { card: L.card(t.card.title) }), p.owner, 'encounter')
  return yield* follow(expend(g, p), airbladeSpent, { g })
})

const airbladeSpent = after('airbladex_jsrf_ed', 'expend', function* ({ g }: { g: Game }): Flow {
  g.run!.flags.preventEncounter = 1
})

const cataloguerReorder = after('cataloguer', 'reorder', function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
  if (!accepted) return
  replaceBreach(g, p, undefined, L.text('{counter} to reorder {server}', { counter: L.counter(1, 'power'), server: L.msg('R&D') }))
  return yield* follow(expend(g, p), cataloguerOnReplaceBreachAfterExpend, { g, p })
})
