import { kitaraAgendas } from "./kitaraAgendas.ts"
import { redSandAgendas } from "./redSandAgendas.ts"
import { mumbadAgendas } from "./mumbadAgendas.ts"
import { isTagged } from '../../requirements.ts'
import { sansanAgendas } from "./sansanAgendas.ts"
import { lunarAgendas } from "./lunarAgendas.ts"
import type { CardContext, Definition, Effect, Flow, Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, catalogKey, labeled, msg } from '../../messages.ts'
import { gain } from '../shared/gateway.ts'
import { ability } from '../shared/assets.ts'
import { count, paid } from '../shared/extras.ts'
import { eSub, grantSub, tag } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { amounts, C, R } from '../shared/events.ts'

type Building = CardContext & { server: string; left: number }
const installed = cardRule('director_haas_pet_project',
  function* (data: Building & { t: Piece }): Flow {
    const server = data.t.server
    if (server && data.left > 1)
      return yield* project({ g: data.g, p: data.p, server, left: data.left - 1 })
  }, { owns: child => child.installing || child.placed })
const project = ask({ card: 'director_haas_pet_project', choose: 'install-card' },
  ({ g, p }: Building) => g.pick(C, msg('Install a card'),
    [...g.corp.hand, ...g.corp.discard].filter(t => g.canInstall(t, Infinity)), true, p, { installDiscount: Infinity }),
  function* (data, t): Flow {
    if (t) return yield* installed.resolve({ ...data, t }, data.g.install(t, data.server, Infinity))
  })
const publicity: Effect = g => g.badPublicity(1)
const frack = cardRule('geothermal_fracking', ({ g }: CardContext) => g.badPublicity(1), child => child.event === 'agendaOpCredit')
const profits = cardRule('profiteering', function* ({ g, p, before }: CardContext & { before: number }) {
  const taken = g.corp.badPub - before
  if (taken > 0) return yield* gain(5 * taken)(g, p)
}, child => child.event === 'badPub')
const profiteer = ask({ card: 'profiteering', choose: 'bad-publicity' },
  ({ g, p }: CardContext) => g.choose(C, cardName(p), amounts(3), p),
  function* ({ g, p }, n) {
    if (n) return yield* profits.resolve({ g, p, before: g.corp.badPub }, g.badPublicity(n))
  })
export const retire = (id: string, limit: number): Definition => {
  const pick = ask({ card: id, choose: 'remove-bad-publicity' },
    ({ g, p }: CardContext) => g.choose(C, msg('Remove {0} bad publicity?', Math.min(g.corp.badPub, limit)),
      amounts(Math.min(g.corp.badPub, limit)), p),
    function* ({ g }, n) { g.removeBadPublicity(n) })
  return {
    ai: { removeBadPub: { count: limit } },
    score: function* (g, p) { if (g.corp.badPub) return yield* pick({ g, p }) },
  }
}
const aresAfter = cardRule('project_ares', function* ({ g, targets }: CardContext & { targets: Piece[] }) {
  if (targets.some(t => t.marks.fromInstalled && !t.marks.byGame)) return yield* g.badPublicity(1)
}, child => child.trash)
const ares = selectCards('project_ares', ({ g, p }: CardContext) => ({
  count: Math.max(0, (p.marks.advanced || 0) - (p.id === 'reboot_project_ares' ? 2 : 4)), pieces: g.rig, verb: 'Trash', side: R, focus: p, purpose: 'trash', prompt: msg('Trash one installed card'),
}), function* (data, targets) {
  if (targets.length) return yield* aresAfter.resolve({ g: data.g, p: data.p, targets }, data.g.trashMany(targets, R))
})
const assassinate = ask({ card: 'character_assassination', choose: 'resource' },
  ({ g, p }: CardContext) => g.pick(C, msg('Trash a resource'), g.rig.filter(t => t.faceup && t.card.type === 'resource'), false, p),
  function* ({ g }, q) { if (q) return yield* g.trashMany([q], C, 'unpreventable') })

const subtypes = ['sentry', 'code gate', 'barrier']
const predict = ask({ card: 'unorthodox_predictions', choose: 'ice-subtype' },
  ({ g, p }: CardContext) => g.choose(C, msg('Choose ice subtypes'),
    subtypes.map((s, value) => ({ value, ...labeled(msg(catalogKey(s))) })), p),
  function* ({ g }, i) { g.flags['blockSubtype:' + subtypes[i]] = 1 })
export const agendas: Record<string, Definition> = {
  ...lunarAgendas,
  ...sansanAgendas, ...mumbadAgendas, ...redSandAgendas, ...kitaraAgendas,
  director_haas_pet_project: { score: (g, p) => project({ g, p, server: 'new', left: 3 }) },
  efficiency_committee: {
    ai: { agendaAction: { clicks: 2, locksAdvance: true } },
    score: count(3),
    abilities: paid({ effect: msg('Gain [click][click].'), detail: msg('Cannot advance this turn.') },
      msg('Gain [click][click].'), function* (g, p) {
        g.changeClicks(C, 2, p)
        g.flags.cannotAdvance = 1
      }, undefined, true),
  },
  project_wotan: {
    score: count(3),
    smartStop: ({ window, game }) => window === 'approach-ice' && !!game.run?.ice?.rezzed && game.subtype(game.run.ice, 'bioroid'),
    abilities: paid({ effect: msg('[subroutine] End the run.') }, msg('[subroutine] End the run.'),
      function* (g) { grantSub(g, g.run!.ice!, eSub) },
      (g, _p, _side, phase) => phase === 'approach-ice' && g.run?.ice?.rezzed && g.subtype(g.run.ice, 'bioroid') ? undefined : msg('No eligible ice')),
  },
  sentinel_defense_program: {
    when: { damage: g => !!g.flags.coreDamage }, on: { damage: (g, p) => g.damage(1, 'net', p) },
  },
  gila_hands_arcology: { abilities: ability({ effect: msg('Gain {0}₡', 3), creditGain: true }, msg('Gain {0}₡', 3), 2, gain(3)) },
  project_ares: { overadvanceBenefit: true, score: (g, p) => ares({ g, p }) },
  character_assassination: { score: (g, p) => assassinate({ g, p }) },
  geothermal_fracking: fracking(7),
  clone_retirement: { ...retire('clone_retirement', 1), steal: publicity },
  the_cleaners: cleaners(1),
  profiteering: { score: (g, p) => profiteer({ g, p }) },
  unorthodox_predictions: { score: (g, p) => predict({ g, p }) },
  tgtbt: { revealFromRD: true, access: tag() },
  veterans_program: retire('veterans_program', 2),
  market_research: {
    legacyStolenActive: true,
    score: function* (g, p) { if (isTagged(g)) g.loadCounters(p, 'agenda', 1, 'score') },
    mod: { points: (_g, p, t) => p === t && p.counters.agenda ? (p.id === 'reboot_market_research' ? 2 : 1) : 0 },
  },
  vulcan_coverup: coverup(2),
  napd_contract: { requirement: g => g.corp.badPub + g.mod('extraBadPub'), stealFee: () => 4, ai: { stealCost: { credits: 4 } } },
}

export function fracking(credits: number): Definition {
  return {
    ai: { economyAction: { clicks: 1, credits } },
    score: count(2), abilities: paid({ effect: msg('Gain {0}₡', credits), detail: msg('Take 1 bad publicity') }, msg('Gain {0}₡', credits),
      (g, p) => frack.resolve({ g, p }, gain(credits)(g, p)), undefined, true),
  }
}

export function cleaners(bonus: number): Definition {
  return {
    ai: { scoredMeatBonus: bonus },
    mod: { corpMeatBonus: () => bonus },
    when: { beforeDamage: g => g.flags['damage:meat'] > 0 },
    on: { beforeDamage: function* (g) { g.flags['damage:meat'] += bonus } },
  }
}

export function coverup(base: number): Definition {
  return { ai: { scoreDamage: { base, type: 'meat' } }, score: (g, p) => g.damage(base, 'meat', p), steal: publicity }
}
