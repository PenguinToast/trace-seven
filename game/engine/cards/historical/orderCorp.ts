import { abilityMode, combineAbilities, type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { canAdvance } from '../../pieces.ts'
import { tagCount } from '../../requirements.ts'
import { purge } from '../../purge.ts'
import { ability, adv, atStart, cashOut, ice } from '../shared/assets.ts'
import { threatened } from '../shared/corpTiming.ts'
import { addCounters, spentAgenda } from '../shared/counters.ts'
import { C, central, R } from '../shared/events.ts'
import { eSub } from '../shared/ice.ts'

type Target = CardContext & { t: Piece }
const argus = ask({ card: 'argus_security_protection_guaranteed', choose: 'tag-or-damage' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose one effect'), [
    { value: 'tag', ...labeled(msg('Take 1 tag')) },
    { value: 'damage', ...labeled(msg('{0} meat damage', 2)) },
  ], p),
  ({ g, p }, i) => i ? g.damage(2, 'meat', p) : g.tag(1, false, p))
const titan = ask({ card: 'titan_transnational_investing_in_your_future', choose: 'counter' },
  ({ g, t }: Target) => g.yes(C, msg('Place 1 agenda counter on {0}?', cardName(t)), t, 'optional'),
  function* ({ g, p, t }, yes): Flow { if (yes) addCounters(g, t, 'agenda', 1, p) })
const toIce = ask({ card: 'constellation_protocol', choose: 'to' },
  ({ g, p, t }: Target) => g.pick(C, msg('Place advancement counters'), ice(g).filter(q => canAdvance(q) && q !== t), false, p),
  function* ({ g, t }, q): Flow { if (q) g.moveAdvancement(t, q, 1) })
const fromIce = ask({ card: 'constellation_protocol', choose: 'from' },
  ({ g, p }: CardContext) => g.pick(C, msg('Move 1 advancement counter'), ice(g).filter(t =>
    adv(t) > 0 && ice(g).some(q => q !== t && canAdvance(q))), true, p),
  function* (data, t): Flow { if (t) return yield* toIce({ ...data, t }) })
const counters = (g: Game) => g.corp.scored.filter(t => t.counters.agenda > 0)
const yale = ask({ card: 'mark_yale', choose: 'spend' },
  ({ g, p }: CardContext) => g.pick(C, msg('Spend 1 agenda counter'), counters(g), false, p),
  function* ({ g, p }, t): Flow {
    if (t) { addCounters(g, t, 'agenda', -1, p); spentAgenda(g); g.gain(C, 2, p) }
  })
const space = ask({ card: 'space_camp', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place advancement counters'), g.installed(C).filter(canAdvance), true, p),
  function* ({ g, p }, t): Flow { if (t) g.placeAdvancement(t, 1, p) })
const clean = ask({ card: 'housekeeping', choose: 'trash' },
  ({ g, p }: CardContext) => g.pick(R, msg('Trash a card from the grip'), g.runner.hand, false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow { if (t) return yield* g.trashMany([t], R) })
const hosted = (card: string): Definition => {
  const choose = ask({ card, choose: 'host-rezzed-ice' },
    ({ g, p }: CardContext) => g.pick(C, msg('Choose ice'), ice(g).filter(t => t.rezzed), false, p),
    function* ({ g, p }, t): Flow { if (t) g.host(t, p) })
  return { hostedCondition: true, play: (g, p) => choose({ g, p }) }
}
const twins = cardRule('the_twins', function* ({ g, t }: Target): Flow {
  if (t.zone === 'installed' && t.rezzed) return yield* g.encounterIce(t)
}, { owns: child => child.trash })
const twinCopy = ask({ card: 'the_twins', choose: 'copy' },
  ({ g, p, t }: Target) => g.pick(C, msg('Reveal and trash {0}', cardName(t)), g.corp.hand.filter(q => q.id === t.id), true, p),
  function* (data, copy): Flow {
    if (copy) {
      data.g.revealCards(C, [copy])
      return yield* twins.resolve(data, data.g.trashMany([copy], C))
    }
  })
const suite = cardRule('cyberdex_virus_suite', ({ g }: CardContext) => purge(g), { owns: child => child.trash })
const virus = ask({ card: 'cyberdex_virus_suite', choose: 'purge' },
  ({ g, p }: CardContext) => g.yes(C, msg('Purge virus counters?'), p, 'optional'),
  function* ({ g }, yes): Flow { if (yes) return yield* purge(g) })

export const orderCorp: Record<string, Definition> = {
  argus_security_protection_guaranteed: { on: { steal: (g, p) => argus({ g, p }) } },
  gagarin_deep_space_expanding_the_horizon: { mod: { accessCost: (_g, _p, t) =>
    +(!!t?.server && !t.host && t.card.type !== 'ice' && !central.includes(t.server)) } },
  titan_transnational_investing_in_your_future: {
    on: { score: (g, p, t) => titan({ g, p, t: t! }) },
  },
  constellation_protocol: atStart((g, p) => fromIce({ g, p })),
  mark_yale: {
    agendaCounterIncome: 1,
    abilities: combineAbilities(cashOut(0, () => 2)!, abilityMode('spend-counter', ability({ cost: msg('Spend 1 agenda counter'), effect: msg('Gain {0}₡', 2) },
      msg('Gain {0}₡', 2), 0, (g, p) => yale({ g, p }), g => counters(g).length ? undefined : msg('No agenda counters')))),
  },
  space_camp: { revealFromRD: true, access: (g, p) => space({ g, p }) },
  the_board: {
    mod: { points: (g, _p, t) => t && g.runner.scored.includes(t) ? -1 : 0 },
    trash: function* (g, p) { if (p.marks.accessTrash) g.addToScore(p, R, 2) },
  },
  housekeeping: {
    when: { install: (g, _p, t) => t?.owner === R &&
      ['hardware', 'program', 'resource'].reduce((n, key) => n + (g.flags['install:' + key] || 0), 0) === 1 },
    on: { install: (g, p) => clean({ g, p }) },
  },
  patch: { ...hosted('patch'), mod: { strength: (_g, p, t) => p.host === t ? (p.id === 'reboot_patch' ? 3 : 2) : 0 } },
  traffic_accident: { playRestriction: g => tagCount(g) >= 2 ? undefined : msg('Requires 2 tags.'),
    play: (g, p) => g.damage(2, 'meat', p) },
  the_twins: {
    smartRez: threatened, when: { passIce: (_g, p, t) => !!t?.rezzed && t.server === p.server },
    on: { passIce: (g, p, t) => twinCopy({ g, p, t: t! }) },
  },
  sub_boost: { ...hosted('sub_boost'), mod: { 'subtype:barrier': (_g, p, t) => +(p.host === t) }, encounterGrantedSub: eSub },
  dedicated_technician_team: { recurring: 2, fundsLocalInstall: true,
    creditFor: (_g, p, purpose, t) => purpose === 'install' && t?.card.type === 'ice' && !!t.marks['installing:' + p.server] },
  cyberdex_virus_suite: {
    revealFromRD: true, access: (g, p) => virus({ g, p }),
    abilities: ability({ cost: msg('Trash this card'), effect: msg('Purge virus counters') }, msg('Purge'), 0,
      (g, p) => suite.resolve({ g, p }, g.trashAsCost(p))),
  },
}
