import { psiEffect } from '../shared/psi.ts'
import { duringRun, registry, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { needRun, needUnused } from '../../activated.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { msg } from '../../messages.ts'
import { canAdvance } from '../../pieces.ts'
import { ability } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, C, psi } from '../shared/events.ts'
import { free, paid } from '../shared/extras.ts'
import { gain } from '../shared/gateway.ts'

const scoreCounters = (n: number): Effect => function* (g, p) { addCounters(g, p, 'agenda', n) }
const knives = (p: Piece) => 'knives:' + p.uid
export const boost = (type: string, strength = 1, credits = 1): Definition => ({
  ai: { scoreIncome: { rezzedSubtype: type, credits } },
  mod: { strength: (g, _p, t) => strength * +(!!t && t.card.type === 'ice' && g.subtype(t, type)) },
  score: (g, p) => gain(credits * g.installed(C).filter(t => t.card.type === 'ice' && t.rezzed && g.subtype(t, type)).length)(g, p),
})
const lock = optionalQuestion({ card: 'labyrinthine_servers', choose: 'prevent-jack-out' }, {
  ready: ({ g, p }) => p.counters.power > 0 && !!g.run && !g.run.flags.stopJack,
  offer: ({ g, p }) => g.yes(C, { prompt: msg('Prevent jack out?'), yes: msg('Spend 1 power counter') }, p),
  resolve: function* ({ g, p }, yes) {
    if (yes && g.run) {
      addCounters(g, p, 'power', -1)
      g.run.flags.stopJack = g.run.flags.noJackOut = 1
    }
  },
})
const hades = ask({ card: 'hades_fragment', choose: 'bottom-of-deck' },
  ({ g, p }: CardContext) => g.pick(C, msg('Bottom of R&D'), g.corp.discard, true, p),
  function* ({ g }, t) {
    if (!t) return
    g.move(t, 'deck')
    g.corp.deck.push(g.corp.deck.shift()!)
  })
const bifrost = ask({ card: 'bifrost_array', choose: 'repeat-score' },
  ({ g, p }: CardContext) => g.pick(C, msg('Choose an agenda'), g.corp.scored.filter(t =>
    t.id !== p.id && !!registry[t.id]?.score), true, p),
  function* ({ g }, t): Flow {
    if (t) return yield* g.repeatScore(t)
  })
const nextLicense = cardRule('reboot_license_acquisition', function* (data: CardContext & { last?: true }): Flow {
  if (!data.last) return yield* licensed({ ...data, last: true })
}, { owns: child => child.mechanic === 'install-and-rez' })
const licensed = ask({ card: 'license_acquisition', choose: 'asset-or-upgrade' },
  ({ g, p }: CardContext & { last?: true }) => g.pick(C, msg('Install and rez'), [...g.corp.hand, ...g.corp.discard].filter(t =>
    ['asset','upgrade'].includes(t.card.type) && g.canInstall(t, Infinity)), true, p, { installDiscount: Infinity }),
  function* ({ g, p, last }, t): Flow {
    if (!t) return
    const install = free(g, t)
    if (p.id === 'reboot_license_acquisition') return yield* nextLicense.resolve({ g, p, last }, install)
    return yield* install
  })
const heliumAmount = ask({ card: 'helium_3_deposit', choose: 'power-counters' },
  ({ g, p, t }: CardContext & { t: Piece }) => g.choose(C, msg('Power counters'), amounts(p.id === 'reboot_helium_3_deposit' ? 4 : 2), t),
  function* ({ g, p, t }, n) { addCounters(g, t, 'power', n, p) })
const helium = ask({ card: 'helium_3_deposit', choose: 'powered-card' },
  ({ g, p }: CardContext) => {
    // CR 1.15.2c. With no zone specified the card must be installed.
    const targets = g.cardPoolVersion < 6
      ? [...new Set([...g.activeCards(), ...g.installed(C)])]
      : [...g.installed('runner'), ...g.installed(C)]
    return g.pick(C, msg('Power counters'), targets.filter(t => t.counters.power > 0), true, p)
  },
  function* (data, t) { if (t) return yield* heliumAmount({ ...data, t }) })
const eligible = (g: Game) => g.installed(C).filter(t => t.card.type === 'ice' && canAdvance(t))
const firmware = ask({ card: 'firmware_updates', choose: 'advance-ice' },
  ({ g, p }: CardContext) => g.pick(C, msg('Advance ice'), eligible(g), false, p),
  function* ({ g, p }, t) { if (t) g.placeAdvancement(t, 1, p) })
const station = ask({ card: 'glenn_station', choose: 'host-from-hq' },
  ({ g, p }: CardContext) => g.pick(C, msg('Host a card from HQ'), g.corp.hand, false, p),
  function* ({ g, p }, t) { if (t) g.host(p, t, false) })
const storedHQCard = (g: Game, p: Piece) => g.timingVersion < 12
  ? g.hosted(p)[0] : g.hosted(p).find(t => t.owner === C && !t.faceup)
const storage = ability(publicQuote((g, p) => ({ effect: storedHQCard(g, p) ? msg('Add to HQ') : msg('Host a card from HQ') })),
  msg('HQ'), 1, function* (g,p) {
    const t = storedHQCard(g, p)
    if (t) g.move(t, 'hand')
    else return yield* station({g,p})
  }, (g,p) => storedHQCard(g, p) || g.corp.hand.length ? undefined : msg('HQ is empty.'),
  (g, p) => g.timingVersion < 12 ? undefined : storedHQCard(g, p) ? 'retrieve' : 'store')

export const lunarAgendas: Record<string, Definition> = {
  house_of_knives: {
    score: scoreCounters(3),
    smartStop: ({ game, window }) => duringRun(game) && window === 'approach-server',
    abilities: paid({ effect: msg('1 net damage') }, msg('1 net damage'), function* (g,p) {
      g.run!.flags[knives(p)] = 1
      return yield* g.damage(1,'net',p)
    }, (g,p) => needRun(g) ?? (g.run?.flags[knives(p)] ? msg('once per run') : undefined)),
  },
  medical_breakthrough: { stolenActive: true, mod: { advancement: (_g, p, t) => t?.id === p.id ? -1 : 0 } },
  philotic_entanglement: { score: (g,p) => g.damage(g.runner.scored.length, 'net', p) },
  the_future_perfect: {
    ai: { psiToStealUninstalled: true },
    revealFromRD: true,
    access: function* (g,p) {
      delete p.marks.failedPsi
      if (p.zone !== 'installed') return yield* psi('the_future_perfect')(g,p)
    },
    canSteal: (_g,p) => !p.marks.failedPsi,
    psi: { match: msg('Steal'), differ: msg('Can’t steal'),
      resolve: psiEffect('preventSteal') },
  },
  domestic_sleepers: {
    legacyStolenActive: true,
    abilities: ability({effect:msg('Agenda counter')}, msg('Agenda counter'), 3, scoreCounters(1)),
    mod: { points: (_g,p,t) => +(t === p && !!p.counters.agenda) },
  },
  encrypted_portals: boost('code gate'),
  superior_cyberwalls: boost('barrier'),
  eden_fragment: { mod: { freeIceInstall: g => +!g.flags['install:ice'] } },
  chronos_project: { score: function* (g) {
    for (const t of [...g.runner.discard]) g.removeFromGame(t)
  } },
  labyrinthine_servers: {
    score: function* (g,p) { addCounters(g,p,'power',2) },
    when: { jackOut: (g,p) => !!p.counters.power && !g.run?.flags.stopJack },
    on: { jackOut: lock },
  },
  hades_fragment: { when: {turnStart: g => g.active === C && !!g.corp.discard.length}, on: {turnStart: (g,p) => hades({g,p})} },
  bifrost_array: { score: (g,p) => bifrost({g,p}) },
  license_acquisition: { score: (g,p) => licensed({g,p}) },
  helium_3_deposit: { ai: { grantCounters: 'power' }, score: (g,p) => helium({g,p}) },
  utopia_fragment: taxAdvancement(2),
  firmware_updates: {
    score: scoreCounters(3),
    abilities: paid({effect:msg('Advance ice')}, msg('Advance ice'), (g,p) => firmware({g,p}),
      (g,p) => needUnused(g,p) ?? (eligible(g).length ? undefined : msg('No eligible ice'))),
  },
  glenn_station: { abilities: storage },
  government_takeover: { abilities: ability({effect:msg('Gain {0}₡',3),creditGain:true},msg('Gain {0}₡',3),1,gain(3)) },
  high_risk_investment: { score: scoreCounters(1),
    abilities: paid({effect:msg('Gain credits'),creditGain:true},msg('Gain credits'),(g,p) => gain(g.runner.credits)(g,p),undefined,true) },
}

export function taxAdvancement(perCounter: number): Definition {
  return {
    ai: { stealTax: { perCounter } },
    mod: { stealCost: (_g, _p, t) => perCounter * (t?.counters.advancement ?? 0) },
  }
}
