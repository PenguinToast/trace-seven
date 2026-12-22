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
import { joinMessages, labeled, msg, named } from '../../messages.ts'
import { def, printed } from '../../pieces.ts'
import { installFee } from '../../installPlan.ts'
import { rezFee, rezReason } from '../../rez.ts'
import type { Match } from '../../match.ts'
import { ability, atStart, C, R } from '../shared/assets.ts'
import { first } from '../shared/characters.ts'
import { encounterRez, threatened } from '../shared/corpTiming.ts'
import { needTag } from '../shared/events.ts'
import { forfeit } from '../shared/extras.ts'
import { campaignText, load, take } from '../shared/gateway.ts'

const archivesHQ = (g: Game) => [...g.corp.hand, ...g.corp.discard]
const sol = ask(
  { card: 'new_angeles_sol_your_news', choose: 'current' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose a card to play.'),
      archivesHQ(g).filter(q => g.subtype(q, 'current') && g.canPlay(q)),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.play(t)
  },
)
const current = (g: Game, p: Piece) => sol({ g, p })
const lily = ask(
  { card: 'lily_lockwell', choose: 'operation' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Top of R&D'),
      g.corp.deck.filter(t => t.card.type === 'operation'),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) {
      g.revealCards(C, [t])
      g.move(t, 'other')
    }
    g.shuffle(C)
    if (t) {
      g.move(t, 'deck')
      g.corp.deck.splice(g.corp.deck.indexOf(t), 1)
      g.corp.deck.unshift(t)
    }
  },
)
const lilyPay = cardRule('lily_lockwell', (data: CardContext) => lily(data), {
  owns: child => child.event === 'removeTag',
})
const team = ask(
  { card: 'news_team', choose: 'accept' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose one effect'),
      [
        { value: 'tag', ...labeled(msg('Take 2 tags')) },
        { value: 'points', ...labeled(named('{n} agenda point', { n: -1 })) },
      ],
      p,
    ),
  function* ({ g, p }, i): Flow {
    if (!i) return yield* g.tag(2, false, p)
    g.addToScore(p, R, -1)
  },
)
const bottom = ask(
  { card: 'shannon_claire', choose: 'agenda' },
  ({ g, p, rd }: CardContext & { rd: boolean }) =>
    g.pick(
      C,
      msg('Bottom of R&D'),
      (rd ? g.corp.deck : g.corp.discard).filter(t => t.card.type === 'agenda'),
      rd,
      p,
    ),
  function* ({ g, rd }, t): Flow {
    if (t) {
      g.revealCards(C, [t])
      g.move(t, 'other')
    }
    if (rd) g.shuffle(C)
    if (t) {
      g.move(t, 'deck')
      g.corp.deck.splice(g.corp.deck.indexOf(t), 1)
      g.corp.deck.push(t)
    }
  },
)
const pile = ask(
  { card: 'shannon_claire', choose: 'pile' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      msg('Choose an agenda'),
      [
        { value: 'rd', ...labeled(msg('R&D')) },
        { value: 'archives', ...labeled(msg('Archives')) },
      ],
      p,
    ),
  (data, i) => bottom({ ...data, rd: i === 0 }),
)
const claire = cardRule('shannon_claire', (data: CardContext) => pile(data), { owns: child => child.trash })
const cycle = ask(
  { card: '24_7_news_cycle', choose: 'agenda' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose an agenda'),
      g.corp.scored.filter(q => def(q).score),
      false,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.repeatScore(t)
  },
)
const surrender = ask(
  { card: '24_7_news_cycle', choose: 'forfeit' },
  ({ g, p }: CardContext) => g.pick(C, msg('Forfeit an agenda'), g.corp.scored, false, p, { purpose: 'forfeit' }),
  function* ({ g }, t): Flow {
    if (t) return yield* forfeit(g, t)
  },
)
type Ads = CardContext & { n: number }
const ads = cardRule(
  'ad_blitz',
  function* (data: Ads): Flow {
    if (data.n) return yield* ad(data)
  },
  { owns: child => child.mechanic === 'install-and-rez' },
)
const advertisements = (g: Game) => archivesHQ(g).filter(t =>
  g.subtype(t, 'advertisement') && g.canInstall(t) && (g.legacyChoices || !rezReason(g as Match, t)))
const ad = ask(
  { card: 'ad_blitz', choose: 'install' },
  ({ g, p }: Ads) =>
    g.pick(
      C,
      msg('Install and rez'),
      advertisements(g),
      false,
      p,
    ),
  function* ({ g, p, n }, t): Flow {
    if (!t) return
    return yield* ads.resolve({ g, p, n: n - 1 }, g.installAndRez(t, 0))
  },
)
const media = ask(
  { card: 'media_blitz', choose: 'copy' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose an agenda'), g.runner.scored, false, p),
  function* ({ p }, t): Flow {
    if (t) p.marks['copiedAgenda:' + t.id] = 1
  },
)
const allResources = (g: Game) =>
  g.trashMany(
    g.rig.filter(t => printed(t)?.type === 'resource'),
    C,
  )
const seeing = ask(
  { card: 'the_all_seeing_i', choose: 'prevent' },
  ({ g, p }: CardContext) => g.yes(R, msg('Remove 1 bad publicity?'), p, 'optional'),
  function* ({ g }, yes): Flow {
    if (yes) g.removeBadPublicity(1)
    else return yield* allResources(g)
  },
)
const program = ask(
  { card: 'keegan_lane', choose: 'program' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Trash a program'),
      g.rig.filter(t => printed(t)?.type === 'program'),
      false,
      p,
      { purpose: 'trash' },
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.trashMany([t], C)
  },
)
const lane = cardRule(
  'keegan_lane',
  function* ({ g, p, paid }: CardContext & { paid?: true }): Flow {
    if (paid) return yield* program({ g, p })
    return yield* lane.resolve({ g, p, paid: true }, g.removeTags(1, p))
  },
  { owns: child => child.event === 'removeTag' || child.trash },
)
const tag = (g: Game) => (g.runner.tags > 0 ? undefined : msg('Remove 1 tag'))
const here = (g: Game, p: Piece) => duringRun(g) && g.run!.server === p.server

const runnerTraceCreditStep = 2

export const destinyCorp: Record<string, Definition> = {
  new_angeles_sol_your_news: { on: { score: current, steal: current } },
  spark_agency_worldswide_reach: first(
    'Credit loss',
    'rez',
    function* (g, p) {
      if (g.runner.credits) g.gain(R, -1, p)
    },
    (g, _p, t) => !!t && g.subtype(t, 'advertisement'),
  ),
  lily_lockwell: {
    rez: g => g.draw(C, 3),
    abilities: ability(
      { cost: msg('Remove 1 tag'), effect: msg('Top of R&D') },
      msg('Search R&D?'),
      1,
      (g, p) => lilyPay.resolve({ g, p }, g.removeTags(1, p)),
      tag,
    ),
  },
  news_team: { revealFromRD: true, access: (g, p) => team({ g, p }) },
  shannon_claire: {
    abilities: historicalModes(
      ability({ effect: joinMessages([msg('Draw 1 card'), msg('Bottom of R&D')]) }, msg('Draw 1'), 1, function* (g) {
        const card = g.corp.deck.pop()
        if (card) g.corp.deck.unshift(card)
        return yield* g.draw(C, 1)
      }),
      abilityMode('search', ability({ cost: msg('Trash this card'), effect: msg('Bottom of R&D') }, msg('Trash'), 0, (g, p) =>
        claire.resolve({ g, p }, g.trashAsCost(p)),
      )),
    ),
  },
  victoria_jenkins: {
    mod: { opposingClicks: () => -1 },
    trash: function* (g, p) {
      if (p.marks.accessTrash) g.addToScore(p, R, 2)
    },
  },
  reality_threedee: {
    rez: g => g.badPublicity(1),
    ...atStart(function* (g, p) {
      g.gain(C, needTag(g) ? 1 : 2, p)
    }),
  },
  '24_7_news_cycle': {
    ai: { forfeitReplayScore: 1 },
    payExtraRestriction: g => (g.corp.scored.length ? undefined : msg('Forfeit an agenda')),
    payExtra: (g, p) => surrender({ g, p }),
    play: (g, p) => cycle({ g, p }),
  },
  ad_blitz: {
    variableCost: (g, p, adjustment, waiveAdditional) => {
      const max = g.money(C, 'play', p) - adjustment
      const minimum = waiveAdditional ? 0 : g.mod('additionalPlayCost', p)
      // Plan with current prices in new remotes and ordinary credits.
      // Conditional funding and future install/rez effects remain optional.
      const costs = advertisements(g).map(t => installFee(g, t) + rezFee(g as Match, t)).sort((a, b) => a - b)
      let suggested = 0, available = g.corp.credits
      for (const cost of costs) {
        if (suggested >= max || available - cost < Math.max(minimum, suggested + 1 + adjustment)) break
        suggested++
        available -= cost
      }
      return { max, suggested, prompt: msg('spend how many credits?') }
    },
    play: function* (g, p) {
      if (p.marks.x) return yield* ad({ g, p, n: p.marks.x })
    },
  },
  media_blitz: { copiesAgendaText: true, play: (g, p) => media({ g, p }) },
  the_all_seeing_i: { playRestriction: needTag, play: (g, p) => (g.corp.badPub ? seeing({ g, p }) : allResources(g)) },
  surveillance_sweep: { mod: { reverseTrace: g => +duringRun(g) } },
  keegan_lane: {
    smartRez: threatened,
    abilities: ability(
      { cost: joinMessages([msg('Trash this card'), msg('Remove 1 tag')]), effect: msg('Trash 1 program') },
      msg('Trash'),
      0,
      (g, p) => lane.resolve({ g, p }, g.trashAsCost(p)),
      (g, p) => (here(g, p) ? tag(g) : msg('Only during a run on this server.')),
    ),
  },
  rutherford_grid: {
    ...encounterRez('root', () => true, threatened),
    mod: { traceStrength: (g, p) => here(g, p) ? (p.id === 'reboot_rutherford_grid' ? 3 : 2) : 0 },
  },
  launch_campaign: {
    rez: load(6, 'rez'),
    ...atStart(take(2, true)),
    orderText: campaignText(2),
    ai: { startPayout: 2, deferredIncome: true },
  },
  net_quarantine: {
    scoreEffect: C,
    mod: { ignoreTraceLink: g => Number(g.flags.traces === 1) },
    runnerTraceIncome: bid => Math.floor(bid / runnerTraceCreditStep),
    ai: { ignoreFirstTraceLink: true, runnerTraceCreditStep },
  },
}
