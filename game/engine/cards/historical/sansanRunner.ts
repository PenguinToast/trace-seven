import { boardCosts } from '../../actionTerms.ts'
import { waiveInstallCost } from '../../installPlan.ts'
import { gripForInstall, canDerez } from '../../pieces.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { stackSearch } from '../shared/stackSearch.ts'
import {
  choosePrints,
  abilityMode,
  historicalModes,
  type CardContext,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
  waiveRezCredits,
} from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { activated, needCounter, needEncounter } from '../../activated.ts'
import { cardName, labeled, msg, type Message } from '../../messages.ts'
import { canRez } from '../../rez.ts'
import { needPayment } from '../../requirements.ts'
import type { Match } from '../../match.ts'
import { addCounters } from '../shared/counters.ts'
import { R, C, defineInstall, needFirstAction } from '../shared/events.ts'
import { click, ice, ownerTurn, source } from '../shared/gateway.ts'
import { paid, pay, place, turn } from '../shared/rig.ts'
import { replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay, previewTerms } from '../shared/abilityDisplay.ts'
import { selectCards } from '../shared/selection.ts'
import { expose } from '../shared/expose.ts'
import { derez } from '../shared/extras.ts'
import { swapIce } from '../shared/ice.ts'

const draw: Effect = g => g.draw(R, 1)
const trash = msg('Trash this card')
const remove = msg('Remove from game')
const install = msg('Choose a card to install')
const recover = msg('Return a card to the grip')
type Target = CardContext & { t: Piece }
const firstInstall = (g: Game, _p: Piece, t?: Piece) =>
  t?.owner === R &&
  ['hardware', 'program', 'resource', 'facedown'].reduce((n, type) => n + (g.flags['install:' + type] || 0), 0) === 1
const genetics = (g: Game, count: number) => count === 1 || (count === 2 && !!g.mod('repeatGenetics'))
const paige = ask(
  { card: 'paige_piper', choose: 'search-copies' },
  ({ g, p, t }: Target) =>
    g.choose(
      R,
      cardName(t),
      [
        { value: -1, ...labeled(msg('Decline')) },
        { value: 0, ...labeled(msg('Shuffle only')) },
        ...g.runner.deck
          .filter(q => q.id === t.id)
          .map((_q, i) => ({ value: i + 1, ...labeled(msg('Move {0} copies to the heap', i + 1)) })),
      ],
      p,
    ),
  function* ({ g, t }, i) {
    if (!i) return
    for (const q of g.runner.deck.filter(q => q.id === t.id).slice(0, i - 1)) g.move(q, 'discard')
    g.shuffle(R)
    if (g.observes('searchedStack')) return yield* g.emit('searchedStack')
  },
)
const career = defineInstall('career_fair', R, ({ g, p }: CardContext) => ({
  source: p,
  cards: g.runner.hand.filter(t => t.card.type === 'resource'),
  discount: 3,
  optional: false,
}))
const hayley = defineInstall('hayley_kaplan_universal_scholar', R, ({ g, p, t }: Target) => ({
  source: p,
  cards: gripForInstall(g).filter(q => q.card.type === t.card.type),
}))
const dorm = runOn('dorm_computer')
const nextEvent = ask(
  { card: 'comet', choose: 'play-event' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Play an event'),
      g.runner.hand.filter(t => !g.subtype(t, 'priority') && g.canPlay(t)),
      true,
      p,
    ),
  function* ({ g }, t) {
    if (t) return yield* g.play(t)
  },
)
const libraryAdd = ask(
  { card: 'london_library', choose: 'install-program' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      install,
      gripForInstall(g).filter(t => t.card.type === 'program' && !g.subtype(t, 'virus') && g.canInstall(t, waiveInstallCost(g))),
      false,
      p,
      { installDiscount: waiveInstallCost(g) },
    ),
  function* ({ g, p }, t) {
    if (t) {
      t.host = p
      return yield* g.install(t, undefined, waiveInstallCost(g))
    }
  },
)
const libraryReturn = ask(
  { card: 'london_library', choose: 'return-program' },
  ({ g, p }: CardContext) => g.pick(R, recover, g.hosted(p), false, p),
  function* ({ g }, t) {
    if (t) return yield* g.uninstall(t, 'hand')
  },
)
const tyson = stackSearch(
  'tyson_observatory',
  ask(
    { card: 'tyson_observatory', choose: 'find-hardware' },
    ({ g, p }: CardContext) =>
      g.pick(
        R,
        msg('Search your stack for a {0}', msg('Hardware')),
        g.runner.deck.filter(t => t.card.type === 'hardware'),
        true,
        p,
        { declineLabel: 'Shuffle only', emptyHint: msg('Hardware') },
      ),
    function* ({ g, p }, t) {
      if (t) {
        g.revealCards(R, [t], { by: p })
        g.move(t, 'hand')
      }
      g.shuffle(R)
    },
  ),
)
function twice(text: Message, effect: Effect, available?: (g: Game, p: Piece) => boolean) {
  const display = abilityDisplay(text, 2)
  return activated(
    { ...display.action, need: (g, p) => (available?.(g, p) === false ? msg('No eligible card') : undefined) },
    (g, p) => [
      {
        kind: 'ability',
        ...display.offer(g, p),
        exec: function* () {
          g.spendClicks(R, 2, p)
          return yield* effect(g, p)
        },
      },
    ],
  )
}
const immolate = ask(
  { card: 'immolation_script', choose: 'trash-copy' },
  ({ g, p, t }: Target) =>
    g.pick(
      R,
      msg('Trash'),
      ice(g).filter(q => q.rezzed && q.id === t.id),
      true,
      p,
      { purpose: 'trash' },
    ),
  function* ({ g }, q) {
    if (q) {
      g.run!.flags.skipArchivesCard = g.run!.flags.immolated = 1
      return yield* g.trash(q)
    }
  },
)
const swap = ask(
  { card: 'turntable', choose: 'exchange-agendas' },
  ({ g, p, t }: Target) => g.pick(R, msg('Swap with {0}', cardName(t)), g.corp.scored, true, p),
  function* ({ g, t }, q) {
    if (!q || !g.runner.scored.includes(t)) return
    g.move(t, 'scored', C)
    g.move(q, 'scored', R)
    ;(g as Match).check()
  },
)
const eyes = ask(
  { card: 'net_ready_eyes', choose: 'boost-breaker' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Choose an icebreaker'),
      g.rig.filter(t => t.faceup && g.subtype(t, 'icebreaker')),
      false,
      p,
    ),
  function* ({ g }, t) {
    if (t) {
      const key = 'strength:' + t.uid
      g.run!.flags[key] = (g.run!.flags[key] || 0) + 1
    }
  },
)
const cybernetic = (type: 'core' | 'meat', n: number): Effect =>
  function* (g, p) {
    if (!g.mod('protectCybernetics')) return yield* g.damage(n, type, p)
  }
const dreamShuffle = cardRule(
  'analog_dreamers',
  function* ({ g }: CardContext) {
    g.shuffle(C)
  },
  child => child.uninstall,
)
const dream = ask(
  { card: 'analog_dreamers', choose: 'shuffle-root' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Shuffle into R&D'),
      g.installed(C).filter(t => t.card.type !== 'ice' && !t.rezzed && !t.counters.advancement),
      true,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      replaceBreach(g, p)
      return yield* dreamShuffle.resolve({ g, p }, g.uninstall(t, 'deck'))
    }
  },
)

type PeddlerState = Target | CardContext & { held: Piece[]; installing?: Piece }
const peddlerInstall = cardRule('street_peddler', function* (state: PeddlerState): Flow {
  const { g, p } = state
  if ('t' in state) return yield* g.install(state.t, undefined, 1) // Pre-v7 saves.
  if (!state.installing) return yield* peddler({ g, p, held: state.held })
  return yield* g.trashMany(state.held.filter(t => t.zone === 'other' && !t.marks.removed), 'game')
}, (child, state) => 'installing' in state && state.installing ? child.install : child.trash)
const peddler = ask(
  { card: 'street_peddler', choose: 'install-hosted' },
  ({ g, p, held }: CardContext & { held?: Piece[] }) =>
    g.pick(
      R,
      install,
      (held ?? g.hosted(p)).filter(t => g.canInstall(t, 1)),
      false,
      p,
      { installDiscount: 1 },
    ),
  function* ({ g, p, held }, t): Flow {
    if (held) {
      if (!t) return yield* g.trashMany(held, 'game')
      return yield* peddlerInstall.resolve({ g, p, held, installing: t }, g.install(t, undefined, 1))
    }
    if (t) {
      t.host = undefined
      t.zone = 'other'
      return yield* peddlerInstall.resolve({ g, p, t }, g.trashAsCost(p))
    }
  },
)
const peddlerReady = (g: Game, p: Piece) => g.hosted(p).some(t => g.canInstall(t, 1))
const peddlerOffer = { effect: install, cost: trash }
const drive = ask(
  { card: 'drive_by', choose: 'expose-remote' },
  ({ g, p }: CardContext) =>
    g.pick(
      R,
      msg('Expose'),
      g.servers
        .filter(s => s.id.startsWith('remote'))
        .flatMap(s => s.root)
        .filter(t => !t.rezzed && !t.faceup && !g.mod('noExpose', t)),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) {
      p.marks[t.uid] = 1
      return yield* expose(g, p, t)
    }
  },
)
const forge = ask(
  { card: 'forger', choose: 'prevent-tag' },
  ({ g, p }: CardContext) =>
    g.yes(R, { prompt: cardName(p), yesTerms: { effect: msg('Prevent 1 tag'), cost: trash } }, p),
  function* ({ g, p }, yes) {
    if (yes) {
      g.flags.incomingTags--
      return yield* g.trashAsCost(p)
    }
  },
)
const forgeRemove = cardRule(
  'forger',
  ({ g, p }: CardContext) => g.removeTags(1, p),
  child => child.trash,
)
const muertosDerez = ask(
  { card: 'muertos_gang_member', choose: 'derez' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Derez'),
      g.installed(C).filter(canDerez),
      false,
      p,
    ),
  function* ({ g, p }, t) {
    if (t) return yield* derez(g, t, p, C)
  },
)
const muertosRez = ask(
  { card: 'muertos_gang_member', choose: 'rez' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Rez'),
      g.installed(C).filter(t => canRez(g as Match, t, waiveRezCredits)),
      true,
      p,
    ),
  function* ({ g }, t) {
    if (t) return yield* g.rez(t, waiveRezCredits)
  },
)
const muertosCount = (p: Piece) => p.id === 'reboot_muertos_gang_member' ? 2 : 1
const muertosDraw = cardRule('muertos_gang_member', ({ g, p }: CardContext) => g.draw(R, muertosCount(p)), {
  owns: child => child.trash,
})
const hyper = ask(
  { card: 'hyperdriver', choose: 'remove-for-clicks' },
  ({ g, p }: CardContext) =>
    g.yes(R, { prompt: cardName(p), yesTerms: { effect: msg('Gain {0} clicks', 3), cost: remove } }, p),
  function* ({ g, p }, yes) {
    if (yes) {
      g.removeFromGame(p)
      g.changeClicks(R, 3, p)
    }
  },
)
const replay = selectCards(
  'trope',
  ({ g, p, count }: CardContext & { count: number }) => ({
    side: R,
    prompt: msg('Shuffle into stack'),
    pieces: g.runner.discard.filter(t => !(g as Match).heapLocked(t)),
    count,
    verb: 'Shuffle',
    focus: p,
  }),
  function* ({ g }, cards) {
    for (const t of cards) g.move(t, 'deck')
    g.shuffle(R)
  },
)
const order = ask(
  { card: 'rolodex', choose: 'order-stack' },
  ({ p, remaining }: CardContext & { remaining: Piece[]; ordered: Piece[] }) =>
    choosePrints(R, msg('Top of stack'), remaining, p, undefined, { fromTop: remaining }),
  function* (data, i): Flow {
    const { g, remaining, ordered } = data
    ordered.push(...remaining.splice(i, 1))
    if (remaining.length > 1) return yield* order(data)
    g.runner.deck.splice(0, ordered.length + remaining.length, ...ordered, ...remaining)
  },
)
const hold = cardRule(
  'film_critic',
  function* ({ g, p, t }: Target) {
    g.host(p, t)
  },
  child => child.uninstall,
)
const film = ask(
  { card: 'film_critic', choose: 'host-agenda' },
  ({ g, p, t }: Target) => g.yes(R, msg('Host {0}?', cardName(t)), p),
  function* (data, yes) {
    if (yes) return yield* hold.resolve(data, data.g.uninstall(data.t, 'other'))
  },
)
const adjacent = (g: Game) => {
  const t = g.run?.ice
  if (!t || !g.subtype(t, 'barrier')) return []
  const row = g.servers.find(s => s.id === t.server)?.ice ?? []
  return row.filter((_q, i) => Math.abs(i - row.indexOf(t)) === 1)
}
const surf = ask(
  { card: 'surfer', choose: 'swap-adjacent' },
  ({ g, p }: CardContext) => g.pick(R, msg('Swap'), adjacent(g), false, p),
  function* ({ g }, t) {
    if (t && g.run?.ice) swapIce(g, g.run.ice, t, R)
  },
)
const surfer = cardRule('surfer', surf, child => child.paying)
const fisk = ask(
  { card: 'laramy_fisk_savvy_investor', choose: 'corp-draw' },
  ({ g, p }: CardContext) => g.yes(R, msg('Force the Corp to draw 1 card?'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.draw(C, 1)
  },
)
const bookmark = selectCards(
  'bookmark',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Choose a card to host'),
    pieces: g.runner.hand,
    count: 3,
    optional: true,
    verb: 'Host',
    focus: p,
  }),
  function* ({ g, p }, cards) {
    for (const t of cards) g.host(p, t, false)
  },
)
const retrieve = (g: Game, p: Piece) => {
  for (const t of g.hosted(p)) g.move(t, 'hand')
}
const genius = defineInstall('davinci', R, ({ g, p, max }: CardContext & { max: number }) => ({
  source: p,
  discount: Infinity,
  optional: false,
  cards: gripForInstall(g).filter(t => (t.card.cost || 0) <= max),
}))
const daVinci = cardRule('davinci', genius, child => child.trash)

export const sansanRunner: Record<string, Definition> = {
  clot: { ai: { blocksFreshScoreUntilPurge: true }, mod: { blockFastScore: () => 1 }, on: { purge: (g, p) => g.trash(p) } },
  paige_piper: { when: { install: firstInstall }, on: { install: (g, p, t) => paige({ g, p, t: t! }) } },
  adjusted_chronotype: { mod: { refundLostClick: () => 1 } },
  enhanced_vision: {
    when: { success: g => genetics(g, g.flags.success) },
    on: {
      success: function* (g, p) {
        const h = g.corp.hand
        if (h.length) g.revealCards(C, [h[g.random(h.length)]], { by: p })
      },
    },
  },
  gene_conditioning_shoppe: { mod: { repeatGenetics: () => 1 } },
  synthetic_blood: {
    runnerPayoff: { draw: true },
    tracksDamageCount: true,
    when: { damage: g => genetics(g, g.flags.damageTaken) },
    on: { damage: draw },
  },
  traffic_jam: { mod: { advancement: (g, _p, t) => g.corp.scored.filter(q => q.id === t?.id).length } },
  symmetrical_visage: { mod: { basicDrawReward: g => +genetics(g, g.flags.basicDraw) } },
  hacktivist_meeting: { mod: { randomRezTrash: () => 1 } },
  off_campus_apartment: {
    runnerPayoff: { draw: true },
    hosts: { side: R, installed: true, accepts: t => t.subtypes.includes('connection') },
    programHost: (g, _p, t) => g.subtype(t, 'connection'),
    when: { install: (_g, p, t) => t?.host === p },
    on: { install: draw },
  },
  career_fair: { play: (g, p) => career({ g, p }) },
  dorm_computer: {
    mod: { preventTagCost: (g, p) => +source(g, p) },
    install: place(4),
    abilities: click(
      { effect: msg('Run any server'), ...boardCosts.counter(1, 'power') },
      msg('Run'),
      function* (g, p) {
        addCounters(g, p, 'power', -1)
        p.marks.noTagsRun = 1
        return yield* dorm(g, p)
      },
      (_g, p) => needCounter(p, 'power'),
    ),
    when: { beforeTag: (g, p) => source(g, p) },
    on: {
      beforeTag: function* (g) {
        g.flags.incomingTags = 0
      },
    },
  },
  hayley_kaplan_universal_scholar: {
    when: { install: firstInstall },
    on: { install: (g, p, t) => hayley({ g, p, t: t! }) },
  },
  game_day: { play: g => g.draw(R, Math.max(0, g.handSize(R) - g.runner.hand.length)) },
  comet: {
    mod: { mu: () => 1 },
    when: {
      played: (g, _p, t) => t?.owner === R && g.flags['played:event'] === 1,
      play: (g, p, t) => p.marks[t!.uid] === g.serial,
    },
    on: {
      played: function* (g, p, t) {
        p.marks[t!.uid] = g.serial
      },
      play: function* (g, p, t) {
        delete p.marks[t!.uid]
        return yield* nextEvent({ g, p })
      },
    },
  },
  london_library: {
    hosts: { side: R, installed: true, accepts: t => t.type === 'program' && !t.subtypes.includes('virus') },
    abilities: historicalModes(
      abilityMode('install-grip', click(install, undefined, (g, p) => libraryAdd({ g, p }))),
      abilityMode('return', click(recover, undefined, (g, p) => libraryReturn({ g, p }))),
    ),
    when: { turnEnd: ownerTurn },
    on: { turnEnd: (g, p) => g.trashMany(g.hosted(p), R) },
  },
  tyson_observatory: {
    ai: { searchToHand: { type: 'hardware', ability: { clicks: 2, credits: 0 } } },
    abilities: twice(msg('Search your stack for a {0}', msg('Hardware')), (g, p) => tyson({ g, p })),
  },
  beach_party: {
    mod: { handSize: () => 5 },
    ...turn(function* (g, p) {
      if (g.runner.clicks > 0) g.changeClicks(R, -1, p)
    }),
  },
  immolation_script: {
    declineRest: { timing: 'beforeArchivesAccess', since: 6 },
    play: runAt('archives'),
    when: {
      beforeArchivesAccess: (g, p, t) =>
        source(g, p) &&
        !!g.run?.successful &&
        !g.run!.flags.immolated &&
        !!t?.faceup &&
        t.card.type === 'ice' &&
        ice(g).some(q => q.rezzed && q.id === t.id),
    },
    on: {
      beforeArchivesAccess: function* (g, p, t) {
        if (t?.zone === 'discard') return yield* immolate({ g, p, t })
      },
    },
  },
  skulljack: { install: cybernetic('core', 1), mod: { trashCost: () => -1 } },
  turntable: { mod: { mu: () => 1 }, on: { steal: (g, p, t) => swap({ g, p, t: t! }) } },
  chrome_parlor: { mod: { protectCybernetics: () => 1 } },
  titanium_ribs: { install: cybernetic('meat', 2), mod: { selectDamage: () => 1 } },
  net_ready_eyes: { install: cybernetic('meat', 2), on: { runStart: (g, p) => eyes({ g, p }) } },
  analog_dreamers: {
    abilities: click(msg('Run R&D'), undefined, runAt('rd')),
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'rd' },
    on: { replaceBreach: (g, p) => dream({ g, p }) },
  },
  brain_cage: { install: cybernetic('core', 1), mod: { handSize: () => 3 } },
  street_peddler: {
    hosts: { side: R, installed: false, limit: 3 },
    smartStop: ({ game, source }) => peddlerReady(game, source),
    install: function* (g, p) {
      for (const t of g.runner.deck.slice(0, 3)) g.host(p, t, false)
    },
    abilities: paid(
      previewTerms(peddlerOffer, (g, p) => peddlerReady(g, p)
        ? peddlerOffer : { effect: trash, detail: msg('No card can be installed now') }),
      function* (g, p) {
        if (g.cardPoolVersion < 7) return yield* peddler({ g, p })
        // CR 9.5.5. Keep all hosted cards private through the cost checkpoint.
        // Recheck eligibility after paying, then trash leftovers after installation.
        const held = g.hosted(p)
        for (const t of held) {
          t.host = undefined
          t.zone = 'other'
        }
        return yield* peddlerInstall.resolve({ g, p, held }, g.trashAsCost(p))
      },
      (g, p) => g.cardPoolVersion < 7 && !peddlerReady(g, p) ? msg('No card can be installed now') : undefined,
    ),
  },
  armand_geist_walker_tech_lord: {
    runnerPayoff: { draw: true },
    tracksTrashCost: true,
    when: { trash: (_g, _p, t) => t?.owner === R && !!t.marks.selfCost },
    on: { trash: draw },
  },
  drive_by: {
    play: (g, p) => drive({ g, p }),
    when: { expose: (_g, p, t) => !!t && !!p.marks[t.uid] && ['asset', 'upgrade'].includes(t.card.type) },
    on: { expose: (g, _p, t) => g.trash(t!, true) },
  },
  forger: {
    mod: { link: () => 1 },
    when: { beforeTag: g => g.flags.incomingTags > 0 },
    on: {
      beforeTag: function* (g, p) {
        if (g.flags.incomingTags > 0) return yield* forge({ g, p })
      },
    },
    abilities: paid({ effect: msg('Remove 1 tag'), cost: trash }, (g, p) =>
      forgeRemove.resolve({ g, p }, g.trashAsCost(p)),
    ),
  },
  gang_sign: { on: { score: g => g.breach('hq', 'off-run', true) } },
  muertos_gang_member: {
    runnerPayoff: { draw: true },
    install: (g, p) => muertosDerez({ g, p }),
    uninstall: (g, p) => muertosRez({ g, p }),
    when: { selfTrash: (_g, p) => !!p.marks.fromInstalled },
    trash: (g, p) => muertosRez({ g, p }),
    abilities: paid(publicQuote((_g, p) => ({ effect: muertosCount(p) === 1 ? msg('Draw 1 card') : msg('Draw {0} cards', 2), cost: trash })), (g, p) =>
      muertosDraw.resolve({ g, p }, g.trashAsCost(p)),
    ),
  },
  hyperdriver: turn((g, p) => hyper({ g, p })),
  trope: {
    ...turn(place(1)),
    abilities: click({ effect: msg('Shuffle into stack'), ...boardCosts.removeSelf }, msg('Shuffle'), function* (g, p) {
      const count = p.counters.power || 0
      g.removeFromGame(p)
      return yield* replay({ g, p, count })
    }),
  },
  spoilers: { on: { score: g => g.trashMany(g.corp.deck.slice(0, 1), C) } },
  drug_dealer: {
    runnerPayoff: { draw: true },
    on: {
      turnStart: function* (g, p) {
        if (g.active === C) return yield* g.draw(R, 1)
        g.gain(R, -1, p)
      },
    },
  },
  rolodex: {
    install: function* (g, p) {
      if (g.runner.deck.length) return yield* order({ g, p, remaining: g.runner.deck.slice(0, 5), ordered: [] })
    },
    when: { selfTrash: (_g, p) => !!p.marks.fromInstalled },
    trash: g => g.trashMany(g.runner.deck.slice(0, 3), R),
  },
  fan_site: {
    on: {
      score: function* (g, p) {
        g.addToScore(p, R, 0)
      },
    },
  },
  film_critic: {
    ai: { hostInsteadOfSteal: { clicks: 2 } },
    declineRest: { timing: 'access', since: 6, quick: { action: 'host', question: 'host-agenda' } },
    hosts: { side: C, installed: false, limit: 1, accepts: t => t.type === 'agenda' },
    when: { access: (g, p, t) => t?.card.type === 'agenda' && !g.hosted(p).length },
    on: { access: (g, p, t) => film({ g, p, t: t! }) },
    abilities: twice(
      msg('Add to score area'),
      function* (g, p) {
        g.addToScore(g.hosted(p)[0], R)
      },
      (g, p) => !!g.hosted(p).length,
    ),
  },
  paparazzi: {
    mod: { alwaysTagged: () => 1 },
    when: { beforeDamage: g => g.flags['damage:meat'] > 0 },
    on: {
      beforeDamage: function* (g) {
        g.flags['damage:meat'] = 0
      },
    },
  },
  power_to_the_people: {
    runnerPayoff: { credits: true },
    playRestriction: needFirstAction,
    play: function* (_g, p) {
      p.marks.untilEndOfTurn = 1
    },
    when: { access: (g, p, t) => p.marks.used !== g.serial && t?.card.type === 'agenda' },
    on: {
      access: function* (g, p) {
        p.marks.used = g.serial
        g.gain(R, p.id === 'reboot_power_to_the_people' ? 9 : 7, p)
      },
    },
  },
  surfer: {
    abilities: paid(
      { effect: msg('Swap'), cost: msg('{0}₡', 2) },
      (g, p) => surfer.resolve({ g, p }, pay(g, p, 2)),
      (g, p) => needEncounter(g) ?? (adjacent(g).length ? needPayment(g, R, 2, 'ability', p) : msg('No eligible ice')),
    ),
  },
  ddos: {
    abilities: paid({ effect: msg('Block outermost ice'), cost: trash }, function* (g, p) {
      g.flags.blockOuterIce = 1
      return yield* g.trashAsCost(p)
    }),
  },
  laramy_fisk_savvy_investor: {
    when: {
      success: g =>
        ['hq', 'rd', 'archives'].includes(g.run!.server) &&
        ['hq', 'rd', 'archives'].reduce((n, id) => n + (g.flags['success:' + id] || 0), 0) === 1,
    },
    on: { success: (g, p) => fisk({ g, p }) },
  },
  fisk_investment_seminar: { playRestriction: needFirstAction, play: g => g.drawTogether(3) },
  bookmark: {
    hosts: { side: R, installed: false },
    abilities: historicalModes(
      abilityMode('store', click(msg('Choose a card to host'), undefined, (g, p) => bookmark({ g, p }))!),
      abilityMode('retrieve', click(msg('Return hosted cards to your grip'), undefined, function* (g, p) {
        retrieve(g, p)
      })!),
      abilityMode('trash-retrieve', paid({ effect: msg('Return hosted cards to your grip'), cost: trash }, function* (g, p) {
        retrieve(g, p)
        return yield* g.trashAsCost(p)
      })!),
    ),
  },
  davinci: {
    on: { success: place(1) },
    abilities: paid({ effect: install, cost: trash }, (g, p) =>
      daVinci.resolve({ g, p, max: p.counters.power || 0 }, g.trashAsCost(p)),
    ),
  },
  wireless_net_pavilion: { mod: { resourceTrashCredits: () => 2 } },
}
