import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { encounterInstruction } from '../shared/zato.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { boardCosts, preventDamage } from '../../actionTerms.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import { canPayRun, runCosts } from '../../run.ts'
import { encountersThisRun, runLimit, isRunSource } from '../../runLimits.ts'
import { prevented } from '../../pieces.ts'
import { installFee } from '../../installPlan.ts'
import { needAllCentrals, defineRDOrder } from '../shared/events.ts'
import { bypass, replaceBreach } from '../shared/runs.ts'
import {
  at,
  click,
  derez,
  depletePower,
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
  return yield* liberationHardwareMayDrawConfirm({ g, p })
})

const facedownCorpCard = (t: Piece) => !t.rezzed && !t.faceup

const hermes: Effect = orderAs(
  g => g.installed('corp').some(facedownCorpCard) ? undefined : 'noTargets',
  function* (g, p) {
    return yield* hermesTarget({ g, p })
  },
)

const all = (g: Game) => !needAllCentrals(g)
const chestMatches = 2

const spendBadgeCounter = publicQuestion({ card: 'solidarity_badge', choose: 'draw-or-remove-tag' }, {
  offer: ({ g, p }) => {
    const labels = [
      { value: 'decline', ...labeled(msg('Decline')) },
      { value: 'draw', ...labeled(msg('Draw 1')) },
      ...(g.runner.tags ? [{ value: 'untag', ...labeled(msg('Remove 1 tag')) }] : []),
    ]
    return g.choose('runner', msg('Spend 1 power counter?'), labels, p, 'mode')
  },
  resolve: function* ({ g, p }, i): Flow {
    if (i === 0) return
    spendPower(g, p, 1, i === 1 ? { draw: 1 } : 'removeTag')
    if (i === 1) yield* g.draw('runner', 1)
    else yield* g.removeTags(1, p)
  },
})

const scoreJeitinho = publicQuestion({ card: 'jeitinho', choose: 'score-as-agenda' }, {
  offer: ({ g, p }) => g.yes('runner', msg('Score {0} as an assassination agenda?', cardName(p)), p),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) {
      g.move(p, 'scored')
      const entry = g.report({ kind: 'score', side: 'runner', id: p.id, uid: p.uid, points: 0 }, L.line('runner', 'score', L.text('Runner scores {card}', { card: L.card(p) })))
      if (g.runner.scored.filter((t) => is(t, 'assassination') || t.id === 'jeitinho').length >= 3)
        g.finish('runner', 'jeitinho', undefined, { entry })
    }
  },
})

const runHQ = publicQuestion({ card: 'alarm_clock', choose: 'run-hq' }, {
  optionalWhen: g => canPayRun(runCosts(g, 'hq'), g.runner.clicks, () => g.money('runner', 'run')),
  amount: g => g.runFee('hq'),
  offer: ({ g, p }) => g.yes('runner', msg('Run HQ?'), p, 'run'),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) yield* g.makeRun('hq', p)
  },
})

export const hardwareCards: Record<string, Definition> = {
  solidarity_badge: {
    runnerPayoff: { draw: true },
    ai: { clearTag: 'startPower' },
    turnLimits: [turnLimit('Power gain', g => g.flags.runnerTrash)],
    readsStackAtTurnStart: (_g, p) => p.counters.power > 0,
    when: { trash: firstTrash, turnStart: publicCondition((g, p) => own(g) && p.counters.power > 0) },
    on: {
      trash: increment,
      turnStart: spendBadgeCounter,
    },
  },
  capybara: {
    on: {
      bypass: optionalWhen((_g, _p, t) => !!t?.rezzed, function* (g, p, t) {
        return yield* capybaraOnBypassConfirm({ g, p, t })
      }),
    },
  },
  hermes: { mod: { mu }, on: { score: hermes, steal: hermes } },
  airbladex_jsrf_ed: {
    ai: { preventRunNetWithPower: true },
    paidPrevention: true,
    install: place(3),
    when: {
      beforeDamage: (g, p) => !depletePower.need(p) && runCredit(g) && g.flags['damage:net'] > 0,
      beforeEncounter: (g, p) => !depletePower.need(p) && !g.run?.flags.preventEncounter,
    },
    on: {
      beforeDamage: function* (g, p) {
        const limit = Math.min(p.counters.power, g.flags['damage:net'])
        if (!limit) return
        return yield* airbladexJsrfEdOnBeforeDamageChoice({ g, p, limit })
      },
      beforeEncounter: orderAs(g => g.run?.flags.preventEncounter ? 'inert' : undefined, function* (g, p, t) {
        if (g.run?.flags.preventEncounter) return
        return yield* airbladePreventConfirm({ g, p, t: t! })
      }),
    },
  },
  lilypad: {
    runnerPayoff: { draw: true },
    turnLimits: [turnLimit('Draw on program install', g => g.flags['install:program'])],
    mod: { mu: () => 2 },
    when: { install: (g, p, t) => is(t, 'program') && g.flags['install:program'] === 1 },
    on: { install: mayDraw },
  },
  amanuensis: {
    runnerPayoff: { draw: true },
    mod: { mu },
    when: {
      turnEnd: (g) => own(g) && !!g.runner.tags,
      removeTag: (g, p) => !g.flags.corpRemovedTag && !!p.counters.power,
    },
    on: {
      turnEnd: increment,
      removeTag: orderAs('soloChoice', function* (g, p) {
        return yield* amanuensisOnRemoveTagConfirm({ g, p })
      }),
    },
  },
  the_wizards_chest: {
    smartStop: runnerTiming.installWindow,

    abilities: paid(
      {
        cost: trashSelf.cost, cue: 'install', effect: msg('Choose hardware, program or resource'),
        detail: msg('Set aside stack cards faceup until {0} match. You may install 1 of them for free. Shuffle the rest back.', chestMatches),
      },
      function* (g, p) {
        return yield* theWizardsChestRule.resolve({ action: 'trash', g, p }, trashSelf.pay(g, p))
      },
      needAllCentrals,
      'Find card',
    ),
  },
  alarm_clock: {
    ai: { optionalRun: 'hq', optional: { kind: 'bypass', cost: { clicks: 2 } } },
    runLimits: [runLimit('First ice bypass', encountersThisRun, isRunSource)],
    when: { turnStart: own, encounter: (g, p) => isRunSource(g, p) && encountersThisRun(g) === 1 },
    on: {
      turnStart: runHQ,
      encounter: optionalWhen(g => g.runner.clicks >= 2, function* (g, p) {
        return yield* alarmClockOnEncounterConfirm({ g, p })
      }),
    },
  },
  jeitinho: {
    discardTriggers: ['bypass'],
    when: {
      turnEnd: publicCondition((g) => own(g) && all(g)),
      bypass: (g, p) => p.zone === 'discard' && Math.max(g.runner.points, g.corp.points) >= 3,
    },
    on: {
      turnEnd: scoreJeitinho,
      bypass: optionalWhen((g, p) => p.zone === 'discard' && g.runner.clicks > 0 && g.canInstall(p), function* (g, p) {
        return yield* jeitinhoOnBypassConfirm({ g, p })
      }),
    },
  },
  cataloguer: {
    ai: { rdTop: 'order', clickBreach: 'rd' },
    install: place(2),
    abilities: click(
      { effect: msg('Breach R&D'), ...boardCosts.counter(depletePower.amount, 'power'), detail: msg('Trashed after the last power counter') },
      msg('Breach R&D'),
      function* (g, p) {
        return yield* cataloguerRule.resolve({ ability: 'breach', g }, depletePower.pay(g, p, 'breachRD'))
      },
      (g, p) => g.flags['success:rd'] ? depletePower.need(p) : msg('Requires a successful run on R&D this turn.'),
    ),
    when: { replaceBreach: (g, p) => at('rd')(g) && !g.run!.flags.noBreach && !depletePower.need(p) },
    on: {
      replaceBreach: function* (g, p) {
        if (g.run!.flags.noBreach) return
        return yield* cataloguerReorderConfirm({ g, p })
      },
    },
  },
}

const liberationHardwareMayDrawConfirm = ask({ card: 'lilypad', choose: 'draw-on-install' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Draw {0} card?', 1), p),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw('runner', 1)
  })

const hermesTarget = ask({ card: 'hermes', choose: 'unrezzed-card-to-hq' },
  ({ g, p }: CardContext) => g.pick(
    'runner',
    msg('Add an unrezzed card to HQ'),
    g.installed('corp').filter(facedownCorpCard),
    false,
    p,
  ),
  function* ({ g }, q): Flow {
    if (q) return yield* returnHermesHost({ g, q, hosted: g.hosted(q) })
  })

const capybaraOnBypassConfirm = ask({ card: 'capybara', choose: 'remove-to-derez-ice' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => g.yes('runner', msg('Remove {1} from the game to derez {0}?', cardName(t!), cardName(p)), p),
  function* ({ g, p, t }, answer): Flow {
    if (answer) {
      g.run!.flags['bypassedRezzed:' + t!.uid] = 1
      remove(g, p)
      yield* derez(g, t!)
    }
  })

const airbladexJsrfEdOnBeforeDamageChoice = ask({ card: 'airbladex_jsrf_ed', choose: 'prevent-net-damage' },
  ({ g, p, limit }: { g: Game; p: Piece; limit: number }) => g.choose(
    'runner',
    msg('1 power per damage. Spending all {0} trashes this card.', p.counters.power),
    Array.from({ length: limit + 1 }, (_, i) => ({
      value: String(i), mode: i,
      ...(i > 0 && { terms: preventDamage(i, {
        cost: msg('{0} power', i),
        ...(i === p.counters.power && { detail: msg('Trash {0}', cardName(p)) }),
      }) }),
      ...labeled(i ? msg(i === p.counters.power ? 'Prevent {0} [trash]' : 'Prevent {0}', i) : msg('Spend none')),
    })),
    p, 'preventDamage',
  ),
  function* ({ g, p }, i): Flow {
    spendPower(g, p, i)
    g.flags['damage:net'] -= i
    return yield* airbladexJsrfEdRule.resolve({ event: 'beforeDamage', g, p }, i ? g.emit('usedHardware', p) : resolved())
  })

const amanuensisOnRemoveTagConfirm = ask({ card: 'amanuensis', choose: 'spend-power-to-draw' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Remove {0} power counter to draw {1}?', 1, 2), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      spendPower(g, p, 1, { draw: 2 })
      yield* g.draw('runner', 2)
    }
  })

type TheWizardsChestProgress =
  | CardContext & { action: 'trash' }
  | { g: Game; held: Piece[]; q: Piece | undefined; action: 'install' }
const theWizardsChestRule = cardRule('the_wizards_chest', function* (state: TheWizardsChestProgress): Flow {
  switch (state.action) {
    case 'trash': {
      const { g, p } = state
      return yield* theWizardsChestAbilitiesChoice({ g, p })
    }
    case 'install': {
      const { g, held, q } = state
      for (const t of held) if (t !== q) g.move(t, 'deck')
      g.shuffle('runner')
      return
    }
  }
}, child =>
  child.trash ? { action: 'trash' } :
  child.install ? { action: 'install' } :
  false)

const alarmClockOnEncounterConfirm = ask({ card: 'alarm_clock', choose: 'spend-clicks-to-bypass' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Spend 2 clicks to bypass {0}?', cardName(g.run!.ice!)), p, 'optional'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.changeClicks('runner', -2, p, 'included')
      bypass(g, p, L.amount('clicks', L.clicks(2)), { kind: 'clicks', side: 'runner', amount: -2 })
    }
  })

const jeitinhoOnBypassConfirm = ask({ card: 'jeitinho', choose: 'install-from-heap' },
  ({ g, p }: CardContext) => g.yes('runner', {
    prompt: msg('Install {0} from the heap?', cardName(p)),
    yes: msg('Install · 1 click + {0}₡', installFee(g, p)),
    no: msg('Leave in heap'),
  }, p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      g.spendClicks('runner', 1, p)
      yield* g.install(p)
    }
  })

type CataloguerProgress =
  | { g: Game; ability: 'breach' }
  | CardContext & { ability: 'replace-breach' }
  | { g: Game; ability: 'arrange'; ordered: Piece[] }
const cataloguerRule = cardRule('cataloguer', function* (state: CataloguerProgress): Flow {
  switch (state.ability) {
    case 'breach': {
      const { g } = state
      yield* g.breach('rd')
      return
    }
    case 'replace-breach': {
      const { g, p } = state
      const top = g.corp.deck.slice(0, 4)
      g.lookAtTop('corp', top, { side: 'runner', publicCount: true })
      return yield* cataloguerRule.resolve({ ability: 'arrange', ordered: [], g }, cataloguerOrder({ g, top, source: p }))
    }
    case 'arrange': {
      const { g } = state
      const result = state.ordered
      for (const t of result.reverse()) g.move(t, 'deck')
      return
    }
  }
}, { owns: child => child.choice === 'arrange-rd' || child.trash,
    allows: (child, state) =>
  state.ability === 'breach' && (child.trash) ||
  state.ability === 'arrange' && (child.choice === 'arrange-rd') ||
  state.ability === 'replace-breach' && (child.trash) }, undefined, (state, event) => {
  if (state.ability === 'arrange' && event.kind === 'ordered') state.ordered = event.cards
})

const cataloguerOrder = defineRDOrder('cataloguer', 'runner', {
  hint: () => msg('This replaces the breach. You won’t access these cards now.'),
})

type AirbladexJsrfEdProgress =
  | CardContext & { event: 'beforeDamage' }
  | { g: Game; event: 'beforeEncounter' }
const airbladexJsrfEdRule = cardRule('airbladex_jsrf_ed', function* (state: AirbladexJsrfEdProgress): Flow {
  switch (state.event) {
    case 'beforeDamage': {
      const { g, p } = state
      if (!p.counters.power) yield* g.trash(p)
      return
    }
    case 'beforeEncounter': {
      const { g } = state
      g.run!.flags.preventEncounter = 1
      return
    }
  }
}, child =>
  child.event === 'usedHardware' ? { event: 'beforeDamage' } :
  child.trash ? { event: 'beforeEncounter' } :
  false)

const chestTypes = ['hardware', 'program', 'resource'] as const
const theWizardsChestAbilitiesChoice = ask({ card: 'the_wizards_chest', choose: 'card-type' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Choose a card type'),
    chestTypes.map(value => ({ value, ...labeled(msg(value)) })), p),
  function* ({ g, p }, answer): Flow {
    const type = chestTypes[answer]
    const held: Piece[] = []
    let n = 0
    while (n < chestMatches && g.runner.deck.length) {
      const q = g.runner.deck[0]
      faced(g, q)
      held.push(q)
      if (is(q, type)) n++
    }
    return yield* theWizardsChestAbilitiesTarget({ g, p, held, type })
  })

const theWizardsChestAbilitiesTarget = ask({ card: 'the_wizards_chest', choose: 'install-for-free' },
  ({ g, p, held, type }: { g: Game; p: Piece; held: Piece[]; type: string }) => g.pick(
    'runner',
    msg('Install at no cost'),
    held.filter((t) => is(t, type) && g.canInstall(t, Infinity)),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g, held }, q): Flow {
    return yield* theWizardsChestRule.resolve({ action: 'install', g, held, q }, q ? g.install(q, undefined, Infinity) : resolved())
  })

type Hermes = { g: Game; q: Piece; hosted: Piece[] }
const hermesRule = cardRule('hermes', returnHermesHost, child => child.trash)
function* returnHermesHost(data: Hermes): Flow {
  const card = data.hosted.shift()
  if (card) return yield* hermesRule.resolve(data, data.g.trash(card))
  data.g.move(data.q, 'hand')
}

const airbladePreventConfirm = ask({ card: 'airbladex_jsrf_ed', choose: 'prevent-encounter-ability' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('runner', {
    prompt: msg('Prevent the encounter ability on {0}? {1}', cardName(t!), g.run?.encounterInstruction ? encounterInstruction(g.run.encounterInstruction) : msg('This does not break subroutines.')),
    yes: p.counters.power === depletePower.amount ? msg('Spend last power · trash') : msg('Spend 1 power'),
    no: msg('Let it resolve'),
  }, p),
  function* (
    { g, p, t }, accepted,
  ): Flow {
    if (!accepted) return
    prevented(g, p, L.text('Prevented encounter ability on {card}', { card: L.card(t) }), p.owner, 'encounter')
    return yield* airbladexJsrfEdRule.resolve({ event: 'beforeEncounter', g }, depletePower.pay(g, p))
  })

const cataloguerReorderConfirm = ask({ card: 'cataloguer', choose: 'replace-breach-with-rearrangement' },
  ({ g, p }: CardContext) => g.yes('runner', {
    prompt: p.counters.power === depletePower.amount
      ? msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D? Spending the last counter trashes {2}.', depletePower.amount, 4, cardName(p))
      : msg('Spend {0} power counter to reorder the top {1} cards instead of breaching R&D?', depletePower.amount, 4),
    yes: msg('Reorder R&D'),
    no: msg('Keep breach'),
  }, p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted || depletePower.need(p)) return
    replaceBreach(g, p, undefined, L.text('{counter} to reorder {server}', { counter: depletePower.cost, server: L.msg('R&D') }))
    return yield* cataloguerRule.resolve({ ability: 'replace-breach', g, p }, depletePower.pay(g, p))
  })
