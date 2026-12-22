import { suggestAmount } from '../shared/amountSuggestions.ts'
import { preventDamage } from '../../actionTerms.ts'
import { registry, type CardContext, type Definition, type Flow, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import type { Match } from '../../match.ts'
import { joinMessages, labeled, msg, opaque } from '../../messages.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { ability, adv, atStart, gain, ice } from '../shared/assets.ts'
import { threatened } from '../shared/corpTiming.ts'
import { amounts, C, needLastSuccess, psi, R, remote } from '../shared/events.ts'
import { swapIce } from '../shared/ice.ts'

const tennin = ask({ card: 'tennin_institute_the_secrets_within', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place advancement counters'), [...g.installed(C), ...g.rig], true, p),
  function* ({ g, p }, t): Flow { if (t) g.placeAdvancement(t, 1, p) })

const field = psi('psychic_field')
type Kyu = CardContext & { amount: number }
const kyuChoice = ask({ card: 'shi_kyu', choose: 'damage-or-agenda' },
  ({ g, p, amount }: Kyu) => g.choose(R, msg('Choose one effect'), [
    { value: 'damage', ...labeled(msg('{0} net damage', amount)), subEffect: { damage: amount } },
    { value: 'agenda', ...labeled(msg('Add to your score area for −1 agenda point')) },
  ], p),
  function* ({ g, p, amount }, i): Flow {
    if (!i) return yield* g.damage(amount, 'net', p)
    g.addToScore(p, R, -1)
  })
const kyuCost = cardRule('shi_kyu', kyuChoice, child => child.paying)
const kyu = ask({ card: 'shi_kyu', choose: 'amount' },
  ({ g, p }: CardContext) => {
    const max = g.money(C)
    // The first potentially lethal hit, or one credit if that is out of reach.
    // The Runner can still prevent damage or take the negative agenda.
    const lethal = g.runner.hand.length + 1
    const offers = suggestAmount(amounts(max), lethal <= max ? lethal : 1, n =>
      joinMessages([msg('Pay {0}₡', n), joinMessages([msg('{0} net damage', n), msg('−1 agenda point')], ' / ')]))
    return g.choose(C, msg('spend how many credits?'), offers, p)
  },
  ({ g, p }, amount) => kyuCost.resolve({ g, p, amount }, g.fund(C, amount)))
type Target = CardContext & { t: Piece }
const second = ask({ card: 'tenma_line', choose: 'second' },
  ({ g, p, t }: Target) => g.pick(C, msg('Swap with which ice?'), ice(g).filter(q => q !== t), false, p),
  function* ({ g, t }, u): Flow { if (u) swapIce(g, t, u, C) })
const first = ask({ card: 'tenma_line', choose: 'first' },
  ({ g, p }: CardContext) => g.pick(C, msg('Swap'), ice(g), false, p),
  function* (data, t): Flow { if (t) return yield* second({ ...data, t }) })
const cast = ask({ card: 'cerebral_cast', choose: 'tag-or-damage' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose one effect'), [
    { value: 'tag', ...labeled(msg('Take 1 tag')) },
    { value: 'core', ...labeled(msg('Suffer 1 core damage')) },
  ], p),
  ({ g, p }, i) => i ? g.damage(1, 'core', p) : g.tag(1, false, p))
const medical = cardRule('medical_research_fundraiser', function* ({ g, p }: CardContext): Flow {
  g.gain(R, p.id === 'reboot_medical_research_fundraiser' ? 2 : 3, p)
}, child => child.event === 'agendaOpCredit')

const mushin = cardRule('mushin_no_shin', function* ({ g, p, t }: Target): Flow {
  if (t.zone !== 'installed') return
  g.placeAdvancement(t, 3, p)
  t.marks.noScoreRez = g.serial
  t.marks.noRezThrough = g.serial + 1
  turnChoice(g, p, { card: t, rule: 'scoreRezLock' })
}, child => child.install)
const mushinPick = ask({ card: 'mushin_no_shin', choose: 'new-server' },
  ({ g, p }: CardContext) => g.pick(C, msg('Install'), g.corp.hand.filter(t =>
    ['asset', 'agenda', 'upgrade'].includes(t.card.type) && g.canInstall(t) && registry[t.id].location?.('new') !== false), false, p),
  function* ({ g, p }, t): Flow { if (t) return yield* mushin.resolve({ g, p, t }, g.install(t, 'new')) })
const tori = cardRule('tori_hanzo', function* ({ g, p }: CardContext): Flow {
  g.flags['damage:net'] = 0
  return yield* g.damage(1, 'core', p)
}, child => child.paying)
const toriCost = abilityCost(2)
const toriAsk = optionalQuestion({ card: 'tori_hanzo', choose: 'replace' }, {
  ready: toriCost.ready,
  offer: ({ g, p }) => {
    const terms = preventDamage(g.flags['damage:net'], { cost: toriCost.cost, detail: msg('Do 1 core damage') })
    return g.yes(C, { prompt: msg('Pay 2₡ to do 1 core damage?'), yes: terms.effect, yesTerms: terms, no: msg('Decline') }, p)
  },
  resolve: function* (data, yes) {
    if (yes) return yield* tori.resolve(data, toriCost.pay(data))
  },
})

const plan = ask({ card: 'plan_b', choose: 'score' },
  ({ g, p }: CardContext) => g.pick(C, msg('Score an agenda.'), g.corp.hand.filter(t =>
    t.card.type === 'agenda' && (g as Match).advancement(t) <= adv(p)), true, p),
  function* ({ g }, t): Flow {
    if (t) { g.revealCards(C, [t]); return yield* (g as Match).agenda(t, C, true) }
  })
const track = ask({ card: 'fast_track', choose: 'agenda' },
  ({ g, p }: CardContext) => g.pick(C, msg('Add a card to HQ'), g.corp.deck.filter(t => t.card.type === 'agenda'), true, p, { verb: 'To HQ' }),
  function* ({ g }, t): Flow {
    if (t) { g.revealCards(C, [t]); g.move(t, 'hand') }
    g.shuffle(C)
  })

export const honorCorp: Record<string, Definition> = {
  harmony_medtech_biomedical_pioneer: { mod: { sharedGoal: () => -1 } },
  nisei_division_the_next_generation: { psiIncome: 1 },
  tennin_institute_the_secrets_within: {
    when: { turnStart: g => g.active === C && !g.flags.lastSuccess },
    on: { turnStart: (g, p) => tennin({ g, p }) },
  },
  chairman_hiro: { mod: { opposingHandSize: () => -2 }, trash: function* (g, p) {
    if (p.marks.accessTrash) g.addToScore(p, R, 2)
  } },
  mental_health_clinic: { ...atStart(gain(1)), mod: { opposingHandSize: () => 1 } },
  psychic_field: {
    when: { access: (_g, p) => p.zone === 'installed', expose: (_g, p, t) => p === t },
    access: field, on: { expose: field }, psi: {
      match: msg('No effect'), differ: msg('{0} net damage', opaque('X')),
      resolve: function* ({ g, p }, different) { if (different) return yield* g.damage(g.runner.hand.length, 'net', p) },
    },
  },
  shi_kyu: { when: { access: (_g, p) => p.zone !== 'deck' }, access: (g, p) => kyu({ g, p }) },
  tenma_line: { abilities: ability({ effect: msg('Swap two pieces of ice?') }, msg('Swap'), 1,
    (g, p) => first({ g, p }), g => ice(g).length >= 2 ? undefined : msg('Install at least 2 pieces of ice.')) },
  cerebral_cast: { playRestriction: needLastSuccess, play: psi('cerebral_cast'), psi: {
    match: msg('No effect'), differ: msg('1 tag or 1 core damage'),
    resolve: function* (data, different) { if (different) return yield* cast(data) },
  } },
  medical_research_fundraiser: { play: (g, p) => medical.resolve({ g, p }, g.gainFrom(p, 8)) },
  mushin_no_shin: { play: (g, p) => mushinPick({ g, p }) },
  neotokyo_grid: { firstRootAdvanceIncome: 1 },
  tori_hanzo: {
    smartRez: threatened, firstNetThisRun: true,
    when: { beforeDamage: (g, p) => !!g.run && g.run.server === p.server && g.run.flags.firstCorpNet === g.flags.damageBatch &&
      g.flags['damage:net'] > 0 },
    on: { beforeDamage: toriAsk },
  },
  plan_b: { advanceable: true, access: (g, p) => plan({ g, p }) },
  diversified_portfolio: { play: (g, p) => g.gainFrom(p, g.servers.filter(s => remote(s) && s.root.length).length) },
  fast_track: { ai: { searchToHand: { type: 'agenda' } }, play: (g, p) => track({ g, p }) },
}
