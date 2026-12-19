import { needRun, needUnused } from '../../activated.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg, named } from '../../messages.ts'
import { immuneToTrash } from '../../pieces.ts'
import { tagCount } from '../../requirements.ts'
import { ability } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck, searchToHQ } from '../shared/deck.ts'
import { C, R, amounts, resolveTrace } from '../shared/events.ts'
import { paid } from '../shared/extras.ts'
import { swapIce } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'

const randomBottom = (g: Game, n: number) => {
  const cards = g.runner.hand
  while (n-- && cards.length) placeOnDeck(g, cards[g.random(cards.length)], 'bottom')
}
const wave = ask(
  { card: 'next_wave_2', choose: 'core-damage' },
  ({ g, p }: CardContext) => g.yes(C, msg('1 core damage'), p),
  function* ({ g, p }, yes) {
    if (yes) return yield* g.damage(1, 'core', p)
  },
)
const rewire = cardRule(
  'brain_rewiring',
  function* ({ g, n }: CardContext & { n: number }) {
    randomBottom(g, n)
    return yield* g.draw(R, 1)
  },
  child => child.paying,
)
const spend = ask(
  { card: 'brain_rewiring', choose: 'credit-count' },
  ({ g, p }: CardContext) => {
    const max = g.money(C), grip = g.runner.hand.length
    const move = joinMessages([msg('Grip'), msg('Bottom of stack')], ' → ')
    const options = amounts(max).map(o => ({
      ...o, amountOffer: {
        value: o.mode, preferred: o.mode === Math.min(max, grip),
        heading: joinMessages([move, msg('{0}', Math.min(o.mode, grip))]),
        preview: joinMessages([msg('Pay {0}₡', o.mode), named('Runner draws {n} card', { n: 1 })]),
      },
    }))
    return g.choose(C, cardName(p), [...options, { value: -1, ...labeled(msg('Decline')) }], p)
  },
  function* ({ g, p }, n) {
    if (n <= g.money(C)) return yield* rewire.resolve({ g, p, n }, g.fund(C, n))
  },
)
const field = cardRule(
  'successful_field_test',
  function* (data: CardContext): Flow {
    return yield* install(data)
  },
  { owns: child => child.installing },
)
const install = ask(
  { card: 'successful_field_test', choose: 'install-from-hq' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Install'),
      g.corp.hand.filter(t => t.card.type !== 'operation' && g.destinations(t).length > 0),
      true,
      p,
      { installDiscount: Infinity, declineLabel: 'Done' },
    ),
  function* (data, t): Flow {
    if (t) return yield* field.resolve(data, data.g.install(t, undefined, Infinity))
  },
)
const sales = cardRule(
  'illicit_sales',
  function* ({ g, p }: CardContext) {
    g.gain(C, 3 * g.corp.badPub, p)
  },
  child => child.mechanic === 'bad-publicity' || child.event === 'badPub',
)
const illicit = ask(
  { card: 'illicit_sales', choose: 'bad-publicity' },
  ({ g, p }: CardContext) => g.yes(C, msg('Take 1 bad publicity'), p),
  function* (data, yes) {
    if (yes) return yield* sales.resolve(data, data.g.badPublicity(1))
    data.g.gain(C, 3 * data.g.corp.badPub, data.p)
  },
)
const graft = selectCards(
  'graft',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Add to HQ'),
    focus: p,
    pieces: g.corp.deck,
    count: 3,
    optional: true,
    verb: 'Add',
  }),
  function* ({ g }, picked) {
    searchToHQ(g, picked, true)
  },
)
const retrain = cardRule(
  'reeducation',
  function* ({ g, n }: CardContext & { n: number }) {
    if (g.runner.hand.length >= n) randomBottom(g, n)
  },
  child => child.draw,
)
const education = selectCards(
  'reeducation',
  ({ g, p }: CardContext) => ({
    side: C,
    prompt: msg('Bottom of R&D'),
    focus: p,
    pieces: g.corp.hand,
    count: g.corp.hand.length,
    optional: true,
    verb: 'Move',
  }),
  function* ({ g, p }, picked) {
    for (const t of picked) placeOnDeck(g, t, 'bottom')
    if (picked.length) return yield* retrain.resolve({ g, p, n: picked.length }, g.draw(C, picked.length))
  },
)
const grip = selectCards(
  'armored_servers',
  ({ g, p, count }: CardContext & { count: number }) => ({
    side: R,
    pieces: g.runner.hand,
    count,
    focus: p,
    purpose: 'trash',
    verb: 'Trash',
    prompt: msg('Trash from grip to break or jack out'),
  }),
  ({ g }, ts) => g.trashMany(ts, R, 'cost'),
)
const armor = (_g: Game, p: Piece) => !!p.marks.gripCost
const meteor = ask(
  { card: 'meteor_mining', choose: 'income-or-damage' },
  ({ g, p }: CardContext) =>
    g.choose(
      C,
      cardName(p),
      [msg('Gain {0}₡', 7), msg('Decline'), ...(tagCount(g) >= 2 ? [msg('{0} meat damage', 7)] : [])].map((m, value) => ({
        value,
        ...labeled(m),
      })),
      p,
    ),
  function* ({ g, p }, i) {
    if (!i) g.gain(C, 7, p)
    if (i === 2) return yield* g.damage(7, 'meat', p)
  },
)
type Duel = CardContext & { corp: boolean }
const standoff = cardRule(
  'standoff',
  function* (data: Duel): Flow {
    return yield* duel(data)
  },
  child => child.trash,
)
const duel = ask(
  { card: 'standoff', choose: 'trash-to-continue' },
  ({ g, p, corp }: Duel) =>
    g.pick(corp ? C : R, msg('Trash'), g.installed(corp ? C : R).filter(t => !immuneToTrash(t)), true, p, { purpose: 'trash' }),
  function* ({ g, p, corp }, t): Flow {
    if (t) return yield* standoff.resolve({ g, p, corp: !corp }, g.trashAsCost(t))
    if (!corp) {
      g.gain(C, 5, p)
      return yield* g.draw(C, 1)
    }
  },
)
const ice = (g: Game) => g.servers.flatMap(s => s.ice)
const second = ask(
  { card: 'mandatory_seed_replacement', choose: 'swap-with' },
  ({ g, t }: CardContext & { t: Piece }) =>
    g.pick(
      C,
      msg('Move ice'),
      ice(g).filter(i => i !== t),
      true,
      t,
    ),
  function* ({ g, p, t }, other): Flow {
    if (other) swapIce(g, t, other, C)
    return yield* swap({ g, p })
  },
)
const swap = ask(
  { card: 'mandatory_seed_replacement', choose: 'swap-ice' },
  ({ g, p }: CardContext) =>
    g.pick(C, msg('Move ice'), ice(g).length < 2 ? [] : ice(g), true, p, { declineLabel: 'Done' }),
  function* (data, t): Flow {
    if (t) return yield* second({ ...data, t })
  },
)

export const redSandAgendas: Record<string, Definition> = {
  next_wave_2: {
    score: function* (g, p) {
      if (ice(g).some(t => t.rezzed && g.subtype(t, 'next'))) return yield* wave({ g, p })
    },
  },
  brain_rewiring: { score: (g, p) => spend({ g, p }) },
  elective_upgrade: {
    ai: { agendaAction: { clicks: 2, once: true } },
    score: function* (g, p) {
      addCounters(g, p, 'agenda', 2)
    },
    abilities: paid(
      { effect: msg('Gain 2 clicks') },
      msg('Gain 2 clicks'),
      function* (g, p) {
        g.changeClicks(C, 2, p)
      },
      needUnused,
      true,
    ),
  },
  successful_field_test: { score: (g, p) => install({ g, p }) },
  armored_servers: {
    persistent: { on: ['beforeBreak', 'jackOut'] },
    when: { beforeBreak: armor, jackOut: armor },
    on: {
      beforeBreak: (g, p) =>
        grip({
          g,
          p,
          count: g.run!.flags.gripRunCost * Object.keys(g.run!.boosts).filter(k => k.startsWith('breaking:')).length,
        }),
      jackOut: (g, p) => grip({ g, p, count: g.run!.flags.gripRunCost }),
    },
    score: function* (g, p) {
      addCounters(g, p, 'agenda', 1)
    },
    abilities: paid(
      { effect: msg('Trash from grip to break or jack out') },
      msg('Trash'),
      function* (g, p) {
        const flags = g.run!.flags
        if (!flags.gripRunCost) (g.run!.persistent ??= []).push(p.snapshot({ marks: { gripCost: 1 } }))
        flags.gripRunCost = (flags.gripRunCost || 0) + 1
      },
      needRun,
    ),
  },
  illicit_sales: { score: (g, p) => illicit({ g, p }) },
  graft: { score: (g, p) => graft({ g, p }) },
  paper_trail: {
    score: resolveTrace({ print: 'paper_trail' }, 6),
    traces: {
      play: {
        consequenceMessage: msg('Trash all connections and jobs'),
        success: g =>
          g.trashMany(
            g.rig.filter(t => t.card.type === 'resource' && (g.subtype(t, 'connection') || g.subtype(t, 'job'))),
            C,
          ),
      },
    },
  },
  obokata_protocol: {
    stealDamageCost: 4,
    stealLabel: msg('{0} net damage', 4),
    beforeSteal: (g, p) => g.damage(4, 'net', p, true),
  },
  escalate_vitriol: {
    abilities: ability(
      { effect: msg('Gain credits'), creditGain: true },
      msg('Gain credits'),
      1,
      function* (g, p) {
        g.gain(C, tagCount(g), p)
      },
      needUnused,
    ),
  },
  reeducation: { score: (g, p) => education({ g, p }) },
  meteor_mining: { score: (g, p) => meteor({ g, p }) },
  standoff: { score: (g, p) => duel({ g, p, corp: false }) },
  mandatory_seed_replacement: { score: (g, p) => swap({ g, p }) },
  water_monopoly: { mod: { installCost: (g, _p, t) => +(t?.card.type === 'resource' && !g.subtype(t, 'virtual')) } },
  cfc_excavation_contract: {
    score: function* (g, p) {
      g.gain(C, 2 * g.installed(C).filter(t => t.rezzed && g.subtype(t, 'bioroid')).length, p)
    },
  },
  ar_enhanced_security: { when: { trash: (_g, _p, t) => t?.marks.runnerTrash === 1 }, on: { trash: g => g.tag(1) } },
}
