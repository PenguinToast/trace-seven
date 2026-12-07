import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { labeled, msg, type Message } from '../../messages.ts'
import { conditional, risk } from '../../encounterData.ts'
import { def } from '../../pieces.ts'
import { choosePrints, orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece, Value } from '../../api.ts'
import { actionChange, psi, resolveTrace } from '../shared/events.ts'
import {
  adv,
  bounce,
  chain,
  core,
  counter,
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
  trashNonSpecialist,
} from '../shared/ice.ts'

// A facedown ice could be Rime. Ask only if one more strength can
// change what a public breaker has to pay for this ice.
function strengthMatters(g: Game, ice: Piece) {
  if (g.mod('preventBreak', ice) || !g.subs(ice).length) return false
  return g.rig.some(p => {
    if (!p.faceup) return false
    const b = def(p).breaker
    if (!b || (b.type !== 'all' && !g.subtype(ice, b.type))) return false
    const gap = g.strength(ice) - g.strength(p)
    if (gap < 0) return false
    const value = (v: number | Value) => typeof v === 'number' ? v : v(g, p, ice)
    const step = value(b.pump)
    if (gap && (step <= 0 || gap % step)) return false
    const pumps = gap ? gap / step : 0
    return value(b.breaks) > 0 && !g.run?.flags['noBreak' + p.uid] &&
      g.money('runner', 'ability', p) >= pumps * Math.max(0, value(b.pumpCost)) + Math.max(0, value(b.breakCost))
  })
}

const runnerTypes = [
  { value: 'event', ...labeled(msg('Event')) },
  { value: 'program', ...labeled(msg('Program')) },
  { value: 'hardware', ...labeled(msg('Hardware')) },
  { value: 'resource', ...labeled(msg('Resource')) },
]

const chooseType: Effect = function* (g, p) {
  return yield* follow(g.choose('corp', msg('Choose a Runner card type'), runnerTypes, p), ashesIceChooseTypeAfterChoose, { g, p })
}

const chosen = (g: Game, p: Piece) =>
  runnerTypes[g.run?.boosts['choice:' + p.uid] ?? -1]?.value ?? 'none'

const chosenType = (effect: Message): Definition['choice'] => (g, p) => {
  const value = chosen(g, p)
  if (value !== 'none') return { value: msg(value), effect }
}

const reveal: Effect = function* (g, p) {
  g.revealCards('runner', g.runner.hand)
  const options = g.runner.hand.filter((t) => is(t, chosen(g, p)))
  if (!options.length) return
  return yield* follow(choosePrints('corp', msg('Trash a revealed card'), options, p, 'Decline'), ashesIceRevealAfterChoosePrints, { g, options })
}

const chosenDamage: Effect = risk({ damage: 2 }, function* (g, p) {
  return yield* follow(g.damage(1, 'net', p), ashesIceChosenDamageAfterDamageHit, { g, p })
})

const trace = (base: number, consequence: Message, fx: Effect): Effect =>
  Object.assign(risk(conditional(fx, 'conditional'), function* (g, p) {
    return yield* follow(resolveTrace(g, p, base, consequence), ashesIceTraceAfterResolveTrace, { g, p, fx })
  }), { consequence: fx })

const winchester = [
  { ...labeled(msg('Trace[4]. If successful, trash 1 installed program.')), effect: trace(4, msg('Trash 1 installed program'), trash('program')) },
  { ...labeled(msg('Trace[3]. If successful, trash 1 installed piece of hardware.')), effect: trace(3, msg('Trash 1 installed piece of hardware'), trash('hardware')) },
  { native: false, ...labeled(msg('Trace[3]. If successful, end the run.')), effect: trace(3, msg('End the run'), end) },
]
const winchesterPrinted = winchester.slice(0, 2)

export const iceCards: Record<string, Definition> = {
  hagen: { strength: (g) => -eligible(g, 'icebreaker').length, subs: [trashNonSpecialist, end] },
  saisentan: {
    choice: chosenType(msg('Net damage from these subroutines does 1 more net damage if it trashes this type.')),
    encounter: chooseType,
    subs: [chosenDamage, chosenDamage, chosenDamage],
    when: {
      trash: (g, p, t) =>
        g.run?.ice === p && !!g.run.boosts.addedSub && !!t?.marks.damage && is(t, chosen(g, p)),
    },
    on: {
      trash: function* (g, p) {
        const b = g.run!.boosts
        b.addedSub = 0
        return yield* follow(g.damage(1, 'net', p), saisentanOnTrashAfterDamage, { b })
      },
    },
  },
  congratulations: {
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(gain(1)) },
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', 2)
        g.gain('runner', 1)
      }),
    ],
  },
  loot_box: {
    subs: [
      payEnd(2),
      risk({ selfTrash: true }, function* (g, p) {
        const cards = g.runner.deck.slice(0, 3)
        if (cards.length) {
          g.revealCards('corp', cards)
          return yield* follow(choosePrints('corp', msg('Choose a card for the Runner to take'), cards, p),
            lootBoxChoice, { g, p, cards })
        }
        return yield* emptyLootBox(g, p)
      }),
    ],
  },
  afshar: { maxPrintedBreak: (g, p) => (p.server === 'hq' ? 1 : Infinity), subs: [loss(2), end] },
  sandstone: {
    strength: (g, p) => -(p.counters.virus ?? 0),
    encounter: function* (g, p) {
      counter(p, 'virus', 1)
    },
    subs: [end],
  },
  trebuchet: {
    rez: function* (g) {
      yield* g.badPublicity(1)
    },
    subs: [
      trash(),
      trace(6, msg('Stop the Runner from stealing or trashing Corp cards this run'), lockAccess),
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
        return yield* follow(g.pick(
          'corp',
          msg('Return an Archives card to HQ'),
          g.corp.discard,
          true,
          p,
          { purpose: 'recover' },
        ), drafterSubsAfterPick, { g })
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
    subs: [core(2), chain(trash(), gain(3)), end],
  },
  engram_flush: {
    choice: chosenType(msg('Each grip reveal on this ice lets the Corp trash 1 card of this type.')),
    encounter: chooseType, subs: [reveal, reveal],
  },
  konjin: {
    encounter: function* (g, p) {
      return yield* follow(psi(g, p, { match: msg('Continue this encounter'), differ: msg('Corp may force an encounter with another rezzed ice') }), konjinEncounterAfterPsi, { g, p })
    },
  },
  f2p: {
    iceBreakCost: 2,
    maxBreak: (g, p, b) => (p === b && g.runner.tags > 0 ? 0 : Infinity),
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
        return yield* chargeGoldFarmer({ g, p, remaining: n - paid })
      },
    },
    subs: [payEnd(3), payEnd(3)],
  },
  akhet: {
    advanceable: true,
    strength: (g, p) => (adv(p) >= 3 ? 3 : 0),
    maxPrintedBreak: (g, p) => (adv(p) >= 3 ? 1 : Infinity),
    subs: [
      risk({ credit: true }, function* (g, p) {
        g.gain('corp', 1)
        return yield* follow(g.pick(
          'corp',
          msg('Place 1 advancement counter'),
          [...g.installed('corp'), ...g.installed('runner')],
          false,
          p,
          { purpose: 'advance' },
        ), akhetSubsAfterPick, { g, p })
      }),
      end,
    ],
  },
  colossus: {
    advanceable: true,
    strength: (g, p) => adv(p),
    subs: [
      risk({ tag: true }, function* (g, p) {
        yield* g.tag(adv(p) >= 3 ? 2 : 1)
      }),
      risk({ trash: true }, function* (g, p) {
        return yield* colossusTarget(g, p, 'program', adv(p) >= 3, [])
      }),
    ],
  },
  winchester: {
    previewSubs: winchester.map(s => s.effect),
    subs: (g, p) => p.server === 'hq' ? winchester : winchesterPrinted,
    printedSubs: () => winchesterPrinted,
  },
}

const ashesIceChooseTypeAfterChoose = after('ashes-ice', 'choose-type-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, i: number): Flow {
    g.run!.boosts['choice:' + p.uid] = i
    g.log(L.corp(L.msg('Corp chooses {0}', runnerTypes[i].labelMessage), L.card(p.card.title)))
  })

const ashesIceRevealAfterChoosePrints = after('ashes-ice', 'reveal-after-choose-prints',
  function* ({ g, options }: { g: Game; options: Piece[] }, i: number): Flow {
    const q = options[i]
    if (q) yield* g.trash(q)
  })

const ashesIceChosenDamageAfterDamageHit = after('ashes-ice', 'chosen-damage-after-damage-hit',
  function* ({ g, p }: { g: Game; p: Piece }, hit: Piece[]): Flow {
    if (hit.some((q) => is(q, chosen(g, p)))) yield* g.damage(1, 'net', p)
  })

const ashesIceTraceAfterResolveTrace = after('ashes-ice', 'trace-after-resolve-trace',
  function* ({ g, p, fx }: { g: Game; p: Piece; fx: Effect }, answer: boolean): Flow {
    if (answer) yield* fx(g, p)
  })

const saisentanOnTrashAfterDamage = after('saisentan', 'on-trash-after-damage',
  function* ({ b }: { b: Record<string, number> }): Flow {
    b.addedSub = 1
  })

const drafterSubsAfterPick = after('drafter', 'subs-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) g.move(q, 'hand')
  })

const konjinEncounterAfterPsi = after('konjin', 'encounter-after-psi',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.pick(
        'corp',
        msg('Force an encounter with another rezzed ice'),
        defenses(g).filter((t) => t.rezzed && t !== p),
        true,
        p,
        { verb: 'Encounter', hint: msg('Afterward, if the run continues, the Runner returns to Konjin.') },
      ), konjinEncounterAfterPick, { g })
    }
  })

const akhetSubsAfterPick = after('akhet', 'subs-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const konjinEncounterAfterPick = after('konjin', 'encounter-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) yield* g.encounterIce(q)
  })

function* emptyLootBox(g: Game, p: Piece): Flow {
  g.shuffle('runner')
  yield* g.trash(p)
}

const lootBoxChoice = after('loot_box', 'give-card',
  function* ({ g, p, cards }: { g: Game; p: Piece; cards: Piece[] }, i: number): Flow {
    const q = cards[i]
    g.gain('corp', q.card.cost ?? 0)
    g.move(q, 'hand')
    return yield* emptyLootBox(g, p)
  })

function* chargeGoldFarmer({ g, p, remaining }: { g: Game; p: Piece; remaining: number }): Flow {
  if (remaining > 0) return yield* follow(loss(1)(g, p), goldFarmerLoss, { g, p, remaining: remaining - 1 })
}
const goldFarmerLoss = after('gold_farmer', 'remaining-loss', chargeGoldFarmer)

function* colossusTarget(g: Game, p: Piece, type: 'program' | 'resource', trashResource: boolean, targets: Piece[]): Flow {
  return yield* follow(g.pick('corp', msg('Trash an installed {0}', msg(type)), eligible(g, type), false, p,
    { purpose: 'trash' }), colossusTrash, { g, p, trashResource, targets })
}

const colossusTrash = after('colossus', 'trash-targets',
  function* ({ g, p, trashResource, targets }: { g: Game; p: Piece; trashResource: boolean; targets: Piece[] }, q?: Piece): Flow {
    if (q) targets.push(q)
    if (trashResource) return yield* colossusTarget(g, p, 'resource', false, targets)
    yield* g.trashMany(targets, 'corp')
  })
