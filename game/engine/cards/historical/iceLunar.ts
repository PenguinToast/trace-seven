import { isTagged, tagCount } from '../../requirements.ts'
import { unusedMemory } from '../../memory.ts'
import { activated, needCounter, needRun } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { duringRun, includesBreakFees, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { breakTargetReason, customBreakFee, needStrength } from '../../breakRequirements.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { namedSub } from '../../encounterSubs.ts'
import { waiveInstallCost } from '../../installPlan.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, type Message } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { redirectRun } from '../../run.ts'
import { addCounters } from '../shared/counters.ts'
import { psi, resolveTrace } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import {
  adv, alternatives, arrow, breaker, customBreak, defenses, eligible, end, eSub, grantSub, installFrom, net,
  spendOr, stealthPump, tag, trashHardware, trashProgram,
} from '../shared/ice.ts'
import { traced } from './traced.ts'

const netLine = (id: string, n: number) => namedSub([id, 'added-damage'], {
  ...labeled(msg('Deal {0} net damage', n)), effect: net(n), native: false, origin: 'run',
})
const komainu = netLine('komainu', 1)
const merlin = netLine('merlin', 2)
const lancelot = namedSub(['lancelot', 'added-trash'], {
  ...labeled(msg('Trash 1 installed program')), effect: trashProgram, native: false, origin: 'run',
})
const grailSubs = { galahad: eSub, merlin, lancelot }
function grail(id: keyof typeof grailSubs): Definition {
  const choices = ({ g, p }: CardContext) => ({
    side: 'corp' as const, prompt: msg('Reveal'), count: 2, optional: true, verb: 'Reveal', focus: p,
    pieces: g.corp.hand.filter(q => q.card.type === 'ice' && q.card.subtypes.includes('grail')),
  })
  const finish = function*({ g, p }: CardContext, selected: Piece[]): Flow {
    if (!selected.length) return
    g.revealCards('corp', selected)
    for (const q of selected) {
      const sub = grailSubs[q.id as keyof typeof grailSubs]
      if (sub) grantSub(g, p, sub)
    }
  }
  const reveal = id === 'galahad' ? selectCards('galahad', choices, finish)
    : id === 'merlin' ? selectCards('merlin', choices, finish)
      : selectCards('lancelot', choices, finish)
  return { encounter: (g, p) => reveal({ g, p }), subs: [grailSubs[id].effect] }
}
const zodiac = (print: string, message: Message, success: Effect) =>
  traced(print, { base: 2, repeatAt: 5, success, consequenceMessage: joinMessages([message, msg('Extra effect at trace strength 5')]) })
const shift = (from: string, to: string): Definition => ({
  advanceable: true,
  replaceSubtype: (g, p, type) => !(adv(p, g) % 2) ? undefined : type === from ? false : type === to ? true : undefined,
})
const runnerTrash = ask({ mechanic: 'ice', choose: 'runner-trashes-installed-card' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash an installed Runner card'), eligible(g, ''), false, p, { purpose: 'trash' }),
  function*({ g }, q): Flow { if (q) return yield* g.trashMany([q], 'runner') })
export const trashOwn = arrow(risk({ trash: true }, (g, p) => runnerTrash({ g, p })),
  child => child.choice === 'runner-trashes-installed-card' || child.trash)
const overload = namedSub(['information_overload', 'tag'], {
  ...labeled(msg('Trash an installed Runner card')), effect: trashOwn, native: false,
})
const wendigo = ask({ card: 'wendigo', choose: 'disable-program' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Cannot use this program during this run.'), eligible(g, 'program'), false, p),
  function*({ g }, q): Flow { if (q && duringRun(g)) g.run!.flags['noUse:' + q.uid] = 1 })
const architect = ask({ card: 'architect', choose: 'install-from-top' },
  ({ g, p }: CardContext) => {
    const fromTop = g.corp.deck.slice(0, 5)
    const installDiscount = waiveInstallCost(g)
    return g.pick('corp', msg('Install a card'), fromTop.filter(q => g.canInstall(q, installDiscount)), true, p, { fromTop, installDiscount })
  }, function*({ g }, q): Flow { if (q) yield* g.install(q, undefined, waiveInstallCost(g)) })
const errand = ask({ card: 'errand_boy', choose: 'draw-or-credit' },
  ({ g, p }: CardContext) => g.choose('corp', cardName(p), [
    { value: 'credit', ...labeled(msg('Gain {0}₡', 1)) },
    { value: 'draw', ...labeled(msg('Draw 1 card')) },
  ], p, 'mode'),
  function*({ g }, draw): Flow { if (draw) yield* g.draw('corp', 1); else g.gain('corp', 1) })
const errandLine: Effect = (g, p) => errand({ g, p })
const powerNet = termsOffer({ effect: msg('Do 1 net damage'), cost: L.counter(1, 'power') })
export const iceLunar: Record<string, Definition> = {
  inazuma: {
    subs: [function*(g) { if (duringRun(g)) g.run!.flags.nextNoBreak = 1 },
    function*(g) { if (duringRun(g)) g.run!.flags.jackUntilEncounter = 1 }]
  },
  komainu: {
    previewSubs: [komainu.effect], subs: [], encounter: function*(g, p) {
      for (let n = g.runner.hand.length; n > 0; n--) grantSub(g, p, komainu)
    }
  },
  susanoo_no_mikoto: {
    subs: [function*(g) {
      if (!duringRun(g) || g.run!.server === 'archives') return
      redirectRun(g, 'archives', 'outside')
      g.run!.flags.jackUntilEncounter = 1
    }]
  },
  guard: { noBypass: true, subs: [end] },
  lotus_field: { cannotLower: true, subs: [end] },
  self_adapting_code_wall: { cannotLower: true, subs: [end] },
  taurus: zodiac('taurus', msg('Trash 1 installed piece of hardware'), trashHardware),
  sagittarius: zodiac('sagittarius', msg('Trash 1 installed program'), trashProgram),
  gemini: zodiac('gemini', msg('Do 1 net damage'), net(1)),
  virgo: zodiac('virgo', msg('Give the Runner 1 tag.'), tag()),
  mother_goddess: {
    replaceSubtype: (g, p, type) =>
      defenses(g).some(q => q !== p && q.rezzed && q.id !== p.id && g.subtype(q, type)) || undefined, subs: [end]
  },
  galahad: grail('galahad'), merlin: grail('merlin'), lancelot: grail('lancelot'),
  information_overload: {
    encounter: resolveTrace({ print: 'information_overload' }, 1),
    traces: { play: { consequenceMessage: msg('Give the Runner 1 tag.'), success: tag() } },
    previewSubs: [trashOwn], printedSubs: () => [], subs: g => Array(tagCount(g)).fill(overload),
  },
  wendigo: { ...shift('code gate', 'barrier'), subs: [(g, p) => wendigo({ g, p })] },
  changeling: { ...shift('barrier', 'sentry'), subs: [end] },
  lycan: { ...shift('sentry', 'code gate'), subs: [trashProgram] },
  architect: { immuneToTrash: true, subs: [risk({ installFrom: 'rd5' }, (g, p) => architect({ g, p })), installFrom(true)] },
  mamba: {
    abilities: activated({ terms: powerNet.terms, need: (g, p) => needRun(g) ?? needCounter(p, 'power') },
      (g, p) => [{
        kind: 'ability', ...powerNet, exec: function*() {
          addCounters(g, p, 'power', -1)
          yield* g.damage(1, 'net', p)
        }
      }]),
    psi: {
      match: msg('Run continues'), differ: msg('+1 power'), resolve: function*({ g, p }, different) {
        if (different) addCounters(g, p, 'power')
      }
    },
    subs: [net(1), arrow(psi('mamba'), child => child.mechanic === 'psi' || child.choice === 'bid')],
  },
  universal_connectivity_fee: {
    subs: [risk({ credit: true }, function*(g, p) {
      const tagged = isTagged(g)
      g.gain('runner', tagged ? -g.runner.credits : -Math.min(g.runner.credits, 1))
      if (tagged && p.zone === 'installed') yield* g.trash(p)
    })]
  },
  errand_boy: { subs: [errandLine, errandLine, errandLine] },
  markus_1_0: { iceBreakCost: -1, subs: [trashOwn, end] },
  troll: {
    subs: [], encounter: resolveTrace({ print: 'troll' }, 2),
    traces: { play: { consequenceMessage: joinMessages([msg('The Runner loses [click].'), msg('End the run')], ' / '), success: spendOr('troll', 'end') } }
  },
}

const unused = (g: Game) => Math.max(0, unusedMemory(g))
const powerBreak = (type: string, amount: number, initial: (g: Game) => number): Definition => ({
  ...breaker(type, 0, 0, 1, 1), counterBreak: { counter: 'power', cost: 1, amount },
  install: function*(g, p) { addCounters(g, p, 'power', initial(g)) },
  abilities: customBreak(type, amount, (_g, p) => needCounter(p, 'power'), L.counter(1, 'power'), function*(g, p) { g.spendBreakCounter(p, 'power') }),
})
const alternate = (type: string, second: string): Definition => ({
  ...breaker(type, 2, 1, 0, 0), strength: unused, alternateBreak: { type: second, cost: 2, enabled: () => true },
  abilities: customBreak(second, 1, (g, p) => needPayment(g, 'runner', 2, 'ability', p), 2, (g, p) => g.fund('runner', 2, { purpose: 'ability', target: p })),
})
const blackatPaid = cardRule('blackat', function*({ g, p, pump }: CardContext & { pump: boolean }): Flow {
  const stealth = !!p.marks.stealthPaid
  if (pump) g.boost(p, stealth ? 2 : 1)
  else yield* g.breakSubs(p, stealth ? 3 : 1)
}, (child, { g, p, pump }) => child.pays('runner', p, pump ? 2 : 1 + customBreakFee(g, p), 'ability'))
function blackatMode(pump: boolean) {
  const cost = (g: Game, p: Piece) => pump ? 2 : 1 + customBreakFee(g, p)
  const terms = (price: number) => ({
    effect: pump ? msg('+{0} strength', 1) : msg('Break {0}', 1), cost: msg('{0}₡', price),
    detail: joinMessages([msg('stealth'), pump ? msg('+{0} strength', 2) : msg('Break up to {0}', 3)])
  })
  return activated({
    publicTerms: (g, p) => terms(cost(g, p)), kind: pump ? 'pump' : 'break',
    need: (g, p, _s, phase) => pump ? needPayment(g, 'runner', 2, 'ability', p)
      : breakTargetReason(g, p, { type: 'barrier' }, phase),
    breakCost: pump ? undefined : (g, p) => needStrength(g, p) ?? needPayment(g, 'runner', cost(g, p), 'ability', p),
  },
    (g, p, _s, phase) => {
      if (pump && phase !== 'encounter-ice' && phase !== 'outside-pump') return []
      const price = cost(g, p)
      return [{
        kind: 'ability', ...termsOffer(terms(price)), creditCost: price,
        ...(pump ? { dynamic: 'pump' as const } : { breakCount: 1, [includesBreakFees]: price > 1 }),
        exec: () => blackatPaid.resolve({ g, p, pump }, g.fund('runner', price, { purpose: 'ability', target: p })),
      }]
    })
}
export const breakersLunar: Record<string, Definition> = {
  overmind: powerBreak('all', 1, unused),
  cerberus_cuj_0_h3: powerBreak('sentry', 2, () => 4),
  cerberus_rex_h2: powerBreak('code gate', 2, () => 4),
  cerberus_lady_h1: powerBreak('barrier', 2, () => 4),
  refractor: { ...breaker('code gate', 1, 1, 0, 0), ...stealthPump('code gate', 3) },
  switchblade: {
    ...breaker('sentry', 0, 0, 0, 0), ...stealthPump('sentry', 7,
      customBreak('sentry', 999, (g, p) => needPayment(g, 'runner', 1, 'stealth', p), L.credits(1, true), { stealth: 1 }))
  },
  blackat: { ...breaker('barrier', 0, 0, 0, 0), tracksStealth: true, stealthCost: true, abilities: alternatives(blackatMode(false), blackatMode(true)) },
  sage: alternate('code gate', 'barrier'),
  adept: alternate('sentry', 'barrier'),
}
