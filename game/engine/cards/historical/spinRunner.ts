import { firstBreakerIncrease } from '../../breakRequirements.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import { isTagged } from '../../requirements.ts'
import { viruses, useVirus, needVirus } from '../shared/viruses.ts'
import { canRez, rez } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { gripForInstall, def } from '../../pieces.ts'
import { type CardContext, type Definition, type Flow, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, gainCredits, trashOneBadge } from '../../actionTerms.ts'
import { counter } from '../../logMessages.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { catalogKey, cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { forfeit } from '../../agenda.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { defineInstall, R, C } from '../shared/events.ts'
import { exposeChoice } from '../shared/expose.ts'
import { central, click, gain, ice, opMoney, ownerTurn, source, tag } from '../shared/gateway.ts'
import { paid, pay, place, turn } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { caissa } from './caissa.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const program = (q: Piece) => q.card.type === 'program'
const publicity = cardRule('frame_job', function* ({ g }: CardContext) { return yield* g.badPublicity(1) },
  child => child.event === 'runnerForfeit')
const frameJob = ask({ card: 'frame_job', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(R, msg('Forfeit an agenda'), g.runner.scored, false, p, { purpose: 'forfeit' }),
  function* (data, t) { if (t) return yield* publicity.resolve(data, forfeit(data.g, t)) })
const hostageInstall = defineInstall('hostage', R, ({ p, t }: Target) => ({ cards: [t], source: p }))
const hostage = stackSearch('hostage', ask({ card: 'hostage', choose: 'connection' },
  ({ g, p }: CardContext) => g.pick(R, msg('Search your stack for a {0}', msg('Connection')), g.runner.deck.filter(t => g.subtype(t, 'connection')), true, p,
    { declineLabel: 'Shuffle only', emptyHint: msg('No eligible resource') }),
  function* ({ g, p }, t) {
    if (t) { g.revealCards(R, [t], { by: p }); g.move(t, 'hand') }
    g.shuffle(R)
    if (t) return yield* hostageInstall({ g, p, t })
  }))
const drip = cardRule('gorman_drip_v1', function* ({ g, p, count }: CardContext & { count: number }) {
  g.gain(R, count, p)
}, child => child.trash)
const breakerCredit = (type: string): Definition => ({
  recurring: 1, creditFor: (g, _p, purpose, t) =>
    (purpose === 'ability' || purpose === 'stealth') && !!t && g.subtype(t, type),
})
const echoRez = ask({ card: 'false_echo', choose: 'rez-or-return' },
  ({ g, p, t }: Target) => g.yes(C, { prompt: cardName(t), yes: msg('Rez'), no: msg('Return {0} to HQ', cardName(t)) }, p),
  function* (data, yes): Flow {
    if (yes) return yield* echo.resolve({ ...data, paid: true }, data.g.rez(data.t))
    return yield* data.g.uninstall(data.t, 'hand')
  })
const echo = cardRule('false_echo', function* (data: Target & { paid: boolean }): Flow {
  const { g, p, t, paid } = data
  if (t.zone !== 'installed' || t.rezzed) return
  if (paid || !canRez(g as Match, t)) return yield* g.uninstall(t, 'hand')
  return yield* echoRez({ g, p, t })
}, (child, data) => data.paid ? child.rez : child.trash)
const echoUse = ask({ card: 'false_echo', choose: 'trash-to-rez' },
  ({ g, p }: Target) => g.yes(R, trash, p),
  function* (data, yes) { if (yes) return yield* echo.resolve({ ...data, paid: false }, data.g.trashAsCost(data.p)) })
const motivate = ask({ card: 'motivation', choose: 'look-at-stack' },
  ({ g, p }: CardContext) => g.yes(R, msg('Top of stack'), p),
  function* ({ g }, yes) { if (yes) g.lookAtTop(R, g.runner.deck.slice(0, 1)) })
const recon = ask({ card: 'recon', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) { if (yes) return yield* g.jackOut() })
const redirect = ask({ card: 'copycat', choose: 'copy' },
  ({ g, p, t }: Target) => g.pick(R, msg('Choose another piece of ice'), ice(g).filter(q => q !== t && q.rezzed && q.id === t.id), false, p),
  function* ({ g }, t) {
    if (!t) return
    const r = g.run!
    r.server = t.server!
    r.position = g.servers.find(s => s.id === r.server)!.ice.indexOf(t)
    r.ice = t
    r.pastIce = { uid: t.uid, bypassed: false }
    r.flags.followsIce = 1
  })
const copycat = cardRule('copycat', redirect, child => child.trash)
const copy = ask({ card: 'copycat', choose: 'trash-to-move' },
  ({ g, p }: Target) => g.yes(R, trash, p),
  function* (data, yes) { if (yes) return yield* copycat.resolve(data, data.g.trashAsCost(data.p)) })
const eureka = ask({ card: 'eureka', choose: 'install-or-trash' },
  ({ g, p, t }: Target) => g.pick(R, msg('Choose a card to install'), g.canInstall(t, 10) && t.card.type !== 'event' ? [t] : [],
    true, p, { installDiscount: 10, declineLabel: 'Trash' }),
  function* ({ g, t }, chosen): Flow {
    if (chosen) return yield* g.install(t, undefined, 10)
    return yield* g.trash(t)
  })
const reconstruct = ask({ card: 'record_reconstructor', choose: 'return-to-deck' },
  ({ g, p }: CardContext) => g.pick(R, msg('Put on top of R&D'), g.corp.discard.filter(t => t.faceup), true, p),
  function* ({ g, p }, t) {
    if (t) { replaceBreach(g, p); placeOnDeck(g, t, 'top', R) }
  })
const schedule = ask({ card: 'expert_schedule_analyzer', choose: 'reveal-hq' },
  ({ g, p }: CardContext) => g.yes(R, joinMessages([msg('Reveal'), msg('HQ')]), p),
  function* ({ g, p }, yes) { if (yes) { replaceBreach(g, p); g.revealCards(C, g.corp.hand, { by: p }) } })
const dress = ask({ card: 'woman_in_the_red_dress', choose: 'draw' },
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} card', 1), p),
  function* ({ g }, yes) { if (yes) return yield* g.draw(C, 1) })
const flint = cardRule('raymond_flint', exposeChoice('raymond_flint'), child => child.trash)
const keyholeShuffle = cardRule('keyhole', function* ({ g }: CardContext) { g.shuffle(C) }, child => child.trash)
const keyhole = ask({ card: 'keyhole', choose: 'trash-card' },
  ({ g, p }: CardContext) => {
    // Keep the original signed choices. The Runner just looked at these
    // three cards and can see their titles on the private menu.
    const pick = g.pick(R, msg('Choose cards to trash'), g.corp.deck.slice(0, 3), false, p, { purpose: 'trash' })
    return { ...pick, open: () => ({ ...pick.open(), inspect: true }) }
  },
  function* (data, t) {
    if (t) return yield* keyholeShuffle.resolve(data, data.g.trashMany([t], R, data.g.legacyChoices ? undefined : 'faceup'))
    data.g.shuffle(C)
  })
const lawyerDraw = cardRule('lawyer_up', ({ g }: CardContext) => g.draw(R, 3), child => child.event === 'removeTag')
const lawyer = ask({ card: 'lawyer_up', choose: 'remove-tags' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), Array.from({ length: Math.min(2, g.runner.tags) + 1 },
    (_, value) => ({ value, ...labeled(msg('Remove {0}', msg('{0} tag', value))) })), p),
  function* ({ g, p }, amount) {
    if (amount) return yield* lawyerDraw.resolve({ g, p }, g.removeTags(amount, p))
    return yield* g.draw(R, 3)
  })
const leverage = ask({ card: 'leverage', choose: 'bad-publicity' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yes: msg('{0} bad publicity', 2), no: msg('Prevent all damage') }, p),
  function* ({ g }, yes) {
    if (yes) return yield* g.badPublicity(2)
    g.runner.identity.marks.preventDamage = 1
  })
const drawCopies = cardRule('capstone', ({ g, count }: CardContext & { count: number }) => g.draw(R, count), child => child.trash)
const capstone = selectCards('capstone', ({ g, p }: CardContext) => ({
  side: R, prompt: msg('Choose cards to trash'), verb: 'Trash',
  pieces: g.runner.hand, focus: p, optional: true, count: g.runner.hand.length, purpose: 'trash',
}), function* ({ g, p }, cards): Flow {
  const count = cards.filter(t => g.rig.some(q => q.faceup && t.id === q.id)).length
  return yield* drawCopies.resolve({ g, p, count: count * (p.id === 'reboot_capstone' ? 3 : 1) }, g.trashMany(cards, R))
})
const quest = ask({ card: 'quest_completed', choose: 'access' },
  ({ g, p }: CardContext) => g.pick(R, msg('Access'), g.installed(C).filter(q => q.card.type !== 'ice' && !g.flags['skipAccess:' + q.uid]), false, p),
  function* ({ g }, t) { if (t) return yield* g.access(t) })
const hemorrhage = ask({ card: 'hemorrhage', choose: 'hq-trash' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose cards to trash'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t) { if (t) return yield* g.trashMany([t], C) })
const tallieDraw = ({ g, p }: CardContext) =>
  (g.corp.badPub + g.mod('extraBadPub')) * (p.id === 'reboot_tallie_perrault' ? 2 : 1)
const tallie = cardRule('tallie_perrault', ({ g, p, draw }: CardContext & { draw: boolean }) =>
  draw ? g.draw(R, tallieDraw({ g, p })) : g.tag(1), (child, data) => data.draw ? child.trash : child.event === 'badPub')
const report = ask({ card: 'tallie_perrault', choose: 'report' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: cardName(p), yes: joinMessages([msg('{0} bad publicity', 1), msg('Take 1 tag')]) }, p),
  function* ({ g, p }, yes) { if (yes) return yield* tallie.resolve({ g, p, draw: false }, g.badPublicity(1)) })
const blackguard = ask({ card: 'blackguard', choose: 'additional-rez-cost' },
  ({ g, p }: Target) => g.yes(C, msg('Pay the additional rez cost?'), p),
  function* ({ g, t }, yes) { if (yes) return yield* g.rez(t) })
const gambitCount = ask({ card: 'queens_gambit', choose: 'advancements' },
  ({ g, p }: Target) => g.choose(R, msg('Advancement counters'), Array.from({ length: 4 },
    (_, value) => ({ value, ...labeled(joinMessages([counter(value, 'advancement'), msg('Gain {0}₡.', value * 2)])) })), p),
  function* ({ g, p, t }, amount) {
    g.flags['skipAccess:' + t.uid] = 1
    addCounters(g, t, 'advancement', amount, p)
    g.gain(R, amount * 2, p)
  })
const gambit = ask({ card: 'queens_gambit', choose: 'unrezzed-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Advancement counters'), g.servers.filter(s => !central(s.id))
    .flatMap(s => s.root.filter(t => !t.rezzed)), false, p),
  function* ({ g, p }, t) { if (t) return yield* gambitCount({ g, p, t }) })
const savoir = cardRule('savoir_faire', defineInstall('savoir_faire', R, ({ g, p }: CardContext) =>
  ({ cards: gripForInstall(g).filter(program), source: p, optional: false })), child => child.paying)
export const savoirFaire = (price: number): Definition => ({
  ai: { paidProgramInstall: price },
  abilities: paid({ effect: msg('Install a program from your grip'), cost: msg('{0}₡', price) },
    function* (g, p) { p.marks.used = g.serial; return yield* savoir.resolve({ g, p }, pay(g, p, price)) },
    (g, p) => p.marks.used === g.serial ? msg('Used this turn') : needPayment(g, R, price, 'ability', p)),
})
const fall = cardRule('fall_guy', function* ({ g, p }: CardContext) { g.gain(R, 2, p) }, child => child.trash)
const types = ['sentry', 'code gate', 'barrier']
const paintType = ask({ card: 'paintbrush', choose: 'subtype' },
  ({ g, p }: Target) => g.choose(R, cardName(p), types.map(value => ({ value, ...labeled(msg(catalogKey(value))) })), p),
  function* ({ g, t }, i) { t.marks['paint:' + types[i]] = g.serial })
const paint = ask({ card: 'paintbrush', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g).filter(t => t.rezzed), false, p),
  function* ({ g, p }, t) { if (t) return yield* paintType({ g, p, t }) })

export const spinRunner: Record<string, Definition> = {
  ...caissa,
  frame_job: { play: (g, p) => frameJob({ g, p }) },
  hostage: { play: (g, p) => hostage({ g, p }) },
  gorman_drip_v1: {
    runnerPayoff: { credits: true },
    tracksBasicDraw: true,
    when: { basicCredit: g => g.active === C, beforeDraw: (g, _p, t) => t?.owner === C && g.flags.basicCorpDraw === g.flags['draw:corp'] },
    on: { basicCredit: place(1, 'virus'), beforeDraw: place(1, 'virus') },
    abilities: click(publicQuote((g, p) => ({ ...gainCredits(viruses(g, p)), ...boardCosts.trash })), undefined,
      (g, p) => drip.resolve({ g, p, count: viruses(g, p) }, g.trashAsCost(p))),
  },
  lockpick: breakerCredit('decoder'),
  dyson_fractal_generator: breakerCredit('fracter'),
  silencer: breakerCredit('killer'),
  false_echo: { when: { passIce: (_g, _p, t) => !!t && !t.rezzed },
    on: { passIce: (g, p, t) => echoUse({ g, p, t: t! }) } },
  motivation: turn((g, p) => motivate({ g, p })),
  john_masanori: {
    runnerPayoff: { draw: true },
    when: { success: g => g.flags.success === 1, unsuccessful: g => g.flags.runs - (g.flags.success || 0) - (g.flags.neutralRuns || 0) === 1 },
    on: { success: g => g.draw(R, 1), unsuccessful: tag },
  },
  scheherazade: { hosts: { side: R, installed: true, accepts: t => t.type === 'program' },
    programHost: (_g, _p, t) => program(t),
    when: { install: (_g, p, t) => t?.host === p }, on: { install: gain(1) } },
  hard_at_work: {
    runnerPayoff: { credits: true },
    ...turn(function* (g, p) { g.gain(R, 2, p); g.changeClicks(R, -1, p) }),
  },
  recon: { play: runOn('recon'),
    when: { encounter: (g, p) => source(g, p) && g.run!.flags.encounters === 1 && !g.run!.flags.noJackOut },
    on: { encounter: (g, p) => recon({ g, p }) } },
  copycat: { when: { passIce: (g, _p, t) => !!t?.rezzed && ice(g).some(q => q !== t && q.rezzed && q.id === t.id) },
    on: { passIce: (g, p, t) => copy({ g, p, t: t! }) } },
  eureka: { play: function* (g, p) {
    const t = g.runner.deck[0]
    if (!t) return
    g.revealCards(R, [t], { by: p })
    return yield* eureka({ g, p, t })
  } },
  record_reconstructor: {
    when: { replaceBreach: g => g.run!.server === 'archives' && !g.run!.flags.noBreach },
    on: { replaceBreach: function* (g, p) { if (!g.run!.flags.noBreach) return yield* reconstruct({ g, p }) } },
  },
  prepaid_voicepad: { recurring: 1, creditFor: (_g, _p, purpose, t) => purpose === 'play' && t?.card.type === 'event' },
  reina_roja_freedom_fighter: { mod: { rezCost: (g, _p, t) => +(!g.flags.iceRezzed && t?.card.type === 'ice') } },
  running_interference: { play: runOn('running_interference'), mod: {
    additionalRezCredits: (g, p, t) => source(g, p) && t?.card.type === 'ice' ? t.card.cost || 0 : 0,
  } },
  expert_schedule_analyzer: {
    abilities: click(msg('Run HQ'), undefined, runAt('hq')),
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'hq' },
    on: { replaceBreach: function* (g, p) { if (!g.run!.flags.noBreach) return yield* schedule({ g, p }) } },
  },
  grifter: {
    runnerPayoff: { credits: true },
    when: { turnEnd: ownerTurn }, on: { turnEnd: function* (g, p) {
      if (g.flags.success) g.gain(R, 1, p)
      else return yield* g.trash(p)
    } },
  },
  woman_in_the_red_dress: turn(function* (g, p) {
    if (!g.corp.deck.length) return
    g.revealCards(C, [g.corp.deck[0]], { by: p })
    return yield* dress({ g, p })
  }),
  raymond_flint: { on: { badPub: g => g.breach('hq', 'off-run', true) },
    abilities: paid({ effect: msg('Expose'), cost: trash }, (g, p) => flint.resolve({ g, p }, g.trashAsCost(p))) },
  keyhole: {
    abilities: click(msg('Run R&D'), undefined, runAt('rd', {}, { useSource: 1 })),
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'rd' },
    on: { replaceBreach: function* (g, p) {
      if (g.run!.flags.noBreach) return
      replaceBreach(g, p)
      g.lookAtTop(C, g.corp.deck.slice(0, 3), { side: R, publicCount: true })
      return yield* keyhole({ g, p })
    } },
  },
  activist_support: {
    when: { turnStart: g => g.active === C ? !isTagged(g) : !(g.corp.badPub + g.mod('extraBadPub')) },
    on: { turnStart: g => g.active === C ? g.tag(1) : g.badPublicity(1) },
  },
  lawyer_up: {
    runnerPayoff: { draw: true },
    play: (g, p) => lawyer({ g, p }),
  },
  leverage: { playRestriction: g => g.flags['success:hq'] ? undefined : msg('Requires a successful run on HQ this turn.'),
    play: (g, p) => leverage({ g, p }) },
  llds_processor: {
    when: { install: (g, _p, t) => !!t && g.subtype(t, 'icebreaker') },
    on: { install: function* (g, _p, t) {
      firstBreakerIncrease(g, t!)
      const m = t!.marks
      m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + 1
      m.strengthTurn = g.serial
    } },
  },
  capstone: {
    runnerPayoff: { draw: true },
    abilities: click(msg('Choose cards to trash'), msg('Trash'), (g, p) => capstone({ g, p })),
  },
  starlight_crusade_funding: { ...turn(function* (g, p) { g.changeClicks(R, -1, p) }),
    mod: { playClicks: (g, _p, t) => t?.owner === R && g.subtype(t, 'double') ? -1 : 0 } },
  quest_completed: { playRestriction: g => ['rd', 'hq', 'archives'].every(id => g.flags['success:' + id])
    ? undefined : joinMessages([msg('Successful run'), msg('HQ'), msg('R&D'), msg('Archives')]), play: (g, p) => quest({ g, p }) },
  hemorrhage: { ai: { virus: { onSuccess: 'any' } },
    spentVirus: (g, p) => hemorrhage({ g, p }), on: { success: place(1, 'virus') },
    abilities: click({ effect: msg('Trash from HQ'), ...boardCosts.counter(2, 'virus') }, trashOneBadge(msg('HQ')),
      (g, p) => useVirus(g, p, 2),
      (g, p) => needVirus(g, p, 2)) },
  tallie_perrault: {
    runnerPayoff: { draw: true },
    when: { play: (g, _p, t) => t?.zone === 'discard' && t.card.type === 'operation' &&
      (g.subtype(t, 'gray ops') || g.subtype(t, 'black ops')) }, on: { play: (g, p) => report({ g, p }) },
    abilities: paid(publicQuote((g, p) => ({ effect: msg('Draw {0} cards', tallieDraw({ g, p })), cost: trash })), (g, p) => tallie.resolve({ g, p, draw: true }, g.trashAsCost(p))),
  },
  executive_wiretaps: { play: function* (g, p) { g.revealCards(C, g.corp.hand, { by: p }) } },
  blackguard: { mod: { mu: () => 2 }, on: { expose: function* (g, p, t) {
    if (t && def(t).additionalRezCost) return yield* blackguard({ g, p, t })
    if (t) return yield* rez(g as Match, t, 0, undefined, true)
  } } },
  cybersolutions_mem_chip: { mod: { mu: () => 2 } },
  blackmail: { playRestriction: g => (g.corp.badPub + g.mod('extraBadPub')) ? undefined : msg('{0} bad publicity', 1),
    play: runOn('blackmail'), mod: { noRezIce: (g, p) => +source(g, p) } },
  singularity: { play: runOn('singularity', s => !central(s.id)), when: { replaceBreach: source },
    on: { replaceBreach: function* (g, p) {
      const s = g.servers.find(s => s.id === g.run!.server)
      if (!s || central(s.id) || g.run!.flags.noBreach) return
      replaceBreach(g, p)
      return yield* g.trashMany([...s.root], R)
    } } },
  queens_gambit: {
    runnerPayoff: { credits: true },
    play: (g, p) => gambit({ g, p }),
  },
  savoir_faire: savoirFaire(2),
  fall_guy: {
    runnerPayoff: { credits: true },
    protectResourceByTrashingSelf: true,
    abilities: paid({ ...gainCredits(2), cost: trash }, (g, p) => fall.resolve({ g, p }, g.trashAsCost(p))),
  },
  power_nap: {
    runnerPayoff: { credits: true },
    play: function* (g, p) { g.gain(R, 2 + g.runner.discard.filter(q => g.subtype(q, 'double')).length, p) },
  },
  paintbrush: { abilities: click(msg('Choose ice'), msg('Subtype'), (g, p) => paint({ g, p })) },
  lucky_find: opMoney(9),
}
