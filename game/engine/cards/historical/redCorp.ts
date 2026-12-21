import { activated, needCounter, needRun, needUnused } from '../../activated.ts'
import { forfeit } from '../../agenda.ts'
import {
  abilityMode, historicalModes,
  duringRun,
  type CardContext,
  type Definition,
  type Flow,
  type Game,
  type Piece,
} from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import type { Match } from '../../match.ts'
import { counter } from '../../logMessages.ts'
import { joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { accessOrigin, canAdvance, printed } from '../../pieces.ts'
import { pointValue } from '../../playerStats.ts'
import { needPayment, tagCount } from '../../requirements.ts'
import { canRez } from '../../rez.ts'
import { redirectRun } from '../../run.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'
import { ability, adv, atStart, C, gain, ice, mayDraw, R } from '../shared/assets.ts'
import { first } from '../shared/characters.ts'
import { threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { central, needTag, resolveTrace } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import { forfeiture, forfeitable, offerForfeit } from '../shared/forfeiture.ts'

type Target = CardContext & { t: Piece }
type Count = CardContext & { n: number }
const trash = msg('Trash this card'),
  advances = msg('Place advancement counters'),
  installing = msg('Choose a card to install')
const attacked = (g: Game, p: Piece) => duringRun(g) && g.run!.server === p.server
const local = (g: Game, p: Piece) => (attacked(g, p) ? undefined : msg('Only during a run on this server.'))
const noHQ = (g: Game) => (g.corp.hand.length ? undefined : msg('No eligible card'))
const noForfeit = (g: Game) => (forfeitable(g).length ? undefined : msg('Forfeit an agenda'))
const noAgenda = (g: Game) => (g.corp.scored.length ? undefined : msg('Forfeit an agenda'))
const toHQ = selectCards(
  'defense_construct',
  ({ g, p, n }: Count) => ({
    side: C,
    prompt: msg('To HQ'),
    verb: 'Add',
    pieces: g.corp.discard.filter(t => !t.faceup),
    count: n,
    focus: p,
  }),
  function* ({ g }, qs): Flow {
    for (const q of qs) g.move(q, 'hand')
  },
)
const construct = cardRule('defense_construct', (data: Count) => toHQ(data), { owns: child => child.trash })
const place = (card: string) =>
  ask(
    { card, choose: 'place-advancement' },
    ({ g, p }: Count) => g.pick(C, advances, [...g.installed(C), ...g.rig], false, p),
    function* ({ g, p, n }, t): Flow {
      if (t) g.placeAdvancement(t, n, p)
    },
  )
const jemison = place('jemison_astronautics_sacrifice_audacity_success'),
  tennin = place('shipment_from_tennin')
type Rezzes = Count & { discount: number }
const quarantine = cardRule(
  'quarantine_system',
  function* (data: Rezzes): Flow {
    if (data.n) return yield* cheap(data)
  },
  { owns: child => child.event === 'forfeit' || child.rez },
)
const cheap = ask(
  { card: 'quarantine_system', choose: 'ice' },
  ({ g, p, discount }: Rezzes) =>
    g.pick(
      C,
      msg('Rez'),
      ice(g).filter(t => canRez(g as Match, t, discount)),
      true,
      p,
    ),
  function* (data, t): Flow {
    if (t) return yield* quarantine.resolve({ ...data, n: data.n - 1 }, data.g.rez(t, data.discount))
  },
)
const forfeitCost = (card: string) =>
  ask(
    { card, choose: 'forfeit-cost' },
    ({ g, p }: CardContext) => card === 'quarantine_system'
      ? g.pick(C, msg('Forfeit an agenda'), g.corp.scored, false, p, { purpose: 'forfeit' })
      : offerForfeit({ g, p }),
    function* ({ g, p }, t): Flow {
      if (!t) return
      if (card === 'quarantine_system')
        return yield* quarantine.resolve({ g, p, n: 3, discount: 2 * (t.card.points || 0) }, forfeit(g, t))
      if (t.zone === 'installed') {
        p.marks.x = 0
        return yield* g.trashAsCost(t)
      }
      p.marks.x = card === 'success' ? (g as Match).advancement(t) : pointValue(g, t)
      return yield* forfeit(g, t)
    },
  )
const sacrifice = forfeitCost('sacrifice'),
  success = forfeitCost('success'),
  paySystem = forfeitCost('quarantine_system')
const advanceTimes = cardRule(
  'success',
  function* ({ g, p, t, n }: Target & Count): Flow {
    if (!n || t.zone !== 'installed' || !canAdvance(t)) return
    g.placeAdvancement(t, 1, p)
    return yield* advanceTimes.resolve({ g, p, t, n: n - 1 }, g.emit('advance', t))
  },
  { owns: child => child.event === 'advance' },
)
const successful = ask(
  { card: 'success', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, advances, g.installed(C).filter(canAdvance), false, p),
  function* ({ g, p }, t): Flow {
    if (t && p.marks.x > 0) {
      g.placeAdvancement(t, 1, p)
      return yield* advanceTimes.resolve({ g, p, t, n: p.marks.x - 1 }, g.emit('advance', t))
    }
  },
)
const replant = cardRule(
  'replanting',
  function* (data: Count): Flow {
    if (data.n) return yield* plant(data)
  },
  { owns: child => child.install || child.trash || child.mechanic === 'uninstall' },
)
const plant = ask(
  { card: 'replanting', choose: 'install' },
  ({ g, p }: Count) =>
    g.pick(
      C,
      installing,
      g.corp.hand.filter(t => g.canInstall(t, Infinity)),
      false,
      p,
    ),
  function* ({ g, p, n }, t): Flow {
    if (t) return yield* replant.resolve({ g, p, n: n - 1 }, g.install(t, undefined, Infinity))
  },
)
const returnHQ = ask(
  { card: 'replanting', choose: 'return' },
  ({ g, p }: CardContext) => g.pick(C, msg('To HQ'), g.installed(C), false, p),
  function* ({ g, p }, t): Flow {
    if (!t) return yield* plant({ g, p, n: 2 })
    return yield* replant.resolve({ g, p, n: 2 }, g.uninstall(t, 'hand'))
  },
)
const condition = (card: string, list: (g: Game) => Piece[], faceup = false) =>
  ask(
    { card, choose: 'host-condition' },
    ({ g, p }: CardContext) => g.pick(C, msg('Host'), list(g), false, p),
    function* ({ g, p }, t): Flow {
      if (t) {
        if (faceup) {
          g.revealCards(C, [t])
          t.faceup = true
        }
        g.host(t, p)
      }
    },
  )
const inform = condition('mca_informant', g =>
  g.rig.filter(t => printed(t)?.type === 'resource' && g.subtype(t, 'connection')),
)
const expose = condition(
  'transparency_initiative',
  g => g.installed(C).filter(t => t.card.type === 'agenda' && !t.faceup),
  true,
)
const rover = condition('rover_algorithm', g => ice(g).filter(t => t.rezzed))
const eject = cardRule('mca_informant', ({ g, t }: Target) => g.trashMany([t], R), { owns: child => child.paying })
const informant = abilityDisplay({ cost: msg('Pay {0}₡', 2), effect: msg('Trash a resource') }, 1)
const clyde = ask(
  { card: 'clyde_van_rite', choose: 'pay-or-trash' },
  ({ g, p }: CardContext) => g.yes(R, msg('Pay {0}₡', 1), p, 'optional'),
  function* ({ g }, pay): Flow {
    if (pay) return yield* g.fund(R, 1)
    return yield* g.trashMany(g.runner.deck.slice(0, 1), R)
  },
)
const crew = ask(
  { card: 'bioroid_work_crew', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      installing,
      g.corp.hand.filter(t => g.canInstall(t)),
      false,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.install(t)
  },
)
const work = cardRule('bioroid_work_crew', (d: CardContext) => crew(d), { owns: child => child.trash })
const other = (g: Game) => g.servers.filter(s => s.id !== g.run!.server)
const redirect = ask(
  { card: 'aginfusion_new_miracles_for_a_new_world', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      msg('Choose a server'),
      other(g).map(s => ({ value: s.id, ...labeled(serverName(s.label)) })),
      p,
    ),
  function* ({ g }, i): Flow {
    redirectRun(g, other(g)[i].id, 'outside')
    g.run!.flags.redirectEncounter = 1
  },
)
const redirected = cardRule('aginfusion_new_miracles_for_a_new_world', (d: CardContext) => redirect(d), {
  owns: child => child.trash,
})
const bambooOrder = ask(
  { card: 'bamboo_dome', choose: 'top' },
  ({ g, p }: CardContext) => g.pick(C, msg('Top of R&D'), g.corp.deck.slice(0, 2), false, p),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'deck')
  },
)
const bamboo = ask(
  { card: 'bamboo_dome', choose: 'take' },
  ({ g, p }: CardContext) => g.pick(C, msg('To HQ'), g.corp.deck.slice(0, 3), false, p),
  function* ({ g, p }, t): Flow {
    if (t) g.move(t, 'hand')
    if (g.corp.deck.length >= 2) return yield* bambooOrder({ g, p })
  },
)
const audacity = ask(
  { card: 'audacity', choose: 'advance' },
  ({ g, p }: Count) => g.pick(C, advances, g.installed(C).filter(canAdvance), false, p),
  function* ({ g, p, n }, t): Flow {
    if (t) g.placeAdvancement(t, 1, p)
    if (t && n > 1) return yield* audacity({ g, p, n: n - 1 })
  },
)
const audacious = cardRule('audacity', (d: Count) => audacity(d), { owns: child => child.trash })
const couriers = ask(
  { card: 'red_planet_couriers', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, advances, g.installed(C).filter(canAdvance), false, p),
  function* ({ g }, t): Flow {
    if (t) for (const q of [...g.installed(C), ...g.rig]) if (t !== q && adv(q)) g.moveAdvancement(q, t, adv(q))
  },
)
const tracker = selectCards(
  'warroid_tracker',
  ({ g, p }: CardContext) => ({ side: R, verb: 'Trash', count: 2, prompt: msg('Trash'), pieces: g.rig, focus: p }),
  ({ g }, qs) => g.trashMany(qs, R),
)
const bottom = ask(
  { card: 'whampoa_reclamation', choose: 'bottom' },
  ({ g, p }: CardContext) => g.pick(C, msg('Bottom of R&D'), g.corp.discard, false, p),
  function* ({ g }, t): Flow {
    if (t) {
      g.move(t, 'deck')
      g.corp.deck.shift()
      g.corp.deck.push(t)
    }
  },
)
const reclaim = cardRule('whampoa_reclamation', (d: CardContext) => bottom(d), { owns: child => child.trash })
const fromHand = (card: string) =>
  ask(
    { card, choose: 'trash' },
    ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.corp.hand, false, p, { purpose: 'trash' }),
    function* ({ g, p }, t): Flow {
      if (!t) return
      if (card === 'whampoa_reclamation') return yield* reclaim.resolve({ g, p }, g.trashAsCost(t))
      const key = 'serverStrength:' + p.server
      g.run!.flags[key] = (g.run!.flags[key] || 0) + 2
      return yield* g.trashAsCost(t)
    },
  )
const whampoa = fromHand('whampoa_reclamation'),
  helheim = fromHand('helheim_servers')
const shortage = ask(
  { card: 'o_shortage', choose: 'trash' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash a random card?'), p, 'optional'),
  function* ({ g, p }, yes): Flow {
    if (yes) return yield* g.trashMany([g.runner.hand[g.random(g.runner.hand.length)]], R)
    g.changeClicks(C, 2, p)
  },
)
const kinds = ['resource', 'hardware', 'program'] as const
const biased = cardRule(
  'biased_reporting',
  function* ({ g, p, n, category }: Count & { category: 'hardware' | 'program' | 'resource' }): Flow {
    // Older pending effects only carried the original selection count.
    const trashed = p.marks.directTrashes ?? n
    delete p.marks.directTrashes
    g.gain(R, trashed, p)
    g.gain(C, 2 * g.rig.filter(t => printed(t)?.type === category).length, p)
  },
  { owns: child => child.trash },
)
const reporting = selectCards(
  'biased_reporting',
  ({ g, p, n }: Count) => ({
    side: R,
    count: Infinity,
    optional: true,
    prompt: msg('Trash'),
    verb: 'Trash',
    pieces: g.rig.filter(t => printed(t)?.type === kinds[n]),
    focus: p,
    gain: 1,
  }),
  ({ g, p, n }, qs) => {
    if (g.cardPoolVersion >= 5) p.marks.directTrashes = 0
    return biased.resolve({ g, p, n: qs.length, category: kinds[n] }, g.trashMany(qs, R))
  },
)
const chooseType = ask(
  { card: 'biased_reporting', choose: 'type' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      msg('Name a card type'),
      [msg('Resource'), msg('Hardware'), msg('Program')].map((label, i) => ({ value: kinds[i], ...labeled(label) })),
      p,
    ),
  (data, n) => reporting({ ...data, n }),
)
const forum = ask(
  { card: 'open_forum', choose: 'top' },
  ({ g, p }: CardContext) => g.pick(C, msg('Top of R&D'), g.corp.hand, false, p),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'deck')
  },
)
const setback = (g: Game) => {
  g.runner.identity.marks.lostClicks = (g.runner.identity.marks.lostClicks || 0) + 1
}
const austerity = cardRule(
  'mca_austerity_policy',
  function* ({ g, p }: CardContext): Flow {
    g.changeClicks(C, 4, p)
  },
  { owns: child => child.trash },
)
const finishRestore = cardRule(
  'restore',
  function* ({ g, p, t, done }: Target & { done?: true }): Flow {
    if (t.zone !== 'installed') return
    if (!done && canRez(g as Match, t)) return yield* finishRestore.resolve({ g, p, t, done: true }, g.rez(t))
    if (!t.rezzed && !t.faceup) g.revealCards(C, [t])
    for (const q of g.corp.discard.filter(q => q.id === t.id)) g.removeFromGame(q)
  },
  { owns: child => child.install || child.rez },
)
const restore = ask(
  { card: 'restore', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      installing,
      g.corp.discard.filter(t => g.canInstall(t)),
      false,
      p,
    ),
  function* ({ g, p }, t): Flow {
    if (t) return yield* finishRestore.resolve({ g, p, t }, g.install(t))
  },
)
const dome = cardRule('breached_dome', ({ g }: CardContext) => g.trashMany(g.runner.deck.slice(0, 1), C), {
  owns: child => child.damage,
})
const remote = (g: Game, t: Piece) =>
  g.installServers(t).filter(s => !central.includes(s.id))
const build = cardRule(
  'priority_construction',
  function* ({ g, p, t }: Target): Flow {
    if (t.zone === 'installed') g.placeAdvancement(t, 3, p)
  },
  { owns: child => child.install },
)
const site = ask(
  { card: 'priority_construction', choose: 'site' },
  ({ g, t }: Target) => g.installDestination(t, msg('Choose a server'), remote(g, t)),
  (d, where) => build.resolve(d, d.g.install(d.t, where, Infinity)),
)
const construction = ask(
  { card: 'priority_construction', choose: 'ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose ice'),
      g.corp.hand.filter(t => t.card.type === 'ice' && g.canInstall(t, Infinity) && remote(g, t).length),
      false,
      p,
    ),
  function* (d, t): Flow {
    if (t) return yield* site({ ...d, t })
  },
)
const musashiNet = 2
export const redCorp: Record<string, Definition> = {
  defense_construct: {
    advanceable: true,
    abilities: ability(
      { cost: trash, effect: msg('To HQ') },
      msg('To HQ'),
      0,
      (g, p) => construct.resolve({ g, p, n: adv(p) }, g.trashAsCost(p)),
      g => needRun(g) ?? (g.run!.server === 'archives' ? undefined : msg('Archives')),
    ),
  },
  synth_dna_modification: first(
    'Net damage',
    'break',
    (g, p) => g.damage(1, 'net', p),
    g => !!g.run?.ice && g.subtype(g.run.ice, 'ap'),
  ),
  net_analytics: { when: { removeTag: g => !g.flags.corpRemovedTag }, on: { removeTag: mayDraw, avoidedTag: mayDraw } },
  jemison_astronautics_sacrifice_audacity_success: {
    on: { forfeit: (g, p, t) => jemison({ g, p, n: (g.flags['forfeitedPoints:' + t!.uid] || 0) + 1 }) },
  },
  quarantine_system: {
    abilities: ability(
      { cost: msg('Forfeit an agenda'), effect: msg('Rez') },
      msg('Rez'),
      0,
      (g, p) => paySystem({ g, p }),
      noAgenda,
    ),
  },
  oberth_protocol: {
    ...forfeiture('oberth_protocol'),
    ...first(
      'Advance',
      'advance',
      function* (g, p, t) {
        g.placeAdvancement(t!, 1, p)
      },
      (_g, p, t) => !!t && p.server === t.server,
    ),
  },
  khondi_plaza: {
    recurringAmount: g => g.servers.length - 3,
    creditFor: (_g, p, purpose, t) => purpose === 'rez' && t?.card.type === 'ice' && t.server === p.server,
  },
  signal_jamming: {
    abilities: ability(
      { cost: trash, effect: msg('This card cannot be installed.') },
      msg('Trash'),
      0,
      function* (g, p) {
        g.run!.flags.noInstall = 1
        return yield* g.trashAsCost(p)
      },
      local,
    ),
  },
  load_testing: {
    play: function* (g) {
      setback(g)
    },
  },
  replanting: { play: (g, p) => returnHQ({ g, p }) },
  cpc_generator: first('Income', 'basicCredit', gain(1), (_g, _p, t) => t?.owner === R),
  mca_informant: {
    hostedCondition: true,
    play: (g, p) => inform({ g, p }),
    mod: { additionalTags: (_g, p) => +!!p.host },
    abilities: activated({ ...informant.action, side: R, need: g => needPayment(g, R, 2) }, (g, p) =>
      p.host
        ? [
            {
              kind: 'ability',
              ...informant.offer(g, p),
              exec: function* () {
                g.spendClicks(R, 1, p.host!)
                return yield* eject.resolve({ g, p, t: p.host! }, g.fund(R, 2))
              },
            },
          ]
        : [],
    ),
  },
  clyde_van_rite: atStart((g, p) => (g.money(R) ? clyde({ g, p }) : g.trashMany(g.runner.deck.slice(0, 1), R))),
  sacrifice: {
    payExtraRestriction: noForfeit,
    payExtra: (g, p) => sacrifice({ g, p }),
    play: function* (g, p) {
      const n = Math.min(p.marks.x || 0, g.corp.badPub)
      g.removeBadPublicity(n)
      g.gain(C, n, p)
    },
  },
  bioroid_work_crew: {
    abilities: ability(
      { cost: trash, effect: installing },
      msg('Install'),
      0,
      (g, p) => work.resolve({ g, p }, g.trashAsCost(p)),
      g => (g.afterOperation ? undefined : msg('Requires an operation.')),
    ),
  },
  aginfusion_new_miracles_for_a_new_world: {
    abilities: ability(
      { cost: msg('Trash ice'), effect: msg('Choose a server') },
      msg('Redirect'),
      0,
      (g, p) => redirected.resolve({ g, p }, g.trashAsCost(g.run!.ice!)),
      (g, p) =>
        needUnused(g, p) ??
        (g.run?.phase === 'approach-ice' && g.run.ice && !g.run.ice.rezzed ? undefined : msg('Approach unrezzed ice.')),
    ),
  },
  bamboo_dome: {
    location: s => s === 'rd',
    abilities: ability({ effect: msg('Top of R&D') }, msg('Reveal'), 1, function* (g, p) {
      g.revealCards(C, g.corp.deck.slice(0, 3))
      return yield* bamboo({ g, p })
    }),
  },
  ben_musashi: {
    ai: { serverSteal: { net: musashiNet } },
    smartRez: threatened,
    persistent: { mod: ['stealNet'] },
    mod: { stealNet: (_g, p, t) => (t && accessOrigin(t) === p.server ? musashiNet : 0) },
  },
  henry_phillips: {
    when: { break: (g, p) => attacked(g, p) && !needTag(g) },
    on: {
      break: function* (g, p) {
        g.gain(C, 2 * (g.run!.flags.brokenNow || 1), p)
      },
    },
  },
  audacity: {
    playRestriction: (g, p) =>
      g.corp.hand.filter(q => q !== p).length >= 2 ? undefined : msg('Requires 2 cards in HQ.'),
    play: (g, p) => audacious.resolve({ g, p, n: 2 }, g.trashMany([...g.corp.hand], C)),
  },
  red_planet_couriers: { ai: { transferAdvancements: 'all' }, play: (g, p) => couriers({ g, p }) },
  warroid_tracker: {
    oncePerTrash: true,
    when: {
      trash: (g, p, t) =>
        !!t?.marks.runnerTrash && g.flags['fromServer:' + p.server + ':' + t.uid] === t.marks.trashBatch,
    },
    on: { trash: resolveTrace({ print: 'warroid_tracker' }, 4) },
    traces: { play: { consequenceMessage: msg('Trash'), success: (g, p) => tracker({ g, p }) } },
  },
  shipment_from_tennin: {
    ai: { placeCounters: { amount: 2 } },
    playRestriction: g =>
      g.turn < 2
        ? msg('Prevented this turn.')
        : g.flags.lastSuccess
          ? msg('Runner made a successful run last turn.')
          : undefined,
    play: (g, p) => tennin({ g, p, n: 2 }),
  },
  traffic_analyzer: {
    when: { rez: (_g, p, t) => t?.card.type === 'ice' && t.server === p.server },
    on: { rez: resolveTrace({ print: 'traffic_analyzer' }, 2) },
    traces: { play: { consequenceMessage: msg('Gain {0}₡', 1), success: gain(1) } },
  },
  success: { payExtraRestriction: noForfeit, payExtra: (g, p) => success({ g, p }), play: (g, p) => successful({ g, p }) },
  whampoa_reclamation: {
    abilities: ability(
      { cost: msg('Trash 1 card from HQ'), effect: msg('Bottom of R&D') },
      msg('Bottom of R&D'),
      0,
      (g, p) => whampoa({ g, p }),
      (g, p) => needUnused(g, p) ?? noHQ(g),
    ),
  },
  mass_commercialization: {
    play: (g, p) => g.gainFrom(p, 2 * [...g.installed(C), ...g.rig].filter(t => adv(t) > 0).length),
  },
  o_shortage: {
    play: function* (g, p) {
      if (g.runner.hand.length) return yield* shortage({ g, p })
      g.changeClicks(C, 2, p)
    },
  },
  helheim_servers: {
    abilities: ability(
      { cost: msg('Trash 1 card from HQ'), effect: msg('+{0} strength', 2) },
      msg('+{0} strength', 2),
      0,
      (g, p) => helheim({ g, p }),
      (g, p) => local(g, p) ?? noHQ(g),
    ),
  },
  biased_reporting: { play: (g, p) => chooseType({ g, p }) },
  open_forum: {
    on: {
      afterMandatoryDraw: function* (g, p) {
        const t = g.corp.deck[0]
        if (t) {
          g.revealCards(C, [t])
          g.move(t, 'hand')
        }
        return yield* forum({ g, p })
      },
    },
  },
  transparency_initiative: {
    hostedCondition: true,
    playRestriction: g =>
      g.installed(C).some(t => t.card.type === 'agenda' && !t.faceup) ? undefined : msg('No eligible card'),
    play: (g, p) => expose({ g, p }),
    mod: { 'subtype:public': (_g, p, t) => +(p.host === t) },
    when: { advance: (_g, p, t) => p.host === t },
    on: { advance: gain(1) },
  },
  rover_algorithm: {
    hostedCondition: true,
    play: (g, p) => rover({ g, p }),
    mod: { strength: (_g, p, t) => (p.host === t ? p.counters.power || 0 : 0) },
    when: { passIce: (_g, p, t) => p.host === t },
    on: {
      passIce: function* (g, p) {
        addCounters(g, p, 'power', 1)
      },
    },
  },
  mca_austerity_policy: {
    abilities: historicalModes(
      ability(
        { effect: msg('Power counters') },
        msg('Power counters'),
        1,
        function* (g, p) {
          addCounters(g, p, 'power', 1)
          setback(g)
        },
        needUnused,
      ),
      abilityMode('gain-clicks', ability(
        { cost: joinMessages([trash, counter(3, 'power')]), effect: msg('Gain {0} clicks', 4) },
        msg('Trash'),
        1,
        function* (g, p) {
          addCounters(g, p, 'power', -3)
          return yield* austerity.resolve({ g, p }, g.trashAsCost(p))
        },
        (_g, p) => needCounter(p, 'power', 3),
      )),
    ),
  },
  restore: { play: (g, p) => restore({ g, p }) },
  breached_dome: { revealFromRD: true, access: (g, p) => dome.resolve({ g, p }, g.damage(1, 'meat', p)) },
  rolling_brownout: {
    mod: { playCost: () => 1 },
    when: { played: (g, _p, t) => t?.card.type === 'event' && g.flags['played:event'] === 1 },
    on: { played: gain(1) },
  },
  threat_level_alpha: {
    play: resolveTrace({ print: 'threat_level_alpha' }, 1),
    traces: {
      play: {
        consequenceMessage: msg('Tags'),
        success: (g, p) => g.tag(Math.max(1, tagCount(g)), false, p),
      },
    },
  },
  priority_construction: { play: (g, p) => construction({ g, p }) },
  fractal_threat_matrix: {
    when: { fullBreak: (g, p) => p.server === g.run?.ice?.server },
    on: { fullBreak: g => g.trashMany(g.runner.deck.slice(0, 2), C) },
  },
}
