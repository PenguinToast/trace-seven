import { gripForInstall } from '../../pieces.ts'
import { viruses } from '../shared/viruses.ts'
import { type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { preventDamage } from '../../actionTerms.ts'
import { activated } from '../../activated.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { addCounters } from '../shared/counters.ts'
import { defineInstall, R } from '../shared/events.ts'
import { click, gain, ice, source } from '../shared/gateway.ts'
import { money, paid, pay, place } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { swapIce } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'

type Target = CardContext & { t: Piece }
const program = (t: Piece) => t.card.type === 'program'
const programs = (g: Game) => g.rig.filter(t => t.faceup && program(t))
const trash = msg('Trash this card')
const swapSecond = ask({ card: 'escher', choose: 'second-ice' },
  ({ g, p, t }: Target) => g.pick(R, msg('Choose another piece of ice'), ice(g).filter(q => q !== t), true, p),
  function* ({ g, p, t }, q): Flow {
    if (q) swapIce(g, t, q, R)
    return yield* swapFirst({ g, p })
  })
const swapFirst = ask({ card: 'escher', choose: 'first-ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g), true, p, { declineLabel: 'Done' }),
  function* ({ g, p }, t): Flow { if (t) return yield* swapSecond({ g, p, t }) })
const removeAdvancement = ask({ card: 'exploratory_romp', choose: 'remove-counters' },
  ({ g, p, t }: Target) => g.choose(R, cardName(p), Array.from({ length: Math.min(3, t.counters.advancement) + 1 },
    (_, value) => ({ value, mode: value, ...labeled(msg('Remove {0}', value)) })), p),
  function* ({ g, p, t }, amount) { addCounters(g, t, 'advancement', -amount, p) })
const romp = ask({ card: 'exploratory_romp', choose: 'advanced-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Advancement counters'), g.installed('corp')
    .filter(t => t.server === g.run!.server && !t.host && t.counters.advancement > 0), true, p),
  function* ({ g, p }, t) { if (t) return yield* removeAdvancement({ g, p, t }) })
const freelance = cardRule('freelance_coding_contract', function* ({ g, p, count }: CardContext & { count: number }) {
  g.gain(R, 2 * count + (p.id === 'reboot_freelance_coding_contract' ? 2 : 0), p)
}, child => child.trash)
const contract = selectCards('freelance_coding_contract', ({ g, p }: CardContext) => ({
  side: R, prompt: msg('Choose programs to trash'), verb: 'Trash',
  pieces: g.runner.hand.filter(program), focus: p, optional: true, count: 5, purpose: 'trash',
}), function* ({ g, p }, cards): Flow {
  return yield* freelance.resolve({ g, p, count: cards.length }, g.trashMany(cards, R))
})
const scavengeCost = ask({ card: 'scavenge', choose: 'installed-program' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose programs to trash'), programs(g), false, p, { purpose: 'trash' }),
  function* ({ g, p }, q) {
    if (!q) return
    p.marks.discount = q.card.cost || 0
    return yield* g.trashAsCost(q)
  })
const scavenge = defineInstall('scavenge', R, ({ g, p }: CardContext) => ({
  cards: g.runner.hand.concat(g.runner.discard).filter(program), discount: p.marks.discount ?? 0, source: p, optional: false,
}))
const levy = cardRule('levy_ar_lab_access', function* ({ g, p }: CardContext) {
  if (p.zone === 'other') g.removeFromGame(p)
}, child => child.draw)

type Monolith = CardContext & { left: number }
const installNext = ask({ card: 'monolith', choose: 'install-program' },
  ({ g, p }: Monolith) => g.pick(R, msg('Choose a card to install'),
    gripForInstall(g).filter(t => program(t) && g.canInstall(t, 4)), true, p, { installDiscount: 4 }),
  function* ({ g, p, left }, t): Flow {
    if (!t) return
    return yield* monolith.resolve({ g, p, left: left - 1 }, g.install(t, undefined, 4))
  })
const monolith = cardRule('monolith', function* (data: Monolith): Flow {
  if (data.left) return yield* installNext(data)
}, child => child.install)
const netOrCore = (g: Game) => g.flags['damage:net'] > 0 ? 'net' : 'core'
const sacrificeProgram = ask({ card: 'monolith', choose: 'prevent-with-program' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose programs to trash'), g.runner.hand.filter(program), false, p, { purpose: 'trash' }),
  function* ({ g }, t) {
    if (t) {
      g.flags['damage:' + netOrCore(g)]--
      return yield* g.trashAsCost(t)
    }
  })
const monolithPrevent = ask({ card: 'monolith', choose: 'prevent-net-or-core' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: cardName(p), yesTerms: preventDamage(1, { cost: msg('Trash 1 program') }) }, p, 'preventDamage'),
  function* (data, yes) { if (yes) return yield* sacrificeProgram(data) })
const filter = ask({ card: 'feedback_filter', choose: 'prevent-net-or-core' },
  ({ g, p }: CardContext) => {
    const net = netOrCore(g) === 'net'
    const max = Math.min(g.flags['damage:' + netOrCore(g)], net ? Math.floor(money(g, p) / 3) : 2)
    return g.choose(R, cardName(p), Array.from({ length: max + 1 }, (_, i) => ({
      value: i, ...labeled(i ? msg('Prevent {0}', i) : msg('Decline')),
      ...(i > 0 && { terms: preventDamage(i, { cost: net ? msg('{0}₡', i * 3) : trash }) }),
    })), p, 'preventDamage')
  }, function* ({ g, p }, n): Flow {
    if (!n) return
    const type = netOrCore(g)
    g.flags['damage:' + type] -= n
    if (type === 'net') return yield* pay(g, p, n * 3)
    return yield* g.trashAsCost(p)
  })
const clone = defineInstall('clone_chip', R, ({ g, p }: CardContext) => ({
  cards: g.runner.discard.filter(program), source: p, optional: false,
}))
const cloneRule = cardRule('clone_chip', clone, child => child.trash)
const oldEvent = ask({ card: 'same_old_thing', choose: 'event' },
  ({ g, p }: CardContext) => g.pick(R, msg('Play an event from the heap'), g.runner.discard.filter(q => q.card.type === 'event' && !g.subtype(q, 'priority') && g.canPlay(q)), false, p),
  function* ({ g }, q) { if (q) return yield* g.play(q) })
const oldRule = cardRule('same_old_thing', oldEvent, child => child.trash)
const oldOffer = abilityDisplay({ effect: msg('Play an event from the heap'), cost: trash }, 2)
const installFunds: Definition['creditFor'] = (_g, _p, purpose, t) => purpose === 'install' && !!t && program(t)

export const creationRunner: Record<string, Definition> = {
  rielle_kit_peddler_transhuman: {
    mod: { 'subtype:code gate': (g, _p, t) => +!!g.run?.flags['type:code gate:' + t?.uid] },
    when: { encounter: g => g.flags.encounters === 1 },
    on: { encounter: function* (g, _p, t) { g.run!.flags['type:code gate:' + t!.uid] = 1 } },
  },
  the_professor_keeper_of_knowledge: {},
  exile_streethawk: { runnerPayoff: { draw: true }, tracksHeapInstall: true,
    when: { install: (_g, _p, t) => !!t?.marks.heapInstall && program(t) },
    on: { install: g => g.draw(R, 1) },
  },
  escher: {
    play: runAt('hq'), when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'hq' },
    on: { replaceBreach: function* (g, p) {
      if (g.run!.flags.noBreach) return
      replaceBreach(g, p)
      if (ice(g).length > 1) return yield* swapFirst({ g, p })
    } },
  },
  exploratory_romp: {
    play: runOn('exploratory_romp'), when: { replaceBreach: source },
    on: { replaceBreach: function* (g, p) {
      if (g.run!.flags.noBreach) return
      replaceBreach(g, p)
      return yield* romp({ g, p })
    } },
  },
  freelance_coding_contract: { runnerPayoff: { credits: true }, play: (g, p) => contract({ g, p }) },
  scavenge: {
    payExtraRestriction: g => programs(g).length ? undefined : msg('Trash 1 installed program'),
    payExtra: (g, p) => scavengeCost({ g, p }), play: (g, p) => scavenge({ g, p }),
  },
  levy_ar_lab_access: { ai: { resetStack: { draw: 5 } }, play: function* (g, p) {
    for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck', R, 'shuffle')
    g.shuffle(R)
    return yield* levy.resolve({ g, p }, g.draw(R, 5))
  } },
  monolith: {
    mod: { mu: () => 3 }, install: (g, p) => installNext({ g, p, left: 3 }),
    paidPrevention: true,
    when: { beforeDamage: g => g.flags['damage:' + netOrCore(g)] > 0 && g.runner.hand.some(program) },
    on: { beforeDamage: (g, p) => monolithPrevent({ g, p }) },
  },
  feedback_filter: {
    paidPrevention: true,
    when: { beforeDamage: (g, p) => g.flags['damage:core'] > 0 || (g.flags['damage:net'] > 0 && money(g, p) >= 3) },
    on: { beforeDamage: (g, p) => filter({ g, p }) },
  },
  clone_chip: {
    abilities: paid({ effect: msg('Install a program from the heap'), cost: trash },
      (g, p) => cloneRule.resolve({ g, p }, g.trashAsCost(p)),
      g => g.runner.discard.some(q => program(q) && g.canInstall(q)) ? undefined : msg('No eligible program')),
  },
  omni_drive: {
    freeHostedMemory: true,
    hosts: { side: R, installed: true, limit: 1, accepts: t => t.type === 'program' && (t.memory || 0) <= 1 },
    programHost: (g, p, t) => program(t) && (t.card.memory || 0) <= 1 && !g.hosted(p).length,
    recurring: 1, creditFor: (_g, p, purpose, t) => purpose === 'ability' && t?.host === p,
  },
  cloak: { recurring: 1, creditFor: (g, _p, purpose, t) =>
    (purpose === 'ability' || purpose === 'stealth') && !!t && g.subtype(t, 'icebreaker') },
  chakana: { ai: { virus: { onSuccess: 'rd' } },
    when: { success: g => g.run!.server === 'rd' }, on: { success: place(1, 'virus') },
    mod: { advancement: (g, p) => +(viruses(g, p) >= 3) } },
  paricia: { recurring: 2, creditFor: (g, _p, purpose, t) => g.paysTrashCost(purpose, t, 'asset') },
  sahasrara: { recurring: 2, creditFor: installFunds },
  professional_contacts: { abilities: click(msg('Gain {0}₡, then draw {1} cards', 1, 1), undefined,
    function* (g, p) { g.gain(R, 1, p); return yield* g.draw(R, 1) }) },
  borrowed_satellite: { mod: { link: () => 1, handSize: () => 1 } },
  ice_analyzer: { creditFor: installFunds, when: { rez: (_g, _p, t) => t?.card.type === 'ice' },
    on: { rez: function* (g, p) { g.store(p, 1) } } },
  dirty_laundry: { play: runOn('dirty_laundry'), when: { runEnd: (g, p) => source(g, p) && g.run!.successful },
    on: { runEnd: gain(5) } },
  same_old_thing: { ai: { heapEvent: { replayClicks: 2 } }, abilities: activated(oldOffer.action, (g, p) => [{
    kind: 'ability', ...oldOffer.offer(g, p), exec: function* () {
      g.spendClicks(R, 2, p)
      return yield* oldRule.resolve({ g, p }, g.trashAsCost(p))
    },
  }]) },
  the_source: { mod: { advancement: () => 1, stealCost: () => 3 },
    on: { score: (g, p) => g.trash(p), steal: (g, p) => g.trash(p) } },
}
