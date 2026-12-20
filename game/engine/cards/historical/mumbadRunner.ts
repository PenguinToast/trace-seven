import { cardPool } from '../../cardPool.ts'
import {
  type CardContext,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
  abilityMode,
  historicalModes,
  choosePrints,
  duringRun,
  registry,
} from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { preventDamage } from '../../actionTerms.ts'
import { activated, needRun, needCounter, needOwnTurn, needUnused } from '../../activated.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { subtypeName } from '../../gameplayMessages.ts'
import * as L from '../../logMessages.ts'
import { forfeit } from '../../agenda.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { R, C, searchAndInstall, defineInstall, needFirstAction } from '../shared/events.ts'
import { click, gain, ice, ownerTurn, source } from '../shared/gateway.ts'
import { derez, firstHQ, money, paid, pay, place, turn } from '../shared/rig.ts'
import { bypass, replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'
import { selectCards } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card')
const unavailable = msg('No eligible installed card')
const copies = (g: Game, p: Piece) => g.rig.filter(t => t.faceup && t.id === p.id).length
const mark = (g: Game, p: Piece) => {
  p.marks.used = g.serial
}
const damage = (g: Game, types: string[]) => types.map(k => 'damage:' + k).find(k => g.flags[k] > 0)
const amok = ask(
  { card: 'run_amok', choose: 'trash-ice' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose ice'),
      ice(g).filter(t => g.run!.flags['freshRez:' + t.uid]),
      false,
      p,
      { purpose: 'trash' },
    ),
  function* ({ g }, t) {
    if (t) return yield* g.trash(t)
  },
)
const ramDamage = (g: Game) => damage(g, ['core', 'net'])
const ramTrash = cardRule(
  'ramujan_reliant_550_bmi',
  ({ g, n }: CardContext & { n: number }) => g.trashMany(g.runner.deck.slice(0, n), R),
  child => child.trash,
)
const ram = ask(
  { card: 'ramujan_reliant_550_bmi', choose: 'prevent-net-or-core' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      Array.from({ length: Math.min(copies(g, p), g.flags[ramDamage(g)!]) + 1 }, (_, value) => ({
        value,
        ...labeled(value ? msg('Prevent {0}', value) : msg('Decline')),
        ...(value > 0 && {
          terms: preventDamage(value, { cost: trash, detail: msg('Trash {0} from the stack', value) }),
        }),
      })),
      p,
      'preventDamage',
    ),
  function* ({ g, p }, n) {
    if (n) {
      g.flags[ramDamage(g)!] -= n
      return yield* ramTrash.resolve({ g, p, n }, g.trashAsCost(p))
    }
  },
)
const maya = ask(
  { card: 'maya', choose: 'bottom' },
  ({ g, p, t }: Target) =>
    g.yes(R, { prompt: cardName(t), yesTerms: { effect: msg('Bottom of R&D'), detail: msg('Take 1 tag') } }, p),
  function* ({ g, p, t }, yes) {
    if (yes) {
      mark(g, p)
      placeOnDeck(g, t, 'bottom', R)
      return yield* g.tag(1)
    }
  },
)
const types = (g: Game) => cardPool(g).subtypes
  .filter(k => !['barrier', 'code gate', 'sentry'].includes(k))
  .sort()
const pancha = ask(
  { card: 'panchatantra', choose: 'subtype' },
  ({ g, p }: Target) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'decline', ...labeled(msg('Decline')) },
        ...types(g).map(value => ({ value, ...labeled(subtypeName(value)) })),
      ],
      p,
    ),
  function* ({ g, p, t }, i) {
    if (i) {
      mark(g, p)
      const subtype = types(g)[i - 1]
      g.run!.flags['runType:' + subtype + ':' + t.uid] = 1
      g.log(L.source(p, cardName(t), subtypeName(subtype)))
    }
  },
)
const artist = cardRule(
  'artist_colony',
  searchAndInstall('artist_colony', ({ g, p }: CardContext) => ({ cards: g.runner.deck, source: p })),
  child => child.event === 'runnerForfeit',
)
const needAgenda = (g: Game) => (g.runner.scored.length ? undefined : msg('Forfeit an agenda'))
const artistCost = ask(
  { card: 'artist_colony', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(R, msg('Forfeit an agenda'), g.runner.scored, false, p, { purpose: 'forfeit' }),
  function* (data, t) {
    if (t) return yield* artist.resolve(data, forfeit(data.g, t))
  },
)
const uniEnd = cardRule(
  'chatterjee_university',
  function* ({ g, p }: CardContext) {
    if (p.counters.power) addCounters(g, p, 'power', -1)
  },
  child => child.install,
)
const university = ask(
  { card: 'chatterjee_university', choose: 'program' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Install a program from your grip'),
      g.runner.hand.filter(t => t.card.type === 'program' && g.canInstall(t, p.counters.power || 0)),
      false,
      p,
      { installDiscount: p.counters.power || 0 },
    ),
  function* (data, t) {
    if (t) return yield* uniEnd.resolve(data, data.g.install(t, undefined, data.p.counters.power || 0))
  },
)
const power = click(msg('+1 power'), undefined, place(1))
const selectServer = (id: string, optional: boolean, turnOnly = false) =>
  ask(
    { card: id, choose: 'server' },
    ({ g, p }: CardContext) =>
      g.choose(
        R,
        msg('Choose a server'),
        [
          ...g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })),
          ...(optional ? [{ value: 'skip', ...labeled(msg('Decline')) }] : []),
        ],
        p,
      ),
    function* ({ g, p }, i) {
      const s = g.servers[i]
      if (s) {
        p.marks['server:' + s.id] = turnOnly ? g.serial : 1
        g.log(L.source(p, serverName(s.label)))
      }
    },
  )
const diwan = selectServer('diwan', false)
const patron = selectServer('patron', true, true)
const blocked = (g: Game) => !!g.run?.flags.noBreach
const replace = (site: string, fx: Effect): Definition => ({
  play: runAt(site),
  when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === site },
  on: {
    replaceBreach: function* (g, p) {
      if (blocked(g)) return
      replaceBreach(g, p)
      return yield* fx(g, p)
    },
  },
})
const cbi = selectCards(
  'cbi_raid',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Apply order'),
    pieces: g.corp.hand,
    count: g.corp.hand.length,
    verb: 'Apply order',
    purpose: 'order',
    focus: p,
  }),
  function* ({ g }, cards) {
    for (const t of cards.reverse()) placeOnDeck(g, t, 'top', C)
  },
)
const graffiti = ask(
  { card: 'political_graffiti', choose: 'agenda' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose an agenda'), g.corp.scored, false, p),
  function* ({ g, p }, t) {
    if (t) g.host(t, p)
  },
)
const nero = ask(
  { card: 'nero_severn_information_broker', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out before the next subroutine?'), p),
  function* ({ g, p }, yes) {
    if (yes) {
      mark(g, p)
      return yield* g.jackOut()
    }
  },
)
type Top = CardContext & { cards: Piece[] }
const orderSelection = ({ g, p, cards }: Top) => ({
  side: 'runner' as const,
  focus: p,
  prompt: msg('Apply order'),
  verb: 'Apply order',
  purpose: 'order' as const,
  count: cards.length,
  pieces: cards.filter(q => g.runner.deck.includes(q)),
  fromTop: cards,
})
function* orderStack({ g }: Top, chosen: Piece[]) {
  const rest = g.runner.deck.filter(t => !chosen.includes(t))
  g.runner.deck.splice(0, g.runner.deck.length, ...chosen, ...rest)
}
const cameraOrder = selectCards('spy_camera', orderSelection, orderStack, 'order-stack')
const camera = cardRule(
  'spy_camera',
  function* ({ g }: CardContext) {
    g.lookAtTop(C, g.corp.deck.slice(0, 1), { side: R })
  },
  child => child.trash,
)
const operate = cardRule(
  'political_operative',
  function* ({ g, p, t, paid }: Target & { paid: boolean }): Flow {
    if (paid) {
      if (t.zone === 'installed') return yield* g.trash(t)
    } else return yield* operate.resolve({ g, p, t, paid: true }, g.trashAsCost(p))
  },
  (child, data) => (data.paid ? child.trash : child.paying),
)
const trashPrice = (g: Game, t: Piece) => Math.max(0, t.card.trash! + g.mod('trashCost', t))
const victims = (g: Game, p: Piece) =>
  g.installed(C).filter(t => t.rezzed && t.card.trash != null && trashPrice(g, t) <= money(g, p))
const operative = ask(
  { card: 'political_operative', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash'), victims(g, p), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t) {
    if (t) return yield* operate.resolve({ g, p, t, paid: false }, pay(g, p, trashPrice(g, t)))
  },
)
const costRez = (g: Game, t: Piece) => Math.max(0, (t.card.cost || 0) + g.mod('rezCost', t))
const council = cardRule(
  'councilman',
  function* ({ g, p, t, paid }: Target & { paid: boolean }): Flow {
    if (paid) {
      t.marks.noRezThrough = g.serial
      if (t.rezzed) return yield* derez(g, t)
    } else return yield* council.resolve({ g, p, t, paid: true }, g.trashAsCost(p))
  },
  (child, data) => (data.paid ? child.trash : child.paying),
)
const bribe = ask(
  { card: 'councilman', choose: 'derez' },
  ({ g, p, t }: Target) =>
    g.yes(
      R,
      { prompt: cardName(t), yesTerms: { effect: msg('Derez'), cost: msg('{0}₡', costRez(g, t)), detail: trash } },
      p,
    ),
  function* ({ g, p, t }, yes) {
    if (yes) return yield* council.resolve({ g, p, t, paid: false }, pay(g, p, costRez(g, t)))
  },
)
const entrance = cardRule(
  'making_an_entrance',
  selectCards('making_an_entrance', orderSelection, orderStack, 'order-stack'),
  child => child.trash,
)
const enter = selectCards(
  'making_an_entrance',
  ({ cards, p }: Top) => ({
    side: R,
    focus: p,
    prompt: msg('Trash'),
    verb: 'Trash',
    purpose: 'trash',
    count: cards.length,
    pieces: cards,
    optional: true,
    fromTop: cards,
  }),
  function* ({ g, p, cards }, chosen) {
    return yield* entrance.resolve({ g, p, cards: cards.filter(q => !chosen.includes(q)) }, g.trashMany(chosen, R))
  },
)
const slums = cardRule(
  'salsette_slums',
  function* ({ g, p, t }: Target) {
    mark(g, p)
    g.removeFromGame(t)
  },
  child => child.paying,
)
const party = cardRule(
  'exclusive_party',
  function* ({ g, p }: CardContext) {
    const copies = g.runner.discard.filter(t => t.id === p.id).length
    g.gain(R, copies + (p.id === 'reboot_exclusive_party' ? 1 : 0), p)
  },
  child => child.draw,
)
const hopper = cardRule(
  'sports_hopper',
  ({ g }: CardContext) => g.draw(R, 3),
  child => child.trash,
)
const bazaar = defineInstall('bazaar', R, ({ g, p, t }: Target) => ({
  source: p,
  cards: g.runner.hand.filter(q => q.id === t.id),
}))
const noble = cardRule(
  'the_noble_path',
  ({ g, p }: CardContext) => nobleRun(g, p),
  child => child.trash,
)
const nobleRun = runOn('the_noble_path')
// Older saves let either pile be empty and always accessed in random order.
// Preserve that choice through the whole sequence, including after a reload.
type SiftOrder = { ordered?: true }
const nextSift = function* ({ g, p, cards, ordered }: Top & SiftOrder): Flow {
  const rest = cards.filter(q => g.corp.hand.includes(q))
  if (!rest.length) return
  const [t] = rest.splice(!ordered ? g.random(rest.length) : 0, 1)
  return yield* sift.resolve({ g, p, cards: rest, ...(ordered && { ordered }) }, g.access(t))
}
const sift = cardRule('information_sifting', nextSift, { owns: child => child.access })
const pile = ask(
  { card: 'information_sifting', choose: 'pile' },
  ({ g, p, cards, ordered }: Top & SiftOrder) =>
    g.choose(
      R,
      msg('Choose a pile'),
      pileOrders(g, cards, ordered).map(({ pile, shuffled, length }) => {
        const value = shuffled ? 'shuffle:' + pile : pile
        const title = msg('Pile {0} · {1} cards', pile + 1, length)
        return { value, ...labeled(shuffled ? joinMessages([title, msg('Shuffle')]) : title) }
      }),
      p,
    ),
  function* ({ g, p, cards, ordered }, i) {
    const { pile, shuffled } = pileOrders(g, cards, ordered)[i]
    const chosen = pile ? g.corp.hand.filter(t => !cards.includes(t)) : cards.slice()
    if (shuffled) for (let n = chosen.length - 1; n > 0; n--) {
      const j = g.random(n + 1)
      ;[chosen[j], chosen[n]] = [chosen[n], chosen[j]]
    }
    return yield* nextSift({ g, p, cards: chosen, ...(ordered && { ordered }) })
  },
)
function pileOrders(g: Game, cards: Piece[], ordered?: true) {
  const sizes = [cards.length, g.corp.hand.length - cards.length]
  return (!ordered ? [false] : [false, true]).flatMap(shuffled =>
    sizes.flatMap((length, pile) => shuffled && length < 2 ? [] : [{ pile, shuffled, length }]))
}
const divide = selectCards(
  'information_sifting',
  ({ g, p, ordered }: CardContext & SiftOrder) => ({
    side: C,
    prompt: msg('Select cards for the first pile'),
    pieces: g.corp.hand,
    count: g.corp.hand.length - (!ordered ? 0 : 1),
    optional: true,
    minimum: !ordered ? 0 : 1,
    verb: 'Select',
    focus: p,
  }),
  function* ({ g, p, ordered }, cards) {
    return yield* pile({ g, p, cards, ...(ordered && { ordered }) })
  },
)
const runAshes = runOn('out_of_the_ashes')
const ashes = ask(
  { card: 'out_of_the_ashes', choose: 'run' },
  ({ g, p }: CardContext) => g.yes(R, msg('Remove {0} from the game to make a run?', cardName(p)), p),
  function* ({ g, p }, yes) {
    if (yes && p.zone === 'discard') {
      g.removeFromGame(p)
      return yield* runAshes(g, p)
    }
  },
)
const chela = cardRule(
  'liberated_chela',
  function* ({ g, p, corp }: CardContext & { corp: boolean }): Flow {
    if (corp) g.removeFromGame(p)
    else return yield* chelaResponse({ g, p })
  },
  (child, data) => child.event === (data.corp ? 'forfeit' : 'runnerForfeit'),
)
const chelaResponse = ask(
  { card: 'liberated_chela', choose: 'cancel' },
  ({ g, p }: CardContext) => g.pick(C, msg('Forfeit an agenda'), g.corp.scored, true, p, { purpose: 'forfeit' }),
  function* ({ g, p }, t): Flow {
    if (t) return yield* chela.resolve({ g, p, corp: true }, forfeit(g, t))
    g.addToScore(p, R, 2)
  },
)
const chelaPayment = ask(
  { card: 'liberated_chela', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(R, msg('Forfeit an agenda'), g.runner.scored, false, p, { purpose: 'forfeit' }),
  function* ({ g, p }, t) {
    if (t) return yield* chela.resolve({ g, p, corp: false }, forfeit(g, t))
  },
)
const liberate = abilityDisplay({ effect: msg('2 agenda points'), cost: msg('Forfeit an agenda') }, 5)
const identities = (g: Game) =>
  cardPool(g).all.filter(
    c =>
      c.type === 'identity' &&
      c.side === R &&
      c.faction === g.runner.identity.card.faction &&
      c.id !== g.runner.identity.id &&
      registry[c.id],
  )
const change = ask(
  { card: 'rebirth', choose: 'identity' },
  ({ g, p }: CardContext) => choosePrints(R, msg('Choose an identity'), identities(g), p),
  function* ({ g, p }, i) {
    g.removeFromGame(p)
    const previous = g.runner.identity
    g.switchIdentity(identities(g)[i].id)
    // Lingering effects belong to the Runner, even after Rebirth replaces their identity.
    for (const [key, value] of Object.entries(previous.marks)) {
      if (key.startsWith('burn:') || ['lostClicks', 'sifr', 'preventDamage', 'preventNextTag', 'shields'].includes(key))
        g.runner.identity.marks[key] = value
    }
  },
)
const guru = ask(
  { card: 'guru_davinder', choose: 'keep' },
  ({ g, p }: CardContext) => g.yes(R, { prompt: cardName(p), yes: msg('Pay {0}₡', 4), no: trash }, p),
  ({ g, p }, yes) => (yes ? pay(g, p, 4) : g.trash(p)),
)
const wheel = ask(
  { card: 'the_turning_wheel', choose: 'server' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose a server'),
      [
        { value: 'hq', mode: 'hq', ...labeled(msg('HQ')) },
        { value: 'rd', mode: 'rd', ...labeled(msg('R&D')) },
      ],
      p,
    ),
  function* ({ g, p }, i) {
    const key = i ? 'access:rd' : 'access:hq'
    addCounters(g, p, 'power', -2)
    g.run!.flags[key] = 1 + (g.run!.flags[key] || 0)
  },
)
const fear = selectCards(
  'fear_the_masses',
  ({ g, p }: CardContext) => ({
    side: R,
    focus: p,
    prompt: msg('Reveal'),
    verb: 'Reveal',
    count: g.runner.hand.length,
    optional: true,
    pieces: g.runner.hand.filter(t => t.id === p.id),
  }),
  function* ({ g, p }, cards) {
    g.revealCards(R, cards, { by: p })
    return yield* g.trashMany(g.corp.deck.slice(0, cards.length + 1), C)
  },
)
const connections = (g: Game) => g.rig.filter(t => t.card.type === 'resource' && g.subtype(t, 'connection'))
function priceRestriction(g: Game, p: Piece) {
  g.flags.cannotAdvanceNext = 1
  g.removeFromGame(p)
}
const price = ask(
  { card: 'the_price_of_freedom', choose: 'connection' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash'), connections(g), false, p, { purpose: 'trash' }),
  function* ({ g, p }, t) {
    if (t) {
      // Older games reached this decision after announcing the event.
      if (p.marks.resolving) priceRestriction(g, p)
      return yield* g.trashAsCost(t)
    }
  },
)
const aim = ask(
  { card: 'rigged_results', choose: 'bypass' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g), false, p),
  function* ({ g, p }, t) {
    if (t) {
      p.marks['target:' + t.uid] = 1
      return yield* g.makeRun(t.server!, p)
    }
  },
)
const result = cardRule(
  'rigged_results',
  function* ({ g, p, win }: CardContext & { win: boolean }) {
    if (win) return yield* aim({ g, p })
  },
  child => child.paying,
)
const bids = (n: number) => Array.from({ length: n + 1 }, (_, value) => ({ value, ...labeled(msg('{0}₡', value)) }))
const guess = ask(
  { card: 'rigged_results', choose: 'guess' },
  ({ g, p }: CardContext & { bid: number }) => g.choose(C, msg('Guess the secret bid'), bids(2), p),
  function* ({ g, p, bid }, i) {
    g.disclose()
    g.log(L.source(p, msg('Runner {0}₡ · Corp {1}₡', bid, i)))
    return yield* result.resolve({ g, p, win: i !== bid }, pay(g, p, bid))
  },
)
const wager = ask(
  { card: 'rigged_results', choose: 'secret-bid' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), bids(Math.min(g.mod('noSecretTwo') ? 1 : 2, money(g, p))), p),
  ({ g, p }, bid) => guess({ g, p, bid }),
)
const copiesInGrip = (g: Game, t: Piece) => g.runner.hand.some(q => q.id === t.id && g.canInstall(q))
const empties = (g: Game) => !g.runner.hand.length
const channel = (g: Game, t: Piece) => (g.run!.flags['freshRez:' + t.uid] = 1)
const needGripInstall = (g: Game, p: Piece) =>
  g.runner.hand.some(t => t.card.type === 'program' && g.canInstall(t, p.counters.power || 0))
    ? undefined
    : msg('No card can be installed now')

export const mumbadRunner: Record<string, Definition> = {
  run_amok: {
    play: runOn('run_amok'),
    when: { rez: (g, p, t) => source(g, p) && t?.card.type === 'ice', runEnd: source },
    on: {
      rez: function* (g, _p, t) {
        channel(g, t!)
      },
      runEnd: (g, p) => amok({ g, p }),
    },
  },
  ramujan_reliant_550_bmi: {
    paidPrevention: true,
    when: { beforeDamage: g => !!ramDamage(g) },
    on: { beforeDamage: (g, p) => ram({ g, p }) },
  },
  street_magic: { mod: { chooseFiringOrder: () => 1 } },
  high_stakes_job: {
    play: runOn('high_stakes_job', s => s.ice.some(t => !t.rezzed)),
    when: { runEnd: (g, p) => source(g, p) && g.run!.successful },
    on: { runEnd: gain(12) },
  },
  jesminder_sareen_girl_behind_the_curtain: {
    mod: { preventTagCost: g => +(duringRun(g) && !g.run!.flags.sareen) },
    when: { beforeTag: g => (duringRun(g) || !!g.run?.flags.declaringFailure) && !g.run!.flags.sareen && g.flags.tagsOffered > 0 },
    on: {
      beforeTag: function* (g) {
        // Another interrupt can prevent the first tag without making
        // the second tag effect eligible for this first-time ability.
        g.run!.flags.sareen = 1
        if (g.flags.incomingTags) g.flags.incomingTags--
      },
    },
  },
  maya: {
    mod: { mu: () => 2 },
    couldReact: { accessEnd: (_g, _p, t) => !t || t.zone === 'deck' },
    when: { accessEnd: (g, p, t) => !needUnused(g, p) && t?.zone === 'deck' },
    on: { accessEnd: (g, p, t) => maya({ g, p, t: t! }) },
  },
  panchatantra: {
    declineRest: { timing: 'encounter', since: 6 },
    when: { encounter: (g, p) => !needUnused(g, p) },
    on: { encounter: (g, p, t) => pancha({ g, p, t: t! }) },
  },
  artist_colony: {
    abilities: paid(
      { effect: msg('Install from the stack'), cost: msg('Forfeit an agenda') },
      (g, p) => artistCost({ g, p }),
      needAgenda,
    ),
  },
  chatterjee_university: {
    abilities: historicalModes(
      abilityMode('power', power),
      abilityMode('install', click(msg('Install a program from your grip'), undefined, (g, p) => university({ g, p }), needGripInstall)),
    ),
  },
  emp_device: {
    abilities: paid(
      { cost: trash, effect: msg('Limit the Corp to 1 ice rez') },
      function* (g, p) {
        g.run!.flags.emp ??= 1
        return yield* g.trashAsCost(p)
      },
      needRun,
    ),
  },
  diwan: { install: (g, p) => diwan({ g, p }), taxChosenServer: true, on: { purge: (g, p) => g.trash(p) } },
  cbi_raid: replace('hq', (g, p) => cbi({ g, p })),
  tech_trader: {
    tracksTrashCost: true,
    when: { trash: (_g, _p, t) => t?.owner === R && !!t.marks.selfCost },
    on: { trash: gain(1) },
  },
  netchip: {
    when: { trash: (g, p, t) => t?.id === p.id && (g.hosted(p)[0]?.card.memory || 0) > copies(g, p) },
    on: { trash: (g, p) => g.trashMany(g.hosted(p), 'game') },
    freeHostedMemory: true,
    programHost: (g, p, t) => t.card.type === 'program' && !g.hosted(p).length && (t.card.memory || 0) <= copies(g, p),
  },
  corporate_scandal: { mod: { extraBadPub: () => 1 } },
  populist_rally: {
    playRestriction: g => g.rig.some(t => g.subtype(t, 'seedy')) ? undefined : msg('Requires a seedy card'),
    play: function* (g) {
      g.flags.nextClicks = (g.flags.nextClicks || 0) - 1
    },
  },
  political_graffiti: {
    ...replace('archives', (g, p) => graffiti({ g, p })),
    hostedCondition: true,
    mod: { points: (_g, p, t) => (p.host === t ? -1 : 0) },
    on: {
      ...replace('archives', (g, p) => graffiti({ g, p })).on,
      purge: function* (g, p) {
        if (p.host) return yield* g.trash(p)
      },
    },
  },
  nero_severn_information_broker: {
    when: { encounter: (g, p, t) => duringRun(g) && !!t && g.subtype(t, 'sentry') && !needUnused(g, p) },
    on: { encounter: (g, p) => nero({ g, p }) },
  },
  reflection: {
    mod: { mu: () => 1, link: () => 1 },
    when: { jackOut: g => !!g.corp.hand.length },
    on: {
      jackOut: function* (g, p) {
        g.revealCards(C, [g.corp.hand[g.random(g.corp.hand.length)]], { by: p })
      },
    },
  },
  spy_camera: {
    abilities: historicalModes(
      abilityMode('stack-order', click(msg('Apply order'), undefined, function* (g, p) {
        const cards = g.runner.deck.slice(0, copies(g, p))
        g.lookAtTop(R, cards)
        return yield* cameraOrder({ g, p, cards })
      })),
      abilityMode('look-rd', paid({ cost: trash, effect: msg('Look at the top card of R&D') }, (g, p) =>
        camera.resolve({ g, p }, g.trashAsCost(p)),
      )),
    ),
  },
  political_operative: {
    playRestriction: g => (g.flags['success:hq'] ? undefined : msg('Requires a successful run on HQ this turn.')),
    abilities: paid(
      { cost: trash, effect: msg('Pay to trash a rezzed card') },
      (g, p) => operative({ g, p }),
      (g, p) => (victims(g, p).length ? undefined : unavailable),
    ),
  },
  freedom_through_equality: {
    on: {
      steal: function* (g, p) {
        g.addToScore(p, R, 1)
      },
    },
  },
  akshara_sareen: { mod: { clicks: () => 1, opposingClicks: () => 1 } },
  councilman: {
    when: {
      rez: (g, p, t) => !!t?.rezzed && ['asset', 'upgrade'].includes(t.card.type) && money(g, p) >= costRez(g, t),
    },
    on: { rez: function* (g, p, t) {
      // Spark can take a credit after the trigger queues but before
      // Councilman resolves. Older pools retain their recorded prompt.
      if ((g.cardPoolVersion ?? 4) >= 7 && t && money(g, p) < costRez(g, t)) return
      return yield* bribe({ g, p, t: t! })
    } },
  },
  making_an_entrance: {
    ai: { firstAction: true },
    playRestriction: needFirstAction,
    play: function* (g, p) {
      const cards = g.runner.deck.slice(0, 6)
      g.lookAtTop(R, cards)
      return yield* enter({ g, p, cards })
    },
  },
  salsette_slums: {
    nonTrashAccess: true,
    paysAccessTrashCost: true,
    accessAbilities: (g, p, t) =>
      t.zone !== 'discard' && t.card.trash != null && money(g, p) >= trashPrice(g, t) && !needUnused(g, p)
        ? [
            {
              kind: 'choice',
              ...labeled(joinMessages([msg('Remove from game'), msg('{0}₡', trashPrice(g, t))])),
              exec: () => slums.resolve({ g, p, t }, pay(g, p, trashPrice(g, t))),
            },
          ]
        : [],
  },
  exclusive_party: { runnerPayoff: { draw: true, credits: true }, play: (g, p) => party.resolve({ g, p }, g.draw(R, 1)) },
  patron: {
    runnerPayoff: { draw: true },
    when: {
      turnStart: ownerTurn,
      replaceBreach: (g, p) =>
        p.marks['server:' + g.run!.server] === g.serial && g.flags['success:' + g.run!.server] === 1,
    },
    on: {
      turnStart: (g, p) => patron({ g, p }),
      replaceBreach: function* (g, p) {
        if (!blocked(g)) {
          replaceBreach(g, p)
          return yield* g.draw(R, 2)
        }
      },
    },
  },
  sports_hopper: {
    runnerPayoff: { draw: true },
    mod: { link: () => 1 },
    abilities: paid({ cost: trash, effect: msg('Draw {0} cards', 3) }, (g, p) =>
      hopper.resolve({ g, p }, g.trashAsCost(p)),
    ),
  },
  bazaar: {
    tracksGripHardware: true,
    when: { install: (_g, _p, t) => !!t?.marks.gripHardware },
    on: { install: function* (g, p, t) {
      if (copiesInGrip(g, t!)) return yield* bazaar({ g, p, t: t! })
    } },
  },
  the_noble_path: {
    play: (g, p) => noble.resolve({ g, p }, g.trashMany(g.runner.hand.slice(), R)),
    mod: { preventDamageCost: (g, p) => +(duringRun(g) && source(g, p)) },
    when: { beforeDamage: (g, p) => duringRun(g) && source(g, p) },
    on: {
      beforeDamage: function* (g) {
        const key = damage(g, ['net', 'meat', 'core'])
        if (key) g.flags[key] = 0
      },
    },
  },
  emptied_mind: turn(function* (g, p) {
    if (empties(g)) g.changeClicks(R, 1, p)
  }),
  information_sifting: replace('hq', function* (g, p) {
    if (g.corp.hand.length > 1) return yield* divide({ g, p, ordered: true })
  }),
  out_of_the_ashes: {
    play: runAshes,
    discardTriggers: ['turnStart'],
    when: { turnStart: (g, p) => g.active === R && p.zone === 'discard' },
    on: { turnStart: (g, p) => ashes({ g, p }) },
  },
  liberated_chela: {
    abilities: activated({ ...liberate.action, need: needAgenda }, (g, p) => [
      {
        kind: 'ability',
        ...liberate.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 5, p)
          return yield* chelaPayment({ g, p })
        },
      },
    ]),
  },
  temple_of_the_liberated_mind: {
    abilities: historicalModes(
      abilityMode('power', power),
      abilityMode('gain-click', paid(
        { cost: msg('{0} power', 1), effect: msg('Gain 1 click') },
        function* (g, p) {
          p.marks.spent = g.serial
          addCounters(g, p, 'power', -1)
          g.changeClicks(R, 1, p)
        },
        (g, p) =>
          needOwnTurn(g, p) ??
          needCounter(p, 'power') ??
          (p.marks.spent === g.serial ? msg('Already used this turn.') : undefined),
      )),
    ),
  },
  rebirth: {
    play: function* (g, p) {
      if (identities(g).length) return yield* change({ g, p })
      g.removeFromGame(p)
    },
  },
  guru_davinder: {
    mod: { preventNetDamageCost: () => 1 },
    when: { beforeDamage: g => !!damage(g, ['net', 'meat']) },
    on: {
      beforeDamage: function* (g, p) {
        g.flags[damage(g, ['net', 'meat'])!] = 0
        return yield* money(g, p) >= 4 ? guru({ g, p }) : g.trash(p)
      },
    },
  },
  the_turning_wheel: {
    when: { runEnd: g => ['hq', 'rd'].includes(g.run!.server) && !g.run!.stolen },
    on: { runEnd: place(1) },
    abilities: paid(
      { effect: msg('Access 1 additional card'), cost: msg('{0} power', 2) },
      (g, p) => wheel({ g, p }),
      (g, p) => needRun(g) ?? needCounter(p, 'power', 2),
    ),
  },
  fear_the_masses: replace('hq', (g, p) => fear({ g, p })),
  bhagat: { when: { success: firstHQ }, on: { success: g => g.trashMany(g.corp.deck.slice(0, 1), C) } },
  the_black_file: {
    mod: { noCorpWin: () => 1 },
    ...turn(function* (g, p) {
      if (addCounters(g, p, 'power') >= 3) g.removeFromGame(p)
    }),
  },
  the_price_of_freedom: {
    payExtraRestriction: g => (connections(g).length ? undefined : unavailable),
    payExtra: (g, p) => price({ g, p }),
    play: function* (g, p) { priceRestriction(g, p) },
  },
  rigged_results: {
    play: (g, p) => wager({ g, p }),
    when: { encounter: (g, p, t) => source(g, p) && !!p.marks['target:' + t!.uid] },
    on: {
      encounter: function* (g, p, t) {
        delete p.marks['target:' + t!.uid]
        bypass(g, p)
      },
    },
  },
}
