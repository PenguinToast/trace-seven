import { cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { namedSub } from '../../encounterSubs.ts'
import { addCounters } from '../shared/counters.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, type Message } from '../../messages.ts'
import { risk } from '../../encounterData.ts'
import { breakerValue, interfaceReason } from '../../breakRequirements.ts'
import { quickInterface } from '../../breakers.ts'
import { choosePrints, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, Value } from '../../api.ts'
import { actionChange, psi } from '../shared/events.ts'
import {
  trace,
  arrow,
  adv,
  bounce,
  core,
  defenses,
  eligible,
  end,
  gain,
  installFrom,
  is,
  lockAccess,
  loss,
  oncePass,
  payEnd,
  tag,
  trash,
  trashProgram,
  trashHardware,
  trashNonSpecialist,
} from '../shared/ice.ts'

// A facedown ice could be Rime. Ask only if one more strength can
// change what a public breaker has to pay for this ice.
function strengthMatters(g: Game, ice: Piece) {
  if (g.mod('preventBreak', ice) || !g.subs(ice).length) return false
  return g.rig.some(p => {
    if (!p.faceup) return false
    const b = quickInterface(g, p, ice)
    if (!b?.breaks || interfaceReason(g, p, ice, b)) return false
    const gap = g.strength(ice) - g.strength(p)
    if (gap < 0) return false
    const value = (v: number | Value) => breakerValue(g, p, ice, v)
    const step = value(b.pump)
    if (gap && (step <= 0 || gap % step)) return false
    const pumps = gap ? gap / step : 0
    return !g.run?.flags['noBreak' + p.uid] &&
      g.money('runner', 'ability', p) >= pumps * Math.max(0, value(b.pumpCost)) + Math.max(0, value(b.breakCost))
  })
}

const congratulationsPass = { credits: 1 }
const runnerTypes = [
  { value: 'event', ...labeled(msg('Event')) },
  { value: 'program', ...labeled(msg('Program')) },
  { value: 'hardware', ...labeled(msg('Hardware')) },
  { value: 'resource', ...labeled(msg('Resource')) },
] satisfies { value: 'event' | 'program' | 'hardware' | 'resource'; label: string }[]

const typeOptions = (g: Game) => g.cardPoolVersion < 6 ? runnerTypes : cardTypeOptions
const typeKey = (p: Piece, type: string) => 'cardType:' + p.uid + ':' + type
const chosen = (g: Game, p: Piece) =>
  typeOptions(g).find(({ value }) => g.run?.boosts[typeKey(p, value)])?.value ?? 'none'

function chooseType(card: 'saisentan' | 'engram_flush'): Effect {
  const select = ask({ card, choose: 'runner-card-type' },
    ({ g, p }: CardContext) => g.choose('corp',
      g.cardPoolVersion < 6 ? msg('Choose a Runner card type') : chooseCardType, typeOptions(g), p),
    function* ({ g, p }, i): Flow {
      const options = typeOptions(g), type = options[i]
      const boosts = g.run!.boosts
      for (const { value } of options) delete boosts[typeKey(p, value)]
      boosts[typeKey(p, type.value)] = 1
      g.log(L.corp(L.msg('Corp chooses {0}', type.labelMessage), L.card(p)))
    })
  return function* (g, p) {
    return yield* select({ g, p })
  }
}

const chosenType = (effect: Message): Definition['choice'] => (g, p) => {
  const value = chosen(g, p)
  const runner = runnerTypes.find(o => o.value === value)
  if (runner) return { value: msg(runner.value), effect }
  const type = cardTypeOptions.find(o => o.value === value)
  if (type) return { value: type.labelMessage, effect }
}

const revealedCards = (g: Game, p: Piece) => g.runner.hand.filter(t => is(t, chosen(g, p)))
const reveal: Effect = function* (g, p) {
  g.revealCards('runner', g.runner.hand)
  const options = revealedCards(g, p)
  if (!options.length) return
  return yield* ashesIceRevealCard({ g, p })
}

// These printed abilities retain their own progress while an underlying
// transaction is open. A copied arrow still belongs to its original print.
const tyrRule = cardRule('tyr', function* ({ g }: CardContext & { arrow: 2 }): Flow {
  g.gain('corp', 3)
}, (child, state) =>
  child.firing && trash.during(child, state.p) && { arrow: 2 })

const chosenDamage = arrow(risk({ damage: 2 }, function* (g, p) {
  return yield* saisentanRule.resolve({ damage: [], g, p }, g.damage(1, 'net', p))
}), child => !!child.card)

const winchesterTraces = {
  1: { consequenceMessage: msg('Trash 1 installed program'), success: trashProgram },
  2: { consequenceMessage: msg('Trash 1 installed piece of hardware'), success: trashHardware },
  3: { consequenceMessage: msg('End the run'), success: end },
}
const trebuchetTraces = {
  2: { consequenceMessage: msg('Stop the Runner from stealing or trashing Corp cards this run'), success: lockAccess },
}
const winchester = [
  namedSub(['winchester', 'trash-program'], {
    ...labeled(msg('Trace[4]. If successful, trash 1 installed program.')),
    effect: trace({ print: 'winchester', arrow: 1 }, 4, winchesterTraces[1]),
  }),
  namedSub(['winchester', 'trash-hardware'], {
    ...labeled(msg('Trace[3]. If successful, trash 1 installed piece of hardware.')),
    effect: trace({ print: 'winchester', arrow: 2 }, 3, winchesterTraces[2]),
  }),
  namedSub(['winchester', 'end-run'], {
    native: false, ...labeled(msg('Trace[3]. If successful, end the run.')),
    effect: trace({ print: 'winchester', arrow: 3 }, 3, winchesterTraces[3]),
  }),
]
const winchesterPrinted = winchester.slice(0, 2)

export const iceCards: Record<string, Definition> = {
  hagen: { strength: (g) => -eligible(g, 'icebreaker').length, subs: [trashNonSpecialist, end] },
  saisentan: {
    choice: chosenType(msg('Net damage from these subroutines does 1 more net damage if it trashes this type.')),
    encounter: chooseType('saisentan'),
    subs: [chosenDamage, chosenDamage, chosenDamage],
    nonrecursiveTrigger: 'trash',
    when: {
      trash: (g, p, t) =>
        g.run?.ice === p && g.effectSource === p && !!g.run.boosts.addedSub && !!g.flags.netDamage && !!t?.marks.damage && is(t, chosen(g, p)),
    },
    on: {
      trash: function* (g, p) {
        yield* g.damage(1, 'net', p)
      },
    },
  },
  congratulations: {
    ai: { passIce: congratulationsPass },
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(gain(congratulationsPass.credits)) },
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', 2)
        g.gain('runner', 1)
      }),
    ],
  },
  loot_box: {
    subs: [
      payEnd('loot_box', 1, 2),
      risk({ selfTrash: true }, function* (g, p) {
        const cards = g.runner.deck.slice(0, 3)
        if (cards.length) {
          g.revealCards('corp', cards)
          return yield* lootBoxChoiceCard({ g, p })
        }
        return yield* emptyLootBox(g, p)
      }),
    ],
  },
  afshar: { maxPrintedBreak: { limit: 1, server: 'hq' }, subs: [loss(2), end] },
  sandstone: {
    ai: { virus: { weakensIce: true } },
    strength: (g, p) => -(p.counters.virus ?? 0),
    encounter: function* (g, p) {
      addCounters(g, p, 'virus')
    },
    subs: [end],
  },
  trebuchet: {
    traces: trebuchetTraces,
    rez: function* (g) {
      yield* g.badPublicity(1)
    },
    subs: [
      trash,
      trace({ print: 'trebuchet', arrow: 2 }, 6, trebuchetTraces[2]),
    ],
  },
  rime: {
    rezBluff: { atIce: { from: 'ice', useful: strengthMatters } },
    rezAsNonIce: (g, p) => g.run?.server === p.server,
    mod: { strength: (g, p, t) => (is(t, 'ice') && t?.server === p.server ? 1 : 0) },
    subs: [loss(1)],
  },
  drafter: {
    subs: [
      function* (g, p) {
        return yield* drafterSubsTarget({ g, p })
      },
      installFrom(true, true),
    ],
  },
  tyr: {
    iceBreakCost: -1,
    on: {
      iceBreakClick: orderAs((_g, p, t) => t !== p ? 'inert' : 'fixed', function* (g, p, t) {
        if (t !== p) return
        actionChange(g, p, 1)
      }),
    },
    subs: [
      core(2),
      arrow(risk({ trash: true, credit: true }, function* (g, p) {
        return yield* tyrRule.resolve({ g, p, arrow: 2 }, trash(g, p))
      }), child => !!child.card),
      end,
    ],
  },
  engram_flush: {
    choice: chosenType(msg('Each grip reveal on this ice lets the Corp trash 1 card of this type.')),
    encounter: chooseType('engram_flush'), subs: [reveal, reveal],
  },
  konjin: {
    ai: { psi: 'forceEncounter' },
    psi: { match: msg('Continue this encounter'), differ: msg('Corp may force an encounter with another rezzed ice'), resolve: konjinEncounterAfterPsi },
    encounter: psi('konjin'),
  },
  f2p: {
    iceBreakCost: 2,
    iceBreakRestriction: 'untagged',
    subs: [bounce, tag()],
  },
  gold_farmer: {
    when: { break: (g, p) => p === g.run?.ice },
    on: {
      break: function* (g, p) {
        if (g.run?.ice !== p) return
        const n = g.run.subs.filter((s) => s.broken && s.native).length
        const paid = g.run.boosts['gold:' + p.uid] ?? 0
        g.run.boosts['gold:' + p.uid] = n
        // Each broken printed arrow causes a separate loss and can
        // independently reward a Corp demand for credits.
        for (let i = paid; i < n; i++) g.gain('runner', -Math.min(1, g.runner.credits))
      },
    },
    subs: [payEnd('gold_farmer', 1, 3), payEnd('gold_farmer', 2, 3)],
  },
  akhet: {
    advanceable: true,
    strength: (g, p) => (adv(p, g) >= 3 ? 3 : 0),
    maxPrintedBreak: { limit: 1, advancement: 3 },
    subs: [
      risk({ credit: true }, function* (g, p) {
        g.gain('corp', 1)
        return yield* akhetSubsTarget({ g, p })
      }),
      end,
    ],
  },
  colossus: {
    advanceable: true,
    strength: (g, p) => adv(p, g),
    subs: [
      risk({ tag: true }, function* (g, p) {
        yield* g.tag(adv(p, g) >= 3 ? 2 : 1)
      }),
      risk({ trash: true }, function* (g, p) {
        return yield* colossusTrashTarget({ g, p, remaining: adv(p, g) >= 3 ? ['program', 'resource'] : ['program'], targets: [] })
      }),
    ],
  },
  winchester: {
    traces: winchesterTraces,
    previewSubs: winchester.map(s => s.effect),
    subs: (g, p) => p.server === 'hq' ? winchester : winchesterPrinted,
    printedSubs: () => winchesterPrinted,
  },
}

const ashesIceRevealCard = ask({ card: 'engram_flush', choose: 'revealed-card-to-trash' },
  ({ g, p }: CardContext) => {
    const options = revealedCards(g, p)
    return choosePrints('corp', msg('Trash a revealed card'), options, p, msg('Decline'))
  },
  function* ({ g, p }, i): Flow {
    const options = revealedCards(g, p)
    const q = options[i]
    if (q) yield* g.trash(q)
  })

// Both hits can be interrupted. Once the named card was hit, the bonus
// damage can never qualify for another hit of its own.
type Saisentan = CardContext & ({ damage: Piece[] } | { matched: Piece })
const saisentanRule = cardRule('saisentan', function* (state: Saisentan): Flow {
  if ('matched' in state) return
  const { g, p } = state
  // Gained rows (including copies of this one from TL;DR)
  // already resolve the encounter bonus through the trash event.
  if (p.id !== 'saisentan' || g.run?.boosts.addedSub) return
  const matched = state.damage.find(q => is(q, chosen(g, p)))
  if (matched) return yield* saisentanRule.resolve({ g, p, matched }, g.damage(1, 'net', p))
}, child => child.firing && child.damage, undefined, (state, event) => {
  if (event.kind === 'damage' && 'damage' in state) state.damage = event.cards
})

const drafterSubsTarget = ask({ card: 'drafter', choose: 'archives-card-to-return-to-hq' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Return an Archives card to HQ'),
    g.corp.discard,
    true,
    p,
    { purpose: 'recover' },
  ),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

function* konjinEncounterAfterPsi({ g, p }: CardContext, answer: boolean): Flow {
  if (answer) {
    return yield* konjinEncounterTarget({ g, p })
  }
}

const akhetSubsTarget = ask({ card: 'akhet', choose: 'card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Place 1 advancement counter'),
    [...g.installed('corp'), ...g.installed('runner')],
    false,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const konjinEncounterTarget = ask({ card: 'konjin', choose: 'ice-to-encounter' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Force an encounter with another rezzed ice'),
    defenses(g).filter((t) => t.rezzed && t !== p),
    true,
    p,
    { verb: 'Encounter', hint: msg('Afterward, if the run continues, the Runner returns to {0}.', cardName(p)) },
  ),
  function* ({ g }, q): Flow {
    if (q) yield* g.encounterIce(q)
  })

function* emptyLootBox(g: Game, p: Piece): Flow {
  g.shuffle('runner')
  yield* g.trash(p)
}

const lootBoxChoiceCard = ask({ card: 'loot_box', choose: 'stack-card-for-runner' },
  ({ g, p }: CardContext) => {
    const cards = g.runner.deck.slice(0, 3)
    return choosePrints('corp', msg('Choose a card for the Runner to take'), cards, p)
  },
  function* ({ g, p }, i): Flow {
    const q = g.runner.deck[i]
    g.gain('corp', q.card.cost ?? 0)
    g.move(q, 'hand')
    return yield* emptyLootBox(g, p)
  })

type ColossusTargets = CardContext & { remaining: ('program' | 'resource')[]; targets: Piece[] }
const colossusTrashTarget = ask({ card: 'colossus', choose: 'installed-card-to-trash' },
  ({ g, p, remaining: [type] }: ColossusTargets) =>
    g.pick('corp', msg('Trash an installed {0}', msg(type)), eligible(g, type), false, p, { purpose: 'trash' }),
  function* ({ g, p, remaining, targets }, q?: Piece): Flow {
    if (q) targets.push(q)
    if (remaining.length > 1) return yield* colossusTrashTarget({ g, p, remaining: remaining.slice(1), targets })
    yield* g.trashMany(targets, 'corp')
  })
