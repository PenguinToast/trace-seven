import { hostedCredits } from '../shared/hostedCredits.ts'
import { def } from '../../pieces.ts'
import { affordableSite } from '../../installPlan.ts'
import { needUnused } from '../../activated.ts'
import {
  choiceValue,
  choosePrints,
  waiveRezCredits,
  type CardContext,
  type Definition,
  type Effect,
  type Flow,
  type Game,
  type Piece,
} from '../../api.ts'
import { ask, cardRule, offer, type Offer } from '../../effects.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { firstRunEvent } from '../../turnLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { C, R } from '../shared/events.ts'
import { agendaTarget, paid } from '../shared/extras.ts'
import { selectCards } from '../shared/selection.ts'

type Arrange = CardContext & { remaining: Piece[]; ordered: Piece[]; trash: Piece[] }
const order = ask(
  { card: 'bacterial_programming', choose: 'top-of-rd' },
  ({ p, remaining }: Arrange) => choosePrints(C, msg('Top of R&D'), remaining, p, undefined, { fromTop: remaining }),
  function* (data, i): Flow {
    data.ordered.push(...data.remaining.splice(i, 1))
    return yield* arrange(data)
  },
)
function* arrange(data: Arrange): Flow {
  const { g, remaining, ordered, trash } = data
  if (remaining.length > 1) return yield* order(data)
  // CR 7.4.7a: returning the inspected cards makes them new objects,
  // even if the Corp leaves a previously accessed card on top.
  for (const t of [...ordered, ...remaining].reverse()) g.move(t, 'deck', C, 'shuffle')
  if (trash.length) return yield* g.trashMany(trash, C)
}
const discard = selectCards(
  'bacterial_programming',
  ({ p, remaining }: CardContext & { remaining: Piece[] }) => ({
    side: C,
    prompt: msg('Trash'),
    pieces: remaining,
    count: remaining.length,
    verb: 'Trash',
    optional: true,
    focus: p,
    declineLabel: 'Done',
  }),
  ({ g, p, remaining }, trash) =>
    arrange({ g, p, remaining: remaining.filter(t => !trash.includes(t)), ordered: [], trash }),
  'trash-from-rd',
)
const keep = selectCards(
  'bacterial_programming',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Add to HQ'),
    pieces: g.corp.deck.slice(0, 7),
    count: 7,
    verb: 'Add',
    optional: true,
    focus: p,
    declineLabel: 'Done',
  }),
  function* ({ g, p }, hand) {
    const remaining = g.corp.deck.slice(0, 7).filter(t => !hand.includes(t))
    for (const t of hand) g.move(t, 'hand')
    if (remaining.length) return yield* discard({ g, p, remaining })
  },
)
const program = ask(
  { card: 'bacterial_programming', choose: 'inspect-rd' },
  ({ g, p }: CardContext) => g.yes(C, cardName(p), p),
  function* (data, yes) {
    if (yes) return yield* keep(data)
  },
)
const endorsement: Effect = function* (g, p) {
  g.store(p, 9)
}
const take = ask(
  { card: 'ssl_endorsement', choose: 'take-credits' },
  ({ g, p }: CardContext) => g.yes(C, { prompt: cardName(p), yes: msg('Take {0}₡', 3) }, p),
  function* ({ g, p }, yes) {
    if (yes) return yield* hostedCredits(g, p, { kind: 'reserve', amount: 3 })
  },
)
const mill = cardRule(
  'degree_mill',
  function* ({ g, p, remaining }: CardContext & { remaining: Piece[] }): Flow {
    const t = remaining.shift()
    if (t) return yield* mill.resolve({ g, p, remaining }, g.uninstall(t, 'deck', R))
    g.shuffle(R)
  },
  child => child.uninstall || child.trash,
)
const tuition = selectCards(
  'degree_mill',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Shuffle into stack'),
    pieces: g.installed(R),
    count: 2,
    verb: 'Shuffle',
    focus: p,
  }),
  function* ({ g, p }, chosen) {
    const [a, b] = chosen
    const [first, second] = b.host === a ? [b, a] : chosen
    return yield* mill.resolve({ g, p, remaining: [second] }, g.uninstall(first, 'deck', R))
  },
)
const armed = ask(
  { card: 'armed_intimidation', choose: 'damage-or-tags' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [msg('{0} meat damage', 5), p.id === 'reboot_armed_intimidation' ? msg('Take {0} tag', 3) : msg('Take 2 tags')].map((m, value) => ({ value, ...labeled(m) })),
      p,
    ),
  ({ g, p }, i) => (i ? g.tag(p.id === 'reboot_armed_intimidation' ? 3 : 2) : g.damage(5, 'meat', p)),
)

type Target = CardContext & { t: Piece }
const sites = (g: Game, t: Piece) => g.installServers(t).filter(s =>
  (s.id === 'new' || s.id.startsWith('remote')) && affordableSite(g, t, s.id))
const forfeit = ask(
  { card: 'remote_enforcement', choose: 'additional-cost' },
  ({ g, t }: Target) => g.yes(C, msg('Rez'), t),
  function* ({ g, t }, yes) {
    if (yes) return yield* g.rez(t, waiveRezCredits)
  },
)
const remote = cardRule(
  'remote_enforcement',
  function* (data: Target) {
    const { g, t } = data
    if (t.zone !== 'installed' || t.rezzed) return
    if (def(t).additionalRezCost) return yield* forfeit(data)
    return yield* g.rez(t, waiveRezCredits)
  },
  child => child.installing,
)
const location = ask(
  { card: 'remote_enforcement', choose: 'remote' },
  ({ g, t }: Target): Offer<number | string> =>
    g.cardPoolVersion >= 6
      ? g.installDestination(t, msg('Where should {0} be installed?', cardName(t)), sites(g, t))
      : g.choose(
          C,
          msg('Where should {0} be installed?', cardName(t)),
          sites(g, t).map((s, value) => ({ value, ...labeled(serverName(s.label)) })),
          t,
        ),
  function* (data, i) {
    const { g, t } = data
    return yield* remote.resolve(data, g.install(t, typeof i === 'number' ? sites(g, t)[i].id : i))
  },
)
const enforce = ask(
  { card: 'remote_enforcement', choose: 'find-ice' },
  ({ g, p }: CardContext): Offer<Piece | 'shuffle' | undefined> => {
    const ice = g.corp.deck.filter(t => t.card.type === 'ice' &&
      (g.cardPoolVersion < 6 || g.canInstall(t)) && !!sites(g, t).length)
    if (g.cardPoolVersion < 6) return g.pick(C, msg('Install ice'), ice, true, p)
    // Skipping the optional search leaves R&D untouched. Starting the
    // search and finding nothing shuffles it, even with eligible ice.
    const pick = g.pick(C, msg('Install ice'), ice, true, p,
      { declineLabel: msg('Skip search'), emptyHint: msg('No eligible ice') })
    return offer(() => {
      const d = pick.open()
      d.options.push({ kind: 'choice', ...labeled(msg('Shuffle only')), mode: 'shuffle', [choiceValue]: 'shuffle' })
      return d
    }, (i, d) => d.options[i].mode === 'shuffle' ? 'shuffle' : pick.take(i, d), pick.begin)
  },
  function* ({ g, p }, t) {
    if (t === 'shuffle') { g.shuffle(C); return }
    if (t) {
      g.move(t, 'other')
      g.shuffle(C)
      return yield* location({ g, p, t })
    }
  },
)
const citizen = ask(
  { card: 'better_citizen_program', choose: 'give-tag' },
  ({ g, p }: CardContext) => g.yes(C, msg('Give 1 tag'), p),
  function* ({ g }, yes) {
    if (yes) return yield* g.tag(1)
  },
)
const flag: Effect = function* (g, p) {
  p.marks.used = g.serial
  return yield* citizen({ g, p })
}
const loop: Effect = function* (g, p) {
  g.gain(C, 3, p)
}
const roots = (g: Game) => g.servers.filter(s => s.id.startsWith('remote')).flatMap(s => s.root)
const jumon = ask(
  { card: 'jumon', choose: 'remote-root' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place {0}', 2), roots(g), false, p),
  function* ({ g, p }, t) {
    if (t) g.placeAdvancement(t, 2, p)
  },
)
const daylight = cardRule(
  'broad_daylight',
  function* ({ g, p }: CardContext) {
    addCounters(g, p, 'agenda', g.corp.badPub)
  },
  child => child.mechanic === 'bad-publicity' || child.event === 'badPub',
)
const publicity = ask(
  { card: 'broad_daylight', choose: 'bad-publicity' },
  ({ g, p }: CardContext) => g.yes(C, msg('Take 1 bad publicity'), p),
  function* (data, yes) {
    if (yes) return yield* daylight.resolve(data, data.g.badPublicity(1))
    addCounters(data.g, data.p, 'agenda', data.g.corp.badPub)
  },
)
const source = (g: Game) =>
  [...g.corp.hand, ...g.corp.discard].filter(t => t.card.type === 'ice' && g.installServers(t).length)
const slots = (g: Game, t: Piece) =>
  g
    .installServers(t)
    .flatMap(s =>
      Array.from({ length: 1 + (g.servers.find(x => x.id === s.id)?.ice.length || 0) }, (_, position) => ({
        id: s.id,
        position,
        label: msg('{0} · position {1} from the server', serverName(s.label), position + 1),
      })),
    )
const slot = ask(
  { card: 'timely_public_release', choose: 'ice-position' },
  ({ g, t }: Target) =>
    g.choose(
      C,
      msg('Where should {0} be installed?', cardName(t)),
      slots(g, t).map((s, value) => ({ value, ...labeled(s.label) })),
      t,
    ),
  function* ({ g, t }, i) {
    const s = slots(g, t)[i]
    return yield* g.install(t, s.id, Infinity, s.position)
  },
)
const release = ask(
  { card: 'timely_public_release', choose: 'ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Install ice'), source(g), false, p, { installDiscount: Infinity }),
  function* (data, t) {
    if (t) return yield* slot({ ...data, t })
  },
)

export const kitaraAgendas: Record<string, Definition> = {
  ikawah_project: {
    ai: { stealCost: { clicks: 1, credits: 2 } },
    stealFee: () => 2,
    canSteal: g => g.runner.clicks >= 1,
    stealLabel: msg('spend 1 click'),
    beforeSteal: function* (g, p) {
      g.spendClicks(R, 1, p)
    },
  },
  bacterial_programming: { score: (g, p) => program({ g, p }), steal: (g, p) => program({ g, p }) },
  ssl_endorsement: {
    score: endorsement,
    steal: endorsement,
    stolenActive: true,
    scoreEffect: C,
    when: { turnStart: (g, p) => g.active === C && !!p.counters.credit },
    on: { turnStart: (g, p) => take({ g, p }) },
  },
  degree_mill: {
    canSteal: g => g.installed(R).length >= 2,
    stealLabel: msg('Shuffle 2 installed cards into the stack'),
    beforeSteal: (g, p) => tuition({ g, p }),
  },
  armed_intimidation: { score: (g, p) => armed({ g, p }) },
  city_works_project: {
    overadvanceBenefit: true,
    faceup: true,
    access: function* (g, p) {
      if (p.zone === 'installed') return yield* g.damage(2 + (p.counters.advancement || 0), 'meat', p)
    },
  },
  remote_enforcement: { score: (g, p) => enforce({ g, p }) },
  viral_weaponization: {
    score: function* (g, p) {
      p.marks.scored = g.serial
    },
    when: { turnEnd: (g, p) => p.marks.scored === g.serial },
    on: { turnEnd: (g, p) => g.damage(g.runner.hand.length, 'net', p) },
  },
  better_citizen_program: {
    when: {
      played: (g, p, t) => p.marks.used !== g.serial && firstRunEvent(t?.card, g.flags.playedRunEvent),
      install: (g, p, t) =>
        p.marks.used !== g.serial &&
        !g.flags.playedRunEvent &&
        !!t &&
        t.card.type === 'program' &&
        g.subtype(t, 'icebreaker'),
    },
    on: { played: flag, install: flag },
  },
  hyperloop_extension: { score: loop, steal: loop },
  jumon: { when: { turnEnd: g => g.active === C && !!roots(g).length }, on: { turnEnd: (g, p) => jumon({ g, p }) } },
  fly_on_the_wall: { score: g => g.tag(1) },
  broad_daylight: {
    score: (g, p) => publicity({ g, p }),
    abilities: paid(
      { effect: msg('{0} meat damage', 2) },
      msg('{0} meat damage', 2),
      (g, p) => g.damage(2, 'meat', p),
      needUnused,
      true,
    ),
  },
  timely_public_release: {
    score: function* (g, p) {
      addCounters(g, p, 'agenda', 1)
    },
    abilities: paid(
      { effect: msg('Install ice') },
      msg('Install ice'),
      (g, p) => release({ g, p }),
      agendaTarget(g => source(g).length > 0, msg('No eligible ice')),
    ),
  },
}
