import { hostedCredits } from '../shared/hostedCredits.ts'
import { gripForInstall, immuneToTrash } from '../../pieces.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { viruses } from '../shared/viruses.ts'
import { access } from './access.ts'
import { terminalRunner } from './terminalRunner.ts'
import { redRunner } from './redRunner.ts'
import { flashpointRunner } from './flashpointRunner.ts'
import { mumbadRunner } from './mumbadRunner.ts'
import { destinyRunner } from './destinyRunner.ts'
import { sansanRunner } from './sansanRunner.ts'
import { orderRunner } from './orderRunner.ts'
import { lunarRunner } from './lunarRunner.ts'
import { honorRunner } from './honorRunner.ts'
import { genesisChoices } from './genesisChoices.ts'
import { creationRunner } from './creationRunner.ts'
import { spinRunner } from './spinRunner.ts'
import { genesisRunner } from './genesisRunner.ts'
import { exposeChoice } from '../shared/expose.ts'
import { duringRun, type CardContext, type Definition, type Effect, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import { boardCosts, gainCredits, preventDamage } from '../../actionTerms.ts'
import { cardName, joinMessages, labeled, msg, opaque } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { encountersThisRun } from '../../runLimits.ts'
import { forfeit } from '../../agenda.ts'
import { canRez, rezFee } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { addCounters } from '../shared/counters.ts'
import { defineInstall, draw, hwProg, link, R, searchAndInstall } from '../shared/events.ts'
import { central, click, gain, gainByClick, ice, load, opMoney, source, takeByClick } from '../shared/gateway.ts'
import { derez, firstHQ, place, turn } from '../shared/rig.ts'
import { bypass, corpLossPreview, grantAccess, replaceBreach, runAt, runEvent, runOn } from '../shared/runs.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { virusWeakener } from '../system_gateway/program.ts'

type Target = CardContext & { t: Piece }
const one = () => 1
const desperadoIncome = { success: 1 }
const two = () => 2
const virus = (g: Game, _p: Piece, t?: Piece) => t?.card.type === 'program' && g.subtype(t, 'virus')
const breakerCredits: NonNullable<Definition['creditFor']> = (g, _p, purpose, t) =>
  purpose === 'ability' && !!t && g.subtype(t, 'icebreaker')
const needHQ = (g: Game) => !g.flags['success:hq'] ? msg('Requires a successful run on HQ this turn.') : undefined

function multiaccessVirus(id: string, server: string): Definition {
  const extra = ask({ card: id, choose: 'extra-accesses' }, ({ g, p }: CardContext) => {
    const offers = Array.from({ length: viruses(g, p) }, (_, i) =>
      ({ value: i, mode: i, ...labeled(msg('Access {0}', opaque('+' + i))) }))
    return g.choose(R, cardName(p), suggestAmount(offers, offers.length - 1), p)
  },
  function* ({ g }, i) { grantAccess(g, i) })
  return {
    when: {
      success: g => g.run!.server === server,
      accessCount: (g, p) => !!g.run!.flags['breaching:' + server] && viruses(g, p) > 1,
    },
    on: { success: place(1, 'virus'), accessCount: function* (g, p) { return yield* extra({ g, p }) } },
  }
}

const secondVirus = ask({ card: 'deja_vu', choose: 'another-virus' },
  ({ g, p, t }: Target) => g.pick(R, msg('Return a card to the grip'), g.runner.discard.filter(q => q !== t && g.subtype(q, 'virus')), true, p),
  function* ({ g, t }, other) {
    g.move(t, 'hand')
    if (other) g.move(other, 'hand')
  })
const recover = ask({ card: 'deja_vu', choose: 'heap-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Return a card to the grip'), g.runner.discard, true, p),
  function* ({ g, p }, t) {
    if (t && g.subtype(t, 'virus')) return yield* secondVirus({ g, p, t })
    if (t) g.move(t, 'hand')
  })

function search(id: string, subtype: 'virus' | 'icebreaker'): Effect {
  const find = stackSearch(id, ask({ card: id, choose: 'search-stack' }, ({ g, p }: CardContext) =>
    g.pick(R, subtype === 'virus' ? msg('Search your stack for a {0}', msg('Virus')) : msg('Reveal an icebreaker from your stack'),
      g.runner.deck.filter(q => q.card.type === 'program' && g.subtype(q, subtype)), true, p),
  function* ({ g, p }, q) {
    if (q) {
      g.revealCards(R, [q], { by: p })
      g.move(q, 'other')
    }
    g.shuffle(R)
    if (q) g.move(q, 'hand')
  }))
  return function* (g, p) { return yield* find({ g, p }) }
}

const modded = defineInstall('modded', R, ({ g, p }: CardContext) => ({
  optional: g.cardPoolVersion < 6,
  cards: gripForInstall(g).filter(hwProg), discount: 3, source: p,
}))
const rabbit = searchAndInstall('rabbit_hole', ({ g, p }: CardContext) => ({
  cards: g.runner.deck.filter(t => t.id === p.id), source: p,
}))
const searchRabbit = ask({ card: 'rabbit_hole', choose: 'search-copy' },
  ({ g, p }: CardContext) => g.yes(R, msg('Search your stack for a {0}', cardName(p)), p),
  function* (data, yes) { if (yes) return yield* rabbit(data) })

const siphon = ask({ card: 'account_siphon', choose: 'replace-breach' },
  ({ g, p }: CardContext) => {
    const max = Math.min(5, g.corp.credits)
    return g.choose(R, cardName(p), [
      { value: 'breach', mode: 'breach', ...labeled(msg('Breach HQ')) },
      ...Array.from({ length: max + 1 }, (_, i) => {
        const label = joinMessages([msg('Gain {0}₡', 2 * i), msg('Take 2 tags')])
        const preview = joinMessages([corpLossPreview(g, i), label])
        return { value: i, mode: i, ...labeled(label), amountOffer: { value: i, preferred: i === max, preview, replaces: true } }
      }).reverse(),
    ], p)
  },
  function* ({ g, p }, i) {
    if (!i) return
    replaceBreach(g, p)
    const amount = Math.min(5, g.corp.credits) + 1 - i
    g.gain('corp', -amount, p)
    g.gain(R, amount * 2, p)
    return yield* g.tag(2, false, p)
  })
const bank = ask({ card: 'bank_job', choose: 'payout' },
  ({ g, p }: CardContext) => {
    const max = p.counters.credit || 0
    const offers = [
      { value: 'breach', mode: 'breach', ...labeled(msg('Breach')) },
      ...Array.from({ length: max + 1 }, (_, i) => ({ value: i, mode: i, ...labeled(msg('Take {0}₡', i)) })),
    ]
    return g.choose(R, cardName(p), suggestAmount(offers, max), p)
  },
  function* ({ g, p }, i) {
    if (!i) return
    replaceBreach(g, p)
    return yield* hostedCredits(g, p, { kind: 'installment', amount: i - 1 })
  })

const wyldside = cardRule('wyldside', function* ({ g, p }: CardContext) {
  g.changeClicks(R, -1, p)
}, child => child.draw)
const pawnPayout = cardRule('aesops_pawnshop', function* ({ g, p }: CardContext) {
  g.gain(R, 3, p)
}, child => child.trash)
const pawn = ask({ card: 'aesops_pawnshop', choose: 'sell' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash · gain 3'), g.rig.filter(t => t !== p), true, p, { purpose: 'trash' }),
  function* (data, t) { if (t) return yield* pawnPayout.resolve(data, data.g.trashAsCost(t)) })
const agendaPayout = cardRule('data_dealer', function* ({ g, p }: CardContext) {
  g.gain(R, 9, p)
}, child => child.event === 'runnerForfeit')
const sell = ask({ card: 'data_dealer', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(R, msg('Forfeit an agenda'), g.runner.scored, false, p, { purpose: 'forfeit' }),
  function* (data, t) { if (t) return yield* agendaPayout.resolve(data, forfeit(data.g, t)) })

const tinker = ask({ card: 'tinkering', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g), false, p),
  function* ({ g }, t) {
    if (t) for (const type of ['sentry', 'code gate', 'barrier']) t.marks['subtypeTurn:' + type] = g.serial
  })

const forgedRez = ask({ card: 'forged_activation_orders', choose: 'rez-or-trash' },
  ({ g, t }: Target) => g.yes('corp', {
    prompt: cardName(t), no: msg('Trash this card'),
    yes: joinMessages([msg('Rez'), msg('{0}₡', rezFee(g as Match, t))]),
  }, t),
  function* ({ g, t }, yes) {
    if (yes) return yield* g.rez(t)
    return yield* g.trashMany([t], 'corp')
  })
const forged = ask({ card: 'forged_activation_orders', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g).filter(t => !t.rezzed), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    if (!canRez(g as Match, t)) return yield* g.trashMany([t], 'corp')
    return yield* forgedRez({ g, p, t })
  })

const infiltrationExpose = exposeChoice('infiltration')
const infiltrate = ask({ card: 'infiltration', choose: 'mode' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), [
    { value: 'gain', ...labeled(msg('Gain {0}₡', 2)) }, { value: 'expose', ...labeled(msg('Expose')) },
  ], p),
  function* (data, i) {
    if (i) return yield* infiltrationExpose(data)
    data.g.gain(R, 2, data.p)
  })
const codecracker = cardRule('lemuria_codecracker', exposeChoice('lemuria_codecracker'), child => child.paying)
const decoy = ask({ card: 'decoy', choose: 'prevent-tag' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: msg('Prevent {0}', msg('{0} tag', 1)), yes: msg('Trash this card') }, p),
  function* ({ g, p }, yes) {
    if (!yes || !g.flags.incomingTags) return
    g.flags.incomingTags--
    return yield* g.trash(p)
  })
const emergency = ask({ card: 'emergency_shutdown', choose: 'derez' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g).filter(t => t.rezzed), false, p),
  function* ({ g }, t) { if (t) yield* derez(g, t) })

const djinnSearch = search('djinn', 'virus')
const djinnRule = cardRule('djinn', ({ g, p }: CardContext) => djinnSearch(g, p), child => child.paying)

const weakHost = (g: Game, p: Piece) => p.faceup && !!p.host?.rezzed && g.strength(p.host) <= 0 &&
  !immuneToTrash(p.host) && !g.mod('cannotTrash', p.host) && !g.mod('trashGrip', p.host)

const shieldCost = abilityCost(1)
const netShield = optionalQuestion({ card: 'net_shield', choose: 'prevent-net' }, {
  ready: shieldCost.ready,
  offer: ({ g, p }) => g.yes(R, {
    prompt: cardName(p), yesTerms: preventDamage(1, { cost: msg('{0}₡', shieldCost.amount) }),
  }, p, 'preventDamage'),
  resolve: function* (data, yes) {
    if (yes) {
      data.g.flags['damage:net']--
      return yield* shieldCost.pay(data)
    }
  },
})
const crashSpace = ask({ card: 'crash_space', choose: 'prevent-meat' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), Array.from(
    { length: Math.min(3, g.flags['damage:meat']) + 1 },
    (_, i) => ({ value: i, mode: i, ...labeled(i ? msg('Prevent {0}', i) : msg('Decline')),
      ...(i > 0 && { terms: preventDamage(i, { cost: msg('Trash this card') }) }),
    })), p, 'preventDamage'),
  function* ({ g, p }, i) {
    if (i) {
      g.flags['damage:meat'] -= i
      return yield* g.trash(p)
    }
  })

export const runner: Record<string, Definition> = {
  noise_hacker_extraordinaire: {
    when: { install: virus },
    on: { install: function* (g) { return yield* g.trashMany(g.corp.deck.slice(0, 1), 'corp') } },
  },
  deja_vu: { ai: { heapEvent: { toGrip: true } }, play: function* (g, p) { return yield* recover({ g, p }) } },
  demolition_run: {
    play: runOn('demolition_run', s => s.id === 'hq' || s.id === 'rd'),
    accessAbilities: (g, p, t) => source(g, p) ? [{
      kind: 'choice', ...labeled(msg('Trash this card')), pickVerb: 'Trash',
      exec: () => g.trash(t, true),
    }] : [],
  },
  stimhack: {
    play: runEvent('stimhack', undefined, 9),
    creditFor: (g, p) => duringRun(g) && source(g, p),
    when: { runEnd: source },
    on: { runEnd: function* (g, p) { return yield* g.damage(1, 'core', p, true) } },
  },
  cyberfeeder: { recurring: 1, creditFor: (g, p, purpose, t) =>
    breakerCredits(g, p, purpose, t) || (purpose === 'install' && virus(g, p, t)) },
  grimoire: { mod: { mu: two }, when: { install: virus },
    on: { install: function* (g, p, t) { addCounters(g, t!, 'virus', 1, p)
      if (t?.host && g.observes('weakHost')) return yield* g.emit('weakHost') } } },
  datasucker: virusWeakener(true),
  djinn: {
    ai: { searchToHand: { type: 'program', subtype: 'virus', ability: { clicks: 1, credits: 1 } } },
    freeHostedMemory: true,
    hosts: { installed: true, side: R, accepts: t => t.type === 'program' && !t.subtypes.includes('icebreaker') },
    programHost: (g, p, t) => t.card.type === 'program' && !g.subtype(t, 'icebreaker') &&
      g.hosted(p).reduce((n, q) => n + (q.card.memory ?? 0), t.card.memory ?? 0) <= 3,
    abilities: click({ effect: msg('Search your stack for a {0}', msg('Virus')), ...boardCosts.credits(1) }, msg('Virus'),
      function* (g, p) { return yield* djinnRule.resolve({ g, p }, g.fund(R, 1, { purpose: 'ability', target: p })) },
      (g, p) => needPayment(g, R, 1, 'ability', p)),
  },
  parasite: {
    hostIce: true, hostRezzedIce: true,
    mod: { strength: (g, p, t) => p.host === t ? -viruses(g, p) : 0 },
    when: { weakHost, turnStart: g => g.active === R },
    on: {
      weakHost: function* (g, p) { if (weakHost(g, p)) return yield* g.trash(p.host!) },
      turnStart: function* (g, p) {
        addCounters(g, p, 'virus')
        if (weakHost(g, p)) return yield* g.trash(p.host!)
      },
    },
  },
  medium: multiaccessVirus('medium', 'rd'),
  ice_carver: { mod: { strength: (g, _p, t) => g.run?.phase === 'encounter-ice' && t === g.run.ice ? -1 : 0 } },
  wyldside: { runnerPayoff: { draw: true }, ...turn(function* (g, p) { return yield* wyldside.resolve({ g, p }, g.draw(R, 2)) }) },
  gabriel_santiago_consummate_professional: { when: { success: firstHQ }, on: { success: gain(2) } },
  account_siphon: {
    runnerPayoff: { credits: true },
    play: runAt('hq'),
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'hq' && !g.run!.flags.noBreach },
    on: { replaceBreach: function* (g, p) { if (!g.run!.flags.noBreach) return yield* siphon({ g, p }) } },
  },
  easy_mark: opMoney(3),
  forged_activation_orders: { play: function* (g, p) { return yield* forged({ g, p }) } },
  inside_job: {
    play: runOn('inside_job'),
    when: { encounter: (g, p) => source(g, p) && encountersThisRun(g) === 1 },
    on: { encounter: function* (g, p) { bypass(g, p) } },
  },
  special_order: { ai: { searchToHand: { type: 'program', subtype: 'icebreaker' } }, play: search('special_order', 'icebreaker') },
  lemuria_codecracker: {
    abilities: click({ effect: msg('Expose'), ...boardCosts.credits(1) }, undefined, function* (g, p) {
      return yield* codecracker.resolve({ g, p }, g.fund(R, 1, { purpose: 'ability', target: p }))
    }, (g, p) => needHQ(g) ?? needPayment(g, R, 1, 'ability', p)),
  },
  desperado: { ai: { runIncome: desperadoIncome }, mod: { mu: one }, on: { success: gain(desperadoIncome.success) } },
  sneakdoor_beta: {
    ai: { alternateAccess: { from: 'archives', breach: 'hq', changesSuccess: true, clicks: 1, bonus: 0 } },
    abilities: click(msg('Run Archives'), undefined, runAt('archives', {}, { successHQ: 1 })),
  },
  bank_job: { runnerPayoff: { credits: true }, install: load(8, 'install'),
    when: { replaceBreach: g => !central(g.run!.server) && !g.run!.flags.noBreach },
    on: { replaceBreach: function* (g, p) { if (!g.run!.flags.noBreach) return yield* bank({ g, p }) } } },
  data_dealer: { runnerPayoff: { credits: true }, abilities: click({ ...gainCredits(9), ...boardCosts.forfeit }, undefined,
    function* (g, p) { return yield* sell({ g, p }) },
    g => g.runner.scored.length ? undefined : msg('Forfeit an agenda')) },
  decoy: { when: { beforeTag: g => g.flags.incomingTags > 0 },
    on: { beforeTag: function* (g, p) { if (g.flags.incomingTags) return yield* decoy({ g, p }) } } },
  kate_mac_mccaffrey_digital_tinker: { mod: {
    installCost: (g, _p, t) => t && ['hardware', 'program'].includes(t.card.type) &&
      !g.flags['install:program'] && !g.flags['install:hardware'] ? -1 : 0,
  } },
  diesel: { play: draw(R, 3) },
  modded: { play: function* (g, p) { return yield* modded({ g, p }) } },
  the_makers_eye: { play: runAt('rd'), ...access('rd', 2, true) },
  tinkering: { play: function* (g, p) { return yield* tinker({ g, p }) } },
  akamatsu_mem_chip: { mod: { mu: one } },
  rabbit_hole: { mod: { link: one }, install: function* (g, p) { return yield* searchRabbit({ g, p }) } },
  the_personal_touch: {
    requiresRigHost: true, attachesTo: has => has('icebreaker'),
    mod: { strength: (_g, p, t) => +(p.host === t) },
  },
  net_shield: {
    firstDamage: 'net',
    when: { beforeDamage: g => g.flags['attempt:net'] === 1 && g.flags['damage:net'] > 0 },
    on: { beforeDamage: netShield },
  },
  crash_space: {
    recurring: 2, creditFor: (_g, _p, purpose) => purpose === 'removeTag',
    paidPrevention: true, when: { beforeDamage: g => g.flags['damage:meat'] > 0 },
    on: { beforeDamage: function* (g, p) { return yield* crashSpace({ g, p }) } },
  },
  the_toolbox: { mod: { mu: two, link: two }, recurring: 2, creditFor: breakerCredits },
  magnum_opus: { abilities: gainByClick(2) },
  sacrificial_construct: { protectRigByTrashingSelf: true },
  aesops_pawnshop: { runnerPayoff: { credits: true }, ...turn(function* (g, p) { return yield* pawn({ g, p }) }) },
  infiltration: { runnerPayoff: { credits: true }, play: function* (g, p) { return yield* infiltrate({ g, p }) } },
  access_to_globalsec: { mod: { link: one } },
  armitage_codebusting: {
    ai: { economyAction: { clicks: 1, credits: 2, fromCounters: true, repeat: true } },
    install: load(12, 'install'), abilities: takeByClick(2),
  },

  ...creationRunner,
  ...spinRunner,
  ...lunarRunner, ...orderRunner, ...sansanRunner, ...destinyRunner, ...mumbadRunner, ...flashpointRunner, ...redRunner, ...terminalRunner,
  ...honorRunner,
  ...genesisRunner,
  ...genesisChoices,
  liberated_account: { install: load(16, 'install'), abilities: takeByClick(4) },
  dyson_mem_chip: { mod: { mu: one, link: one } },
  nerve_agent: multiaccessVirus('nerve_agent', 'hq'),
  emergency_shutdown: { playRestriction: needHQ, play: function* (g, p) { return yield* emergency({ g, p }) } },
  chaos_theory_wunderkind: { mod: { mu: one } },
  public_sympathy: { mod: { handSize: two } },
  scrubber: { recurring: 2, creditFor: (g, _p, purpose, t) => g.paysTrashCost(purpose, t) },
  inside_man: { recurring: 2, creditFor: (_g, _p, purpose, t) => purpose === 'install' && t?.card.type === 'hardware' },
  underworld_contact: { runnerPayoff: { credits: true }, ...turn(function* (g, p) { if (link(g) >= 2) g.gain(R, 1, p) }) },
  xanadu: { mod: { rezCost: (_g, _p, t) => +(t?.card.type === 'ice') } },
  hq_interface: access('hq', 1),
  quality_time: { play: draw(R, 5) },
  r_d_interface: access('rd', 1),
}
