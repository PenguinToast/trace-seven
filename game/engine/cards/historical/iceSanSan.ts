import { baseDesign } from '../../../reboot.ts'
import { activated, needCards } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { duringRun, registry, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { needIceType, pumpTerms } from '../../breakRequirements.ts'
import { forfeiture } from '../shared/forfeiture.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { describeSub } from '../../encounterSubs.ts'
import * as L from '../../logMessages.ts'
import { joinMessages, labeled, msg } from '../../messages.ts'
import { def } from '../../pieces.ts'
import { needPayment } from '../../requirements.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { addCounters } from '../shared/counters.ts'
import { link, psi } from '../shared/events.ts'
import { click } from '../shared/gateway.ts'
import { iceAt } from '../shared/extras.ts'
import {
  adv, advanceable, advanceToDiscount, alternatives, arrow, breaker, core, customBreak, defenses, eligible, end, gain, net,
  spendOr, tag, trashProgram, when
} from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { traced } from './traced.ts'

export const battyTargets = (g: Game) => iceAt(g, g.run?.server)
  .filter(q => q.rezzed && g.subs(q).length)

export const fireCopied = ask({ mechanic: 'ice', choose: 'fire-copied-subroutine' },
  ({ g, p, t }: CardContext & { t?: Piece }) => {
    // A paid upgrade must retain its own source after it trashes itself.
    // Ordinary copied arrows already record the selected ice in p.
    if (t && (baseDesign(p.id) !== 'marcus_batty' || !battyTargets(g).includes(t)))
      throw Error('Invalid ice for Marcus Batty')
    const ice = t ?? p
    return g.choose('corp', msg('Choose a subroutine to resolve now'),
      g.subs(ice).map((s, i) => ({ value: i, mode: i, ...describeSub(s) })), ice, 'fireSub')
  },
  function*({ g, p, t }, i): Flow {
    const ice = t ?? p
    yield* g.fireSub(ice, g.subs(ice)[i])
  })
// Target restrictions are part of the subroutine. They survive Hush and
// travel with the arrow when another piece of ice gains it.
const copySubtype = (g: Game, p: Piece) =>
  g.legacyChoices ? def(p).copySubtype : registry[g.firingPrint ?? p.id]?.copySubtype
const pickCopied = ask({ mechanic: 'ice', choose: 'copy-other-ice' },
  ({ g, p }: CardContext) => {
    const type = copySubtype(g, p)
    return g.pick('corp', msg('Choose ice'), defenses(g).filter(q =>
      (q !== p || type === 'psi') && q.rezzed && g.subs(q).length && (!type || g.subtype(q, type))), false, p)
  },
  function*({ g }, q): Flow { if (q) yield* fireCopied({ g, p: q }) })
export const copySub = arrow(risk({ copySub: true }, function*(g, p): Flow {
  // A closed set of bioroids with only copy arrows has no possible
  // outcome except to finish the loop. Granted arrows can open an exit.
  if (copySubtype(g, p) === 'bioroid' && defenses(g).every(q =>
    !q.rezzed || !g.subtype(q, 'bioroid') ||
    g.subs(q).every(s => registry[q.id].copySubtype === 'bioroid' && s.effect === copySub))) return
  // The unrestricted space-ice arrow also cannot escape a table of
  // only Wormholes. A single granted non-copy arrow keeps the choice.
  if (g.cardPoolVersion >= 7 && !copySubtype(g, p) && defenses(g).every(q =>
    !q.rezzed || g.subs(q).every(s => baseDesign(q.id) === 'wormhole' && s.effect === copySub))) return
  return yield* pickCopied({ g, p })
}),
  child => child.choice === 'copy-other-ice' || child.choice === 'fire-copied-subroutine' || child.mechanic === 'subroutine')
const spaceIce = advanceToDiscount(3)
const build = ask({ card: 'builder', choose: 'advance-ice' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Place 1 advancement counter'), defenses(g).filter(q => q.server === p.server && advanceable(q)), false, p, { purpose: 'advance' }),
  function*({ g, p }, q): Flow { if (q) g.placeAdvancement(q, 1, p) })
const buildSub: Effect = (g, p) => build({ g, p })
const move = ask({ card: 'builder', choose: 'move-outermost' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Choose a server'), g.servers.map(s => ({ value: s.id, ...labeled(L.server(s)) })), p),
  function*({ g, p }, i): Flow {
    const to = g.servers[i], from = g.servers.find(s => s.ice.includes(p))
    if (!from) return
    from.ice.splice(from.ice.indexOf(p), 1)
    to.ice.push(p)
    p.server = to.id
    g.logBoard({ kind: 'move', uid: p.uid }, L.line('corp', 'ice',
      L.text('{card} moves to {server}', { card: L.card(p), server: L.server(to) }), msg('Outermost')))
  })
function untilSuccess(g: Game, p: Piece) {
  if (duringRun(g)) (g.run!.persistent ??= []).push(p.snapshot({ marks: { atSuccess: 1 } }))
}
function atSuccess(effect: Effect): Definition {
  return { persistent: { on: ['success'] }, when: { success: (_g, p) => !!p.marks.atSuccess }, on: { success: effect } }
}
const tracking = { base: (g: Game, p: Piece) => adv(p, g), success: tag(), consequenceMessage: msg('Give the Runner 1 tag.') }
const nextCount = (g: Game) => defenses(g).filter(q => q.rezzed && g.subtype(q, 'next')).length
const nextTrash = selectCards('next_gold', ({ g, p }: CardContext) => ({
  count: baseDesign(p.id) === 'next_gold' ? nextCount(g) : 0, focus: p, side: 'corp', verb: 'Trash', purpose: 'trash',
  prompt: msg('Trash a program'), pieces: eligible(g, 'program')
}), ({ g }, cards) => g.trashMany(cards, 'corp'))
const crick = ask({ card: 'crick', choose: 'install-from-archives' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Install a card'), g.corp.discard.filter(q => g.canInstall(q)), false, p, { installDiscount: 0 }),
  function*({ g }, q): Flow { if (q) yield* g.install(q) })
const finishTrash = function*({ g, p }: CardContext): Flow { if (p.zone === 'installed') yield* g.trash(p) }
function trap(card: 'lab_dog' | 'its_a_trap', type: string): Effect {
  const done = card === 'lab_dog' ? cardRule('lab_dog', finishTrash, child => child.trash) : cardRule('its_a_trap', finishTrash, child => child.trash)
  const target = ask({ card, choose: 'runner-card' },
    ({ g, p }: CardContext) => g.pick('runner', msg('Trash an installed Runner card'), eligible(g, type), false, p, { purpose: 'trash' }),
    function*(data, q): Flow {
      if (q) return yield* done.resolve(data, data.g.trashMany([q], 'runner'))
      return yield* finishTrash(data)
    })
  return arrow(risk({ trash: true, selfTrash: true }, (g, p) => target({ g, p })), child => !!child.card || child.choice === 'runner-card' || child.trash)
}
const monitor = ask({ card: 'clairvoyant_monitor', choose: 'advance-target' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Place 1 advancement counter'), [...g.installed('corp'), ...g.installed('runner')], false, p, { purpose: 'advance' }),
  function*({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
    g.endRun()
  })
const consoleTarget = ask({ card: 'enforcer_1_0', choose: 'installed-console' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash 1 installed piece of hardware'), eligible(g, 'hardware').filter(q => g.subtype(q, 'console')), false, p, { purpose: 'trash' }),
  function*({ g }, q): Flow { if (q) yield* g.trash(q) })
export const iceSanSan: Record<string, Definition> = {
  wormhole: { ...spaceIce, subs: [copySub] },
  orion: { ...spaceIce, subs: [trashProgram, copySub, end] },
  builder: { subs: [buildSub, buildSub], abilities: click({ effect: msg('Outermost') }, undefined, (g, p) => move({ g, p })) },
  checkpoint: {
    ...atSuccess((g, p) => g.damage(3, 'meat', p)), rez: g => g.badPublicity(1),
    ...traced('checkpoint', {
      base: 5, consequenceMessage: msg('3 meat damage on success'),
      success: function*(g, p) { untilSuccess(g, p) }
    })
  },
  searchlight: { advanceable: true, ...traced('searchlight', tracking, tracking) },
  next_gold: {
    subs: [risk({ damage: 1 }, (g, p) => g.damage(baseDesign(p.id) === 'next_gold' ? nextCount(g) : 0, 'net', p)),
    risk({ trash: true }, (g, p) => nextTrash({ g, p }))]
  },
  bandwidth: {
    ...atSuccess((g, p) => g.removeTags(1, p)), subs: [risk({ tag: true }, (g, p) => {
      untilSuccess(g, p)
      return g.tag(1, false, p)
    })]
  },
  negotiator: { iceBreakCost: 2, subs: [gain(2), trashProgram] },
  turing: { strength: (_g, p) => p.server?.startsWith('remote') ? 3 : 0, noAIBreak: true, subs: [spendOr('turing', 'end', 3)] },
  crick: { strength: (_g, p) => p.server === 'archives' ? 3 : 0, subs: [risk({ installFrom: 'archives', installRequired: true }, (g, p) => crick({ g, p }))] },
  lab_dog: { subs: [trap('lab_dog', 'hardware')] },
  its_a_trap: { when: { expose: (_g, p, t) => p === t }, on: { expose: net(2) }, subs: [trap('its_a_trap', '')] },
  clairvoyant_monitor: {
    psi: {
      match: msg('Run continues'), differ: joinMessages([msg('Place 1 advancement counter'), msg('End the run')]),
      resolve: function*(data, different) { if (different) yield* monitor({ g: data.g, p: data.p }) }
    },
    subs: [arrow(risk({ end: 'conditional' }, psi('clairvoyant_monitor')), child => child.mechanic === 'psi' || child.choice === 'bid' || child.choice === 'advance-target')],
  },
  lockdown: { subs: [function*(g) { g.flags.noRunnerDraw = 1 }] },
  quicksand: { encounter: function*(g, p) { addCounters(g, p, 'power') }, strength: (_g, p) => p.counters.power || 0, subs: [end] },
  enforcer_1_0: {
    ai: { forfeitToRez: true },
    iceBreakCost: -1,
    ...forfeiture('enforcer_1_0', 'forfeit-agenda', 'Forfeit'),
    subs: [trashProgram, core(), risk({ trash: true }, (g, p) => consoleTarget({ g, p })), risk({ trash: true }, g => g.trashMany(eligible(g, 'resource').filter(q => g.subtype(q, 'virtual')), 'corp'))]
  },
}

const disposable = (type: string): Definition => ({
  ...breaker(type, 0, 0, 0, 0), memoryWaived: g => link(g) >= 2,
  strength: g => eligible(g, 'program').filter(q => g.subtype(q, 'icebreaker')).length,
  abilities: customBreak(type, 3, () => undefined, trashSelf.cost, trashSelf.pay),
})
const types = ['barrier', 'code gate', 'sentry'] as const
const chooseIce = ask({ card: 'chameleon', choose: 'ice-type' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Choose ice subtypes'), types.map(t => ({ value: t, mode: t, ...labeled(msg(t)) })), p),
  function*({ p }, i): Flow { p.marks.iceType = i })
const power = termsOffer({ effect: msg('Add 1 power counter'), cost: msg('{0}₡', 2) })
const study = cardRule('study_guide', function*({ g, p }: CardContext): Flow { addCounters(g, p, 'power') },
  (child, { p }) => child.pays('runner', p, 2, 'ability'))
const grip = msg('Trash a card from the grip')
const faust = cardRule('faust', function*({ g, p, boost }: CardContext & { boost: boolean }): Flow {
  if (boost) g.boost(p, 2)
}, child => child.trash)
const faustDiscard = ask({ card: 'faust', choose: 'grip-card' },
  ({ g, p }: CardContext & { boost: boolean }) => g.pick('runner', grip, g.runner.hand, false, p, { purpose: 'trash' }),
  function*(data, q): Flow { if (q && !data.boost) return yield* data.g.trashAsCost(q); if (q) yield* faust.resolve(data, data.g.trashAsCost(q)) })
const discardThree = selectCards('reboot_faust', ({ g, p }: CardContext) => ({
  side: 'runner', prompt: msg('Trash {0} cards from your grip', 3), pieces: g.runner.hand,
  count: 3, focus: p, verb: 'Trash', purpose: 'trash',
}), function* ({ g, p }, cards) {
  return yield* faust.resolve({ g, p, boost: true }, g.trashMany(cards, 'runner', 'cost'))
})
export function faustBreaker(cards: 1 | 3): Definition {
  const cost = cards === 1 ? grip : msg('Trash {0} cards from your grip', cards)
  const terms = { effect: msg('+{0} strength', 2), cost }
  const pump = pumpTerms(terms)
  const need = (g: Game) => needCards(g.runner.hand, msg('Grip')) ?? (g.runner.hand.length < cards ? cost : undefined)
  return {
    ...breaker('all', 0, 0, 0, 0), abilities: alternatives(
      customBreak('all', 1, g => needCards(g.runner.hand, msg('Grip')), grip, (g, p) => faustDiscard({ g, p, boost: false })),
      activated({ kind: 'pump', publicTerms: pump, need },
        (g, p, _s, phase) => phase !== 'encounter-ice' && phase !== 'outside-pump' ? [] : [{
          kind: 'ability', ...termsOffer(terms), dynamic: 'pump',
          exec: () => cards === 1 ? faustDiscard({ g, p, boost: true }) : discardThree({ g, p }),
        }])),
  }
}
export const breakersSanSan: Record<string, Definition> = {
  eater: { breaker: { ...breaker('all', 1, 1, 1, 1).breaker!, onBreak: function*(g) { if (duringRun(g)) g.run!.flags.noAccess = 1 } } },
  spike: disposable('barrier'), shiv: disposable('sentry'), crowbar: disposable('code gate'),
  study_guide: {
    ...breaker('code gate', 1, 1, 0, 0), strength: (_g, p) => p.counters.power || 0,
    abilities: activated({ terms: power.terms, need: (g, p) => needPayment(g, 'runner', 2, 'ability', p) }, (g, p) => [
      { kind: 'ability', ...power, creditCost: 2, exec: () => study.resolve({ g, p }, g.fund('runner', 2, { purpose: 'ability', target: p })) }
    ])
  },
  faust: faustBreaker(1),
  chameleon: {
    ai: { declaredIceTypes: types },
    install: (g, p) => chooseIce({ g, p }), choice: (_g, p) => ({ effect: msg('Choose ice subtypes'), value: msg(types[p.marks.iceType || 0]) }),
    abilities: customBreak((g, p) => needIceType(g, types[p.marks.iceType || 0]), 1, (g, p) => needPayment(g, 'runner', 1, 'ability', p), 1,
      (g, p) => g.fund('runner', 1, { purpose: 'ability', target: p })),
    on: { turnEnd: when(g => g.active === 'runner', (g, p) => g.uninstall(p, 'hand')) }
  },
}
