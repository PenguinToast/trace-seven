import { hostedCredits } from '../shared/hostedCredits.ts'
import { type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { ability, atStart, C, gain, R, runnerTrash } from '../shared/assets.ts'
import { passAllRez, threatened } from '../shared/corpTiming.ts'
import { addCounters } from '../shared/counters.ts'
import { central } from '../shared/events.ts'
import { takeAmounts } from '../shared/amountSuggestions.ts'
import { campaignText, load, take } from '../shared/gateway.ts'
const attacked = (g: Game, p: Piece) => g.run?.server === p.server
const top = ask(
  { card: 'seidr_laboratories_destiny_defined', choose: 'top' },
  ({ g, p }: CardContext) => g.pick(C, msg('Top of R&D'), g.corp.discard, true, p),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'deck')
  },
)
const moon = cardRule(
  'estelle_moon',
  function* ({ g, p, n }: CardContext & { n: number }): Flow {
    g.gain(C, n * 2, p)
    return yield* g.draw(C, n)
  },
  { owns: child => child.trash },
)
const recycle = ask(
  { card: 'marilyn_campaign', choose: 'shuffle' },
  ({ g, p }: CardContext) => g.yes(C, msg('Shuffle into R&D'), p, 'optional'),
  function* ({ g, p }, yes): Flow {
    if (yes && p.zone === 'discard') {
      g.move(p, 'deck', C, 'shuffle')
      g.shuffle(C, { from: 'discard', count: 1 })
    }
  },
)
const install = ask(
  { card: 'ultraviolet_clearance', choose: 'install' },
  ({ g, p }: CardContext) =>
    g.pick(
      C,
      msg('Choose a card to install'),
      g.corp.hand.filter(t => g.canInstall(t)),
      true,
      p,
    ),
  function* ({ g }, t): Flow {
    if (t) return yield* g.install(t)
  },
)
const uv = cardRule('ultraviolet_clearance', (d: CardContext) => install(d), { owns: child => child.draw })
const clearance = cardRule(
  'black_level_clearance',
  function* ({ g, p, drew }: CardContext & { drew?: true }): Flow {
    if (drew) return yield* g.trashMany([p], C)
    if (!g.run?.ended) return
    g.gain(C, 5, p)
    return yield* clearance.resolve({ g, p, drew: true }, g.draw(C, 1))
  },
  { owns: child => child.draw || child.event === 'jackOut' || child.mechanic === 'run-interrupt' },
)
const black = ask(
  { card: 'black_level_clearance', choose: 'jack-out' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose one effect'),
      [
        { value: 'core', ...labeled(msg('{0} core damage', 1)) },
        ...(g.run!.flags.noJackOut ? [] : [{ value: 'jack', ...labeled(msg('Jack out')) }]),
      ],
      p,
    ),
  ({ g, p }, i) => (i ? clearance.resolve({ g, p }, g.jackOut()) : g.damage(1, 'core', p)),
)
const hunter = ask(
  { card: 'hunter_seeker', choose: 'trash' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash'), [...g.rig, ...g.installed(C)], false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) return yield* g.trashMany([t], C)
  },
)
const lynn = ask(
  { card: 'k_p_lynn', choose: 'tag' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Choose one effect'),
      [
        { value: 'tag', ...labeled(msg('Take 1 tag')) },
        { value: 'end', ...labeled(msg('End the run')) },
      ],
      p,
    ),
  function* ({ g, p }, i): Flow {
    if (i) {
      g.endRun()
      return
    }
    return yield* g.tag(1, false, p)
  },
)
const invest = ask(
  { card: 'long_term_investment', choose: 'withdraw' },
  ({ g, p }: CardContext) => g.choose(C, msg('Take credits'), takeAmounts(p.counters.credit), p),
  ({ g, p }, amount) => hostedCredits(g, p, { kind: 'reserve', amount }),
)
export const terminalCorp: Record<string, Definition> = {
  seidr_laboratories_destiny_defined: { on: { firstRunClickLost: (g, p) => top({ g, p }) } },
  estelle_moon: {
    when: {
      install: (_g, _p, t) =>
        t?.owner === C && !!t.server && !t.host && t.card.type !== 'ice' && !central.includes(t.server),
    },
    on: {
      install: function* (g, p) {
        addCounters(g, p, 'power', 1)
      },
    },
    abilities: ability({ cost: msg('Trash this card'), effect: msg('Draw cards') }, msg('Trash'), 0, (g, p) =>
      moon.resolve({ g, p, n: p.counters.power || 0 }, g.trashAsCost(p)),
    ),
  },
  marilyn_campaign: {
    rez: load(8, 'rez'),
    ...atStart(take(2, true)),
    orderText: campaignText(2),
    trash: function* (g, p) {
      if (p.marks.wasRezzed) return yield* recycle({ g, p })
    },
    ai: { startPayout: 2, deferredIncome: true },
  },
  ultraviolet_clearance: {
    play: function* (g, p) {
      g.gain(C, 10, p)
      return yield* uv.resolve({ g, p }, g.draw(C, 4))
    },
  },
  black_level_clearance: {
    smartRez: threatened,
    when: { success: attacked },
    on: { success: function* (g, p) {
      if (g.run && !g.run.ended) return yield* black({ g, p })
    } },
  },
  mason_bellamy: {
    when: {
      encounterEnd: (g, p, t) => t?.server === p.server && !!g.runner.clicks && !!g.run?.subs.some(s => s.broken),
    },
    on: {
      encounterEnd: function* (g, p) {
        g.changeClicks(R, -1, p)
      },
    },
  },
  skorpios_defense_systems_persuasive_power: { removeBeforeHeap: true },
  illegal_arms_factory: {
    ...atStart(function* (g, p) {
      g.gain(C, 1, p)
      return yield* g.draw(C, 1)
    }),
    trash: runnerTrash(g => g.badPublicity(1)),
  },
  mr_stone: { on: { tag: (g, p) => g.damage(1, 'meat', p) } },
  hunter_seeker: {
    playRestriction: g => (g.flags.lastSteal ? undefined : msg('Requires an agenda stolen last turn.')),
    play: (g, p) => hunter({ g, p }),
  },
  k_p_lynn: {
    ...passAllRez,
    when: { passAllIce: attacked },
    on: { passAllIce: (g, p) => lynn({ g, p }) },
  },
  honeyfarm: {
    revealFromRD: true,
    access: function* (g, p) {
      g.gain(R, -1, p)
    },
  },
  long_term_investment: {
    ...atStart(function* (g, p) {
      g.store(p, 2)
    }),
    abilities: ability(
      { effect: msg('Take credits') },
      msg('Take credits'),
      1,
      (g, p) => invest({ g, p }),
      (_g, p) => (p.counters.credit >= 8 ? undefined : msg('Requires {0} on this card.', msg('{0}₡', 8))),
    ),
  },
  ipo: { play: gain(13) },
}
