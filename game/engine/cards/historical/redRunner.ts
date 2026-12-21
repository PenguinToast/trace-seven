import { type CardContext, type Definition, type Game, type Piece, type Flow, duringRun } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { boardCosts, describe, preventDamage } from '../../actionTerms.ts'
import { needUnused, needEncounter } from '../../activated.ts'
import { cardName, joinMessages, labeled, msg, opaque, serverName } from '../../messages.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { printed } from '../../pieces.ts'
import { accessCardDisplay } from '../../projection.ts'
import { needClicks, needPayment } from '../../requirements.ts'
import { toolBreak } from '../../breakers.ts'
import {
  R,
  C,
  amounts,
  defineInstall,
  searchAndInstall,
  needFirstAction,
  needAllCentrals,
  resolveTrace,
} from '../shared/events.ts'
import { click, gain, ice, source } from '../shared/gateway.ts'
import { money, paid, pay, place, turn, derez } from '../shared/rig.ts'
import { markDerezzed } from '../shared/extras.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { addCounters } from '../shared/counters.ts'
import { expose } from '../shared/expose.ts'
import { swapIce } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
type Amount = CardContext & { n: number }
const trash = msg('Trash this card')
const missing = msg('No eligible installed card')
const tags = (g: Game) => g.runner.tags + g.mod('additionalTags')
const mark = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}
const programs = (g: Game) => g.rig.filter(t => printed(t)?.type === 'program')
const boost = (id: string, condition: (g: Game) => boolean): Definition => ({
  play: runOn(id),
  when: { runStart: source },
  on: {
    runStart: function* (g) {
      if (condition(g)) {
        for (const t of g.rig) if (g.subtype(t, 'icebreaker')) g.run!.flags['envelope:' + t.uid] = 1
      }
    },
  },
  mod: { strength: (g, p, t) => (source(g, p) && t && g.run!.flags['envelope:' + t.uid] ? 2 : 0) },
})
const randomHQ = (g: Game, n: number, actor: 'runner' | 'corp') => {
  const cards = g.corp.hand.slice(),
    chosen: Piece[] = []
  while (cards.length && chosen.length < n) chosen.push(cards.splice(g.random(cards.length), 1)[0])
  return g.trashMany(chosen, actor)
}
type Batch = CardContext & { left: Piece[] }
const derezRemaining = function* ({ g, p, left }: Batch): Flow {
  if (!left.length) return
  const [t, ...rest] = left
  const proceed = p.marks.leave ? leave : exploitEnd
  return yield* proceed.resolve({ g, p, left: rest }, g.emit('derez', t))
}
const exploitEnd = cardRule('exploit', derezRemaining, child => child.event === 'derez')
const leave = cardRule('leave_no_trace', derezRemaining, child => child.event === 'derez')
const derezGroup = function* (g: Game, p: Piece, left: Piece[]): Flow {
  for (const t of left) markDerezzed(g, t, p)
  return yield* derezRemaining({ g, p, left })
}
const exploit = selectCards(
  'exploit',
  ({ g, p }: CardContext) => ({
    side: R,
    focus: p,
    count: 3,
    pieces: ice(g).filter(t => t.rezzed),
    optional: true,
    prompt: msg('Derez'),
    verb: 'Derez',
  }),
  ({ g, p }, cards) => derezGroup(g, p, cards),
)
const hunt = runOn('spot_the_prey')
const spotted = cardRule(
  'spot_the_prey',
  ({ g, p }: CardContext) => hunt(g, p),
  child => child.mechanic === 'expose' || child.event === 'expose',
)
const spot = ask(
  { card: 'spot_the_prey', choose: 'root' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Expose'),
      g.installed(C).filter(t => !t.rezzed && !t.faceup && t.card.type !== 'ice' && !g.mod('noExpose', t)),
      false,
      p,
    ),
  ({ g, p }, t) => (t ? spotted.resolve({ g, p }, expose(g, p, t)) : hunt(g, p)),
)
const bio = ask(
  { card: 'bio_modeled_network', choose: 'prevent-net' },
  ({ g, p }: CardContext) =>
    g.yes(
      R,
      { prompt: cardName(p), yesTerms: preventDamage(g.flags['damage:net'] - 1, { cost: trash }) },
      p,
      'preventDamage',
    ),
  function* ({ g, p }, yes) {
    if (yes) {
      g.flags['damage:net'] = 1
      return yield* g.trashAsCost(p)
    }
  },
)
const implant = ask(
  { card: 'severnius_stim_implant', choose: 'server' },
  ({ g, p }: Amount) =>
    g.choose(
      R,
      msg('Choose a server'),
      ['hq', 'rd'].map((value, i) => ({ value, ...labeled(i ? msg('R&D') : msg('HQ')) })),
      p,
    ),
  ({ g, p, n }, i) => g.makeRun(i ? 'rd' : 'hq', p, { flags: { [i ? 'access:rd' : 'access:hq']: Math.floor(n / 2) } }),
)
const severnius = cardRule('severnius_stim_implant', implant, child => child.trash)
const sever = selectCards(
  'severnius_stim_implant',
  ({ g, p, n }: Amount) => ({
    side: R,
    focus: p,
    count: n,
    pieces: g.runner.hand,
    verb: 'Trash',
    purpose: 'trash',
    prompt: msg('Trash'),
  }),
  ({ g, p }, cards) => severnius.resolve({ g, p, n: cards.length }, g.trashMany(cards, R)),
)
const stim = ask(
  { card: 'severnius_stim_implant', choose: 'number' },
  ({ g, p }: CardContext) => {
    const offers = suggestAmount(amounts(g.runner.hand.length).slice(2), 2, n =>
      joinMessages([msg('Trash {0} cards from your grip', n), msg('Access {0}', opaque('+' + Math.floor(n / 2)))]))
    return g.choose(R, msg('Trash'), offers, p)
  },
  ({ g, p }, i) => sever({ g, p, n: i + 2 }),
)
const vengeance = cardRule(
  'clan_vengeance',
  ({ g, n }: Amount) => randomHQ(g, n, R),
  child => child.trash,
)
type Watch = Amount & { seen: Piece[] }
const surveillanceTargets = ({ g, seen }: Watch) => {
  const s = g.servers.find(site => site.id === g.run!.server)
  const center = s?.id === 'hq' ? g.corp.hand : s?.id === 'rd' ? g.corp.deck : []
  return {
    root: [...(s?.root ?? []), ...(s?.id === 'archives' ? g.corp.discard : [])].filter(q => !seen.includes(q)),
    hidden: center.filter(q => !seen.includes(q)),
  }
}
const watched = ask(
  { card: 'counter_surveillance', choose: 'access' },
  (data: Watch) => {
    const { g, p } = data,
      { root, hidden } = surveillanceTargets(data)
    return g.choose(
      R,
      msg('Access'),
      [
        ...root.map(t => {
          const display = accessCardDisplay(g, t)
          // Keep the slot for installed copies and the UID as the sole choice
          // identity so saved decisions retain their original keys.
          const label = t.zone === 'installed' && 'id' in display
            ? joinMessages([display.labelMessage, g.hiddenMessage(t)]) : display.labelMessage
          return { value: t.uid, ...labeled(label) }
        }),
        ...(hidden.length ? [{ value: 'hidden', ...labeled(g.run!.server === 'hq' ? msg('HQ') : msg('R&D')) }] : []),
      ],
      p,
    )
  },
  function* (data, i): Flow {
    const { g, p, n, seen } = data,
      { root, hidden } = surveillanceTargets(data)
    const t = root[i] || hidden[g.run!.server === 'hq' ? g.random(hidden.length) : 0]
    if (t) return yield* counter.resolve({ g, p, n: n - 1, seen: [...seen, t] }, g.access(t))
  },
)
function* watchNext(data: Watch): Flow {
  if (!data.n) return
  const { root, hidden } = surveillanceTargets(data)
  if (root.length || hidden.length) return yield* watched(data)
}
const count = ask(
  { card: 'counter_surveillance', choose: 'count' },
  // The tag-sized payment has already resolved. Extra accesses cost nothing here.
  ({ g, p, n }: Amount) => g.choose(R, msg('Access'), suggestAmount(amounts(n), n, i => msg('Access {0}', i)), p),
  function* ({ g, p }, n) {
    if (g.run!.server === 'archives') for (const t of g.corp.discard) g.turnFace(t, true)
    return yield* watchNext({ g, p, n, seen: [] })
  },
)
const surveillance = ask(
  { card: 'counter_surveillance', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })),
      p,
    ),
  ({ g, p }, i) => g.makeRun(g.servers[i].id, p, { persistent: [p] }),
)
const counter = cardRule(
  'counter_surveillance',
  function* (data: CardContext | Amount | Watch): Flow {
    if ('seen' in data) return yield* watchNext(data)
    if ('n' in data) {
      if (!data.g.run!.flags.noAccess) return yield* count(data)
      return
    }
    return yield* surveillance(data)
  },
  {
    owns: child => child.access || child.paying || child.trash,
    allows: (child, data) => ('seen' in data ? child.access : 'n' in data ? child.paying : child.trash),
  },
)
const second = ask(
  { card: 'mobius', choose: 'again' },
  ({ g, p }: CardContext) => g.yes(R, msg('Run R&D again?'), p),
  function* ({ g, p }, yes) {
    if (yes) return yield* g.makeRun('rd', p, { flags: { second: 1 } })
  },
)
const secretary = selectCards(
  'customized_secretary',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Host'),
    pieces: g.runner.deck.slice(0, 5).filter(t => t.card.type === 'program'),
    count: 5,
    optional: true,
    verb: 'Host',
    focus: p,
  }),
  function* ({ g, p }, cards) {
    for (const q of cards) g.host(p, q)
    g.shuffle(R)
  },
)
const hire = defineInstall('customized_secretary', R, ({ g, p }: CardContext) => ({
  cards: g.hosted(p),
  source: p,
  optional: false,
}))
const candidates = (g: Game, p: Piece) =>
  ice(g).filter(t => t.rezzed && t.marks.iceRezzedTurn === g.serial && (t.card.cost || 0) <= money(g, p))
const switchOff = cardRule(
  'rubicon_switch',
  ({ g, t, p }: Target) => derez(g, t, p),
  child => child.paying,
)
const flip = ask(
  { card: 'rubicon_switch', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Derez'), candidates(g, p), false, p),
  function* ({ g, p }, t) {
    if (t) return yield* switchOff.resolve({ g, p, t }, pay(g, p, t.card.cost || 0))
  },
)
const inform = ask(
  { card: 'aeneas_informant', choose: 'reveal' },
  ({ g, p, t }: Target) =>
    g.yes(R, { prompt: cardName(t), yesTerms: { effect: msg('Gain {0}₡', 1), cost: msg('Reveal') } }, p),
  function* ({ g, p, t }, yes) {
    if (yes) {
      g.revealCards(C, [t], { by: p })
      g.gain(R, 1, p)
    }
  },
)
const rosetta = searchAndInstall('rosetta_2_0', ({ g, p, old }: CardContext & { old: Piece }) => ({
  source: p,
  discount: old.card.cost || 0,
  cards: g.runner.deck.filter(t => t.card.type === 'program' && !g.subtype(t, 'virus')),
}))
const swap = ask(
  { card: 'rosetta_2_0', choose: 'remove' },
  ({ g, p }: CardContext) => g.pick(R, msg('Remove from game'), programs(g), false, p),
  function* ({ g, p }, t) {
    if (t) {
      g.removeFromGame(t)
      return yield* rosetta({ g, p, old: t })
    }
  },
)
const matrix = toolBreak(
  msg('Break 1'),
  1,
  msg('Lose 1 click'),
  function* (g, p) {
    g.changeClicks(R, -1, p)
  },
  {
    target: (g, p) => (g.run?.ice && g.strength(p) >= g.strength(g.run.ice) ? undefined : msg('Insufficient strength')),
    cost: g => needClicks(1, g.runner.clicks),
  },
)
const processor = cardRule(
  'dedicated_processor',
  function* ({ g, t }: Target) {
    g.boost(t, 4)
  },
  child => child.paying,
)
const dadiana = cardRule(
  'dadiana_chacon',
  ({ g, p }: CardContext) => g.damage(3, 'meat', p),
  child => child.trash,
)
const alice = ask(
  { card: 'alice_merchant_clan_agitator', choose: 'discard' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash'), g.corp.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t) {
    if (t) return yield* g.trashMany([t], C)
  },
)
const mercs = cardRule(
  'jarogniew_mercs',
  function* ({ g, p }: CardContext) {
    g.loadCounters(p, 'power', tags(g) + 3, 'install')
  },
  child => child.tag,
)
const guard = ask(
  { card: 'jarogniew_mercs', choose: 'prevent-meat' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      Array.from({ length: Math.min(p.counters.power, g.flags['damage:meat']) + 1 }, (_, value) => ({
        value,
        ...labeled(value ? msg('Prevent {0}', value) : msg('Decline')),
        ...(value > 0 && {
          terms: preventDamage(value, {
            cost: msg('{0} power', value),
            ...(value === p.counters.power && { detail: trash }),
          }),
        }),
      })),
      p,
      'preventDamage',
    ),
  function* ({ g, p }, n) {
    if (n) {
      g.flags['damage:meat'] -= n
      if (!addCounters(g, p, 'power', -n)) return yield* g.trash(p)
    }
  },
)
const bag = cardRule(
  'bug_out_bag',
  ({ g, p }: CardContext) => g.trash(p),
  child => child.draw,
)
const mars = cardRule(
  'mars_for_martians',
  function* ({ g, p }: CardContext) {
    g.gain(R, tags(g), p)
  },
  child => child.draw,
)
const reclaim = selectCards(
  'rip_deal',
  ({ g, p, n }: Amount) => ({
    side: R,
    focus: p,
    count: n,
    pieces: g.runner.discard,
    verb: 'Select',
    prompt: msg('Add to grip'),
  }),
  function* ({ g }, cards) {
    for (const t of cards) g.move(t, 'hand')
  },
)
const rip = ask(
  { card: 'rip_deal', choose: 'recover' },
  ({ g, p, n }: Amount) => g.yes(R, msg('Return {0} from the heap instead of accessing HQ?', n), p),
  function* ({ g, p, n }, yes) {
    if (yes) {
      g.run!.flags.skipHQCards = 1
      return yield* reclaim({ g, p, n })
    }
  },
)
const bloo = ask(
  { card: 'bloo_moose', choose: 'remove' },
  ({ g, p }: CardContext) => g.pick(R, msg('Remove from game'), g.runner.discard, true, p),
  function* ({ g, p }, t) {
    if (t) {
      g.removeFromGame(t)
      g.gain(R, 2, p)
    }
  },
)
const mining = ask(
  { card: 'mining_accident', choose: 'pay' },
  ({ g, p }: CardContext) =>
    g.yes(C, { prompt: cardName(p), yes: msg('Pay {0}₡', 5), no: msg('{0} bad publicity', 1) }, p),
  ({ g }, yes) => (yes ? g.fund(C, 5) : g.badPublicity(1)),
)
const respiro = cardRule(
  'respirocytes',
  function* ({ g, p }: CardContext) {
    if (addCounters(g, p, 'power') >= 3) return yield* g.trash(p)
  },
  child => child.draw,
)
const armory = cardRule(
  'salvaged_vanadis_armory',
  ({ g }: CardContext) => g.trashMany(g.corp.deck.slice(0, g.flags.damagePoints), C),
  child => child.trash,
)
const wound = (g: Game) => (g.flags['damage:net'] ? 'damage:net' : 'damage:core')
const caldera = ask(
  { card: 'caldera', choose: 'prevent-net-core' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      Array.from({ length: Math.min(Math.floor(money(g, p) / 3), g.flags[wound(g)]) + 1 }, (_, value) => ({
        value,
        ...labeled(value ? msg('Prevent {0}', value) : msg('Decline')),
        ...(value > 0 && { terms: preventDamage(value, { cost: msg('{0}₡', value * 3) }) }),
      })),
      p,
      'preventDamage',
    ),
  function* ({ g, p }, n) {
    if (n) {
      g.flags[wound(g)] -= n
      return yield* pay(g, p, n * 3)
    }
  },
)
const diana = cardRule(
  'dianas_hunt',
  function* ({ g, t }: Target) {
    if (t.zone === 'installed') g.run!.flags['hunt:' + t.uid] = 1
  },
  child => child.install,
)
const pursuit = ask(
  { card: 'dianas_hunt', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Install a program from your grip'),
      g.runner.hand.filter(t => t.card.type === 'program' && g.canInstall(t, Infinity)),
      true,
      p,
      { installDiscount: Infinity },
    ),
  function* ({ g, p }, t) {
    if (t) return yield* diana.resolve({ g, p, t }, g.install(t, undefined, Infinity))
  },
)
const reshape = selectCards(
  'reshape',
  ({ g, p }: CardContext) => ({
    side: R,
    focus: p,
    count: 2,
    pieces: ice(g).filter(t => !t.rezzed),
    verb: 'Select',
    prompt: msg('Choose ice'),
  }),
  function* ({ g }, [a, b]) {
    if (b) swapIce(g, a, b, R)
  },
)
const empty = (g: Game, p: Piece) => !g.runner.hand.length && !needUnused(g, p)
const less = (g: Game) =>
  1 + (g.flags.blackHat || 0) + g.run!.extra + (g.run!.flags['access:hq'] || 0) + g.mod('access', undefined, R)
const debtor = (g: Game, p: Piece) => dadiana.resolve({ g, p }, g.trash(p))
const mayReactOutsideArchives = (g: Game, _p: Piece, t?: Piece) =>
  !t || !g.accessedInArchives(t)
export const redRunner: Record<string, Definition> = {
  pushing_the_envelope: boost('pushing_the_envelope', g => g.runner.hand.length <= 2),
  lean_and_mean: boost('lean_and_mean', g => programs(g).length <= 3),
  maw: {
    mod: { mu: () => 2 },
    couldReact: { accessEnd: mayReactOutsideArchives },
    when: { accessEnd: (g, p, t) => !!t && !g.accessedInArchives(t) && !needUnused(g, p) },
    on: {
      accessEnd: function* (g, p, accessed) {
        mark(g, p)
        const hq = g.corp.hand
        if (!hq.length) return
        const target = hq[g.random(hq.length)]
        return yield* g.trashMany([target], C, target === accessed ? 'faceup' : undefined)
      },
    },
  },
  the_archivist: {
    mod: { link: () => 1 },
    when: { score: (g, _p, t) => !!t && ['security', 'initiative'].some(k => g.subtype(t, k)) },
    on: { score: resolveTrace({ print: 'the_archivist' }, 1) },
    traces: {
      play: { consequenceMessage: msg('No effect'), success: function* () {}, failure: g => g.badPublicity(1) },
    },
  },
  exploit: { playRestriction: needAllCentrals, play: (g, p) => exploit({ g, p }) },
  spot_the_prey: { play: (g, p) => spot({ g, p }) },
  bio_modeled_network: {
    paidPrevention: true,
    when: { beforeDamage: g => g.flags['damage:net'] > 1 },
    on: { beforeDamage: (g, p) => bio({ g, p }) },
  },
  network_exchange: { mod: { outerIceTax: () => 1 } },
  mad_dash: {
    play: runOn('mad_dash'),
    when: { steal: source, runEnd: source },
    on: {
      steal: function* (g) {
        g.run!.flags.dash = 1
      },
      runEnd: function* (g, p) {
        if (g.run!.flags.dash) g.addToScore(p, R, 1)
        else return yield* g.damage(1, 'meat', p)
      },
    },
  },
  severnius_stim_implant: {
    abilities: click(
      msg('Run HQ or R&D'),
      msg('Run'),
      // Only the click is a cost. With fewer than two cards, resolve the
      // trash instruction as far as possible, then run (CR 1.2.4, 1.15.2e).
      (g, p) => g.cardPoolVersion >= 7 && g.runner.hand.length < 2
        ? sever({ g, p, n: 2 }) : stim({ g, p }),
      g => (g.cardPoolVersion < 7 && g.runner.hand.length < 2 ? msg('Requires 2 cards in grip') : undefined),
    ),
  },
  clan_vengeance: {
    on: { damage: place(1) },
    abilities: paid(
      publicQuote((_g, p) => ({ effect: msg('Trash {0} from HQ', p.counters.power || 0), cost: trash })),
      (g, p) => vengeance.resolve({ g, p, n: p.counters.power || 0 }, g.trashAsCost(p)),
    ),
  },
  counter_surveillance: {
    abilities: click({ ...boardCosts.trash, effect: msg('Make a run') }, msg('Run'), (g, p) =>
      counter.resolve({ g, p }, g.trashAsCost(p)),
    ),
    persistent: { on: ['replaceBreach'] },
    when: { replaceBreach: (g, p) => source(g, p) && !g.run!.flags.noBreach },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        const n = tags(g)
        if (n && money(g, p) >= n) return yield* counter.resolve({ g, p, n }, pay(g, p, n))
      },
    },
  },
  mobius: {
    play: runAt('rd'),
    when: {
      runEnd: (g, p) => source(g, p) && g.run!.server === 'rd' && g.run!.successful && !g.run!.flags.second,
      success: (g, p) => source(g, p) && g.run!.server === 'rd' && !!g.run!.flags.second,
    },
    on: { runEnd: (g, p) => second({ g, p }), success: gain(4) },
  },
  los_data_hijacker: {
    tracksFirstIceRez: true,
    when: { rez: (_g, _p, t) => t?.card.type === 'ice' && t.marks.iceRez === 1 },
    on: { rez: gain(2) },
  },
  system_seizure: { mod: { firstBoostLasts: () => 1 } },
  customized_secretary: {
    hosts: { side: R, installed: false, accepts: t => t.type === 'program' },
    install: function* (g, p) {
      g.revealCards(R, g.runner.deck.slice(0, 5), { by: p })
      return yield* secretary({ g, p })
    },
    abilities: click(
      msg('Install a hosted program'),
      msg('Install'),
      (g, p) => hire({ g, p }),
      (g, p) => (g.hosted(p).some(t => g.canInstall(t)) ? undefined : missing),
    ),
  },
  build_script: {
    play: function* (g, p) {
      g.gain(R, 1, p)
      return yield* g.draw(R, 2)
    },
  },
  rubicon_switch: {
    tracksRezTurn: true,
    abilities: click(
      describe(msg('Derez'), { effect: msg('Derez'), ...boardCosts.rez }),
      undefined,
      (g, p) => flip({ g, p }),
      (g, p) => needUnused(g, p) ?? (!candidates(g, p).length ? missing : undefined),
    ),
  },
  aeneas_informant: {
    runnerPayoff: { credits: true },
    couldReact: { accessEnd: mayReactOutsideArchives },
    when: { accessEnd: (g, _p, t) => !!t && t.card.trash != null && !g.accessedInArchives(t) },
    on: { accessEnd: (g, p, t) => inform({ g, p, t: t! }) },
  },
  rosetta_2_0: {
    abilities: click(
      describe(msg('Install a program'), { effect: msg('Install a program'), ...boardCosts.removeProgram }),
      msg('Install'),
      (g, p) => swap({ g, p }),
      g => (programs(g).length ? undefined : missing),
    ),
  },
  adjusted_matrix: {
    requiresRigHost: true,
    attachesTo: has => has('icebreaker'),
    mod: { 'subtype:ai': (_g, p, t) => +(!!t && p.host === t) },
    grantHost: matrix,
  },
  dedicated_processor: {
    requiresRigHost: true,
    attachesTo: has => has('icebreaker') && !has('ai'),
    grantHost: paid(
      { effect: msg('+{0} strength', 4), cost: msg('{0}₡', 2) },
      (g, p) => processor.resolve({ g, p, t: p }, pay(g, p, 2)),
      (g, p) => needEncounter(g) ?? needPayment(g, R, 2, 'ability', p),
    ),
  },
  dadiana_chacon: {
    when: { turnStart: g => g.active === R && g.runner.credits < 6 },
    on: { turnStart: gain(1), noCredits: debtor },
    install: function* (g, p) {
      if (!g.runner.credits) return yield* debtor(g, p)
    },
  },
  alice_merchant_clan_agitator: {
    when: { success: g => g.run!.server === 'archives' && g.flags['success:archives'] === 1 },
    on: { success: (g, p) => alice({ g, p }) },
  },
  jarogniew_mercs: {
    mod: { corpCannotTrash: (g, p, t) => +(p === t && g.rig.some(q => q !== p && printed(q)?.type === 'resource')) },
    install: (g, p) => mercs.resolve({ g, p }, g.tag(1, false, p)),
    paidPrevention: true,
    when: { beforeDamage: (g, p) => g.flags['damage:meat'] > 0 && p.counters.power > 0 },
    on: { beforeDamage: (g, p) => guard({ g, p }) },
  },
  maui: {
    mod: { mu: () => 2 },
    recurringAmount: g => ice(g).filter(t => t.server === 'hq').length,
    creditFor: g => duringRun(g) && g.run!.server === 'hq',
  },
  bug_out_bag: {
    runnerPayoff: { draw: true },
    variableInstall: { heading: msg('Power counters'),
      suggested: (g, max) => Math.max(0, Math.min(max, g.handSize(R), g.runner.deck.length)) },
    cost: (_g, p) => p.marks.x || 0,
    install: function* (g, p) {
      g.loadCounters(p, 'power', p.marks.x || 0, 'install')
    },
    when: { turnEnd: g => g.active === R && !g.runner.hand.length },
    on: { turnEnd: (g, p) => bag.resolve({ g, p }, g.draw(R, p.counters.power || 0)) },
  },
  keros_mcintyre: {
    runnerPayoff: { credits: true },
    tracksRunnerDerez: true,
    when: { derez: (g, p, t) => t?.card.type === 'ice' && t.marks.runnerDerez === 1 && !needUnused(g, p) },
    on: {
      derez: function* (g, p) {
        mark(g, p)
        g.gain(R, 2, p)
      },
    },
  },
  daredevil: {
    runnerPayoff: { draw: true },
    mod: { mu: () => 2 },
    when: { runStart: (g, p) => !needUnused(g, p) && ice(g).filter(t => t.server === g.run!.server).length >= 2 },
    on: {
      runStart: function* (g, p) {
        mark(g, p)
        return yield* g.draw(R, 2)
      },
    },
  },
  mars_for_martians: {
    runnerPayoff: { draw: true, credits: true },
    playRestriction: needFirstAction,
    play: (g, p) =>
      mars.resolve(
        { g, p },
        g.draw(R, g.rig.filter(t => printed(t)?.type === 'resource' && g.subtype(t, 'clan')).length),
      ),
  },
  leave_no_trace: {
    play: runOn('leave_no_trace'),
    when: { rez: (g, p, t) => source(g, p) && t?.card.type === 'ice', runEnd: source },
    on: {
      rez: function* (g, _p, t) {
        g.run!.flags['trace:' + t!.uid] = 1
      },
      runEnd: function* (g, p) {
        p.marks.leave = 1
        return yield* derezGroup(
          g,
          p,
          ice(g).filter(t => t.rezzed && g.run!.flags['trace:' + t.uid]),
        )
      },
    },
  },
  rip_deal: {
    usesAccessQuota: true,
    play: runAt('hq'),
    when: {
      accessCount: (g, p) => source(g, p) && g.run!.server === 'hq' && less(g) > 0 && !!g.runner.discard.length,
      runEnd: source,
    },
    on: {
      accessCount: (g, p) => rip({ g, p, n: less(g) }),
      runEnd: function* (g, p) {
        g.removeFromGame(p)
      },
    },
  },
  bloo_moose: {
    runnerPayoff: { credits: true },
    ...turn((g, p) => bloo({ g, p })),
  },
  mining_accident: {
    playRestriction: g =>
      ['rd', 'hq', 'archives'].some(s => g.flags['success:' + s]) ? undefined : msg('Successful run'),
    play: function* (g, p) {
      g.removeFromGame(p)
      return yield* g.money(C) >= 5 ? mining({ g, p }) : g.badPublicity(1)
    },
  },
  respirocytes: {
    runnerPayoff: { draw: true },
    install: (g, p) => g.damage(1, 'meat', p),
    when: { noGrip: empty, turnStart: empty },
    on: {
      noGrip: function* (g, p) {
        mark(g, p)
        return yield* respiro.resolve({ g, p }, g.draw(R, p.id === 'reboot_respirocytes' ? 2 : 1))
      },
      turnStart: function* (g, p) {
        mark(g, p)
        return yield* respiro.resolve({ g, p }, g.draw(R, p.id === 'reboot_respirocytes' ? 2 : 1))
      },
    },
  },
  salvaged_vanadis_armory: {
    tracksDamagePoints: true,
    abilities: paid(
      publicQuote(g => ({ cost: trash, effect: msg('Trash {0} from R&D', g.flags.damagePoints || 0) })),
      (g, p) => armory.resolve({ g, p }, g.trashAsCost(p)),
      g => (g.flags.damageWindow ? undefined : msg('Only after suffering damage')),
    ),
  },
  caldera: {
    paidPrevention: true,
    when: { beforeDamage: (g, p) => g.flags[wound(g)] > 0 && money(g, p) >= 3 },
    on: { beforeDamage: (g, p) => caldera({ g, p }) },
  },
  dianas_hunt: {
    play: runOn('dianas_hunt'),
    when: { encounter: source, runEnd: source },
    on: {
      encounter: (g, p) => pursuit({ g, p }),
      runEnd: g =>
        g.trashMany(
          programs(g).filter(t => g.run!.flags['hunt:' + t.uid]),
          R,
        ),
    },
  },
  reshape: { play: (g, p) => reshape({ g, p }) },
  dummy_box: { protectRigFromGrip: true },
  corporate_defector: {
    tracksBasicDraw: true,
    when: { cardDrawn: (g, _p, t) => t?.owner === C && g.flags.basicCorpDraw === g.flags['draw:corp'] },
    on: {
      cardDrawn: function* (g, p, t) {
        g.revealCards(C, [t!], { by: p })
      },
    },
  },
}
