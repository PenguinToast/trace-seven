import { duringRun, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { risk } from '../../encounterData.ts'
import { forfeitGroup } from '../../agenda.ts'
import type { Match } from '../../match.ts'
import { canRez, rezFreeGroup } from '../../rez.ts'
import { ask, cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { accessOrigin, canAdvance } from '../../pieces.ts'
import { ability, adv, atStart, cashOut, ice as defenses } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck, searchToHQ } from '../shared/deck.ts'
import { amounts, C, R, resolveTrace } from '../shared/events.ts'
import { agendaTarget, count, paid } from '../shared/extras.ts'
import { load, opMoney } from '../shared/gateway.ts'
import { end, runnerGain, tag } from '../shared/ice.ts'
import { selectCards } from '../shared/selection.ts'
import { agendas, cleaners, fracking, retire, coverup } from '../historical/agendas.ts'
import { corp, breakingNews, overadvance, subcontractAbility, contracts } from '../historical/corp.ts'
import { ice, dataMine } from '../historical/ice.ts'
import { boost, taxAdvancement } from '../historical/lunarAgendas.ts'
import { traced } from '../historical/traced.ts'

const searchOptions = (optional: boolean) => ({ g, p }: CardContext) => ({
  side: C as typeof C, focus: p, pieces: g.corp.deck, count: 2, optional, prompt: msg('Add a card to HQ'), verb: 'To HQ',
})
function* foundCards({ g }: CardContext, found: Piece[]) { searchToHQ(g, found, false) }
const negotiate = selectCards('reboot_aggressive_negotiation', searchOptions(false), foundCards)
const future = selectCards('reboot_the_future_is_now', searchOptions(true), foundCards)
const hades = selectCards('reboot_hades_fragment', ({ g, p }: CardContext) => ({
  side: C, focus: p, pieces: g.corp.discard, count: 2, optional: true, prompt: msg('Bottom of R&D'), verb: 'Bottom of R&D',
}), function* ({ g }, cards) { for (const t of cards) placeOnDeck(g, t, 'bottom') })

const assassinate = selectCards('reboot_character_assassination', ({ g, p }: CardContext) => ({
  side: C, focus: p, pieces: g.rig.filter(t => t.faceup && t.card.type === 'resource'), count: 2, optional: true,
  prompt: msg('Trash a resource'), verb: 'Trash', purpose: 'trash',
}), function* ({ g }, targets) { if (targets.length) return yield* g.trashMany(targets, C, 'unpreventable') })

const gene = ask({ card: 'reboot_genetic_resequencing', choose: 'agenda-counters' },
  ({ g, p }: CardContext) => g.yes(C, msg('Agenda counter'), p, 'optional'),
  function* ({ g, p }, yes) {
    if (yes) for (const t of g.corp.scored) if (t.card.type === 'agenda') addCounters(g, t, 'agenda', 1, p)
  })

const astroTargets = (g: Game) => g.installed(C).filter(t => t.installed !== g.serial && canAdvance(t))
const astro = ask({ card: 'reboot_astroscript_pilot_program', choose: 'advance' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place 1 advancement counter'), astroTargets(g), false, p, { purpose: 'advance' }),
  function* ({ g, p }, t) { if (t) g.placeAdvancement(t, 1, p) })

// Forfeiting is part of resolving this operation. With fewer than three
// agendas the Corp still forfeits what it can, but gets no score effect.
const afterForfeit = cardRule('reboot_24_7_news_cycle', function* ({ g, p, paid }: CardContext & { paid: number }): Flow {
  if (paid === 3) return yield* corp['24_7_news_cycle'].play!(g, p)
}, { owns: child => child.event === 'forfeit' })
const surrender = selectCards('reboot_24_7_news_cycle', ({ g, p }: CardContext) => ({
  side: C, focus: p, pieces: g.corp.scored.filter(t => !t.marks.noForfeit), count: 3, prompt: msg('Forfeit an agenda'),
  verb: 'Forfeit', purpose: 'forfeit',
}), ({ g, p }, targets) => afterForfeit.resolve({ g, p, paid: targets.length }, forfeitGroup(g, targets)))

const priority = selectCards('reboot_priority_requisition', ({ g, p }: CardContext) => ({
  side: C, focus: p, count: 2, optional: true, prompt: msg('Rez a piece of ice for free'), verb: 'Rez',
  pieces: defenses(g).filter(t => canRez(g as Match, t, Infinity)),
}), ({ g }, targets) => rezFreeGroup(g as Match, targets))

type IceTransfer = CardContext & { from: Piece }
const protocol = 'reboot_constellation_protocol'
const move = ask({ card: protocol, choose: 'amount' },
  ({ g, p, from }: IceTransfer & { to: Piece }) => g.choose(C, msg('Advancement counters'), amounts(Math.min(3, adv(from))), p),
  function* ({ g, from, to }, n) { if (n) g.moveAdvancement(from, to, n) })
const destinations = (g: Game, from: Piece) => defenses(g).filter(t => t !== from && canAdvance(t))
const destination = ask({ card: protocol, choose: 'to' },
  ({ g, p, from }: IceTransfer) => g.pick(C, msg('Move the advancement to'), destinations(g, from), false, p),
  function* (data, to) { if (to) return yield* move({ ...data, to }) })
const origin = ask({ card: protocol, choose: 'from' },
  ({ g, p }: CardContext) => g.pick(C, msg('Advancement counters'), defenses(g).filter(t =>
    adv(t) && destinations(g, t).length), true, p),
  function* (data, from) { if (from) return yield* destination({ ...data, from }) })

const onePoint: Effect = function* (g, p) { if (p.marks.accessTrash) g.addToScore(p, R, 1) }
const counters = (type: 'agenda' | 'power', amount: number): Effect =>
  function* (g, p) { addCounters(g, p, type, amount) }
const noAccess = risk({ noSteal: true }, function* (g) { if (duringRun(g)) g.run!.flags.noAccess = 1 })

// The trace references the printed subroutine even if another ice copies it.
function traceSub(id: string, base: number): Definition {
  return { ...ice[id], ...traced('reboot_' + id, { ...ice[id].traces![1]!, base }) }
}
const datapool = corp.restructured_datapool
export const corpPatches: Record<string, Definition> = {
  reboot_matrix_analyzer: traceSub('matrix_analyzer', 4),
  reboot_draco: traceSub('draco', 3),
  reboot_burke_bugs: traceSub('burke_bugs', 4),
  reboot_data_hound: traceSub('data_hound', 6),
  reboot_snoop: traceSub('snoop', 5),
  reboot_sagittarius: traceSub('sagittarius', 4),
  reboot_gemini: traceSub('gemini', 4),
  reboot_checkpoint: traceSub('checkpoint', 7),
  reboot_tmi: { ...ice.tmi, rez: resolveTrace({ print: 'reboot_tmi' }, 3) },
  reboot_troll: { ...ice.troll, encounter: resolveTrace({ print: 'reboot_troll' }, 3) },
  reboot_hellion_alpha_test: { ...corp.hellion_alpha_test, play: resolveTrace({ print: 'reboot_hellion_alpha_test' }, 5) },
  reboot_snatch_and_grab: { ...corp.snatch_and_grab, play: resolveTrace({ print: 'reboot_snatch_and_grab' }, 4) },
  reboot_midseason_replacements: {
    ...corp.midseason_replacements, ai: { traceMarginTags: 3 }, play: resolveTrace({ print: 'reboot_midseason_replacements' }, 3),
  },
  reboot_restructured_datapool: {
    ...datapool, ai: { abilityTraceTag: 3 },
    abilities: ability({ effect: msg('Trace {0}', 3), detail: datapool.traces!.play!.consequenceMessage },
      msg('Trace {0}', 3), 1, resolveTrace({ print: 'reboot_restructured_datapool' }, 3)),
  },
  reboot_self_destruct: { ...corp.self_destruct,
    ai: { destroyRoomTrace: 4 },
    traces: { play: { consequenceMessage: msg('{0} net damage', 4), success: (g, p) => g.damage(4, 'net', p) } } },
  reboot_hudson_1_0: { ...ice.hudson_1_0, subs: [noAccess, noAccess] },
  reboot_data_mine: dataMine(2),
  reboot_little_engine: { subs: [end, end, runnerGain(4)] },
  reboot_astroscript_pilot_program: {
    ...corp.astroscript_pilot_program, ai: { agendaAction: { advance: 1, olderTarget: true } },
    abilities: paid({ effect: msg('Place 1 advancement counter') }, msg('Advance'), (g, p) => astro({ g, p }),
      agendaTarget(g => !!astroTargets(g).length, msg('No eligible cards'))),
  },
  reboot_breaking_news: breakingNews(1),
  reboot_security_subcontract: { ...subcontractAbility(6), ai: { sellRezzedIce: 6 } },
  reboot_aggressive_negotiation: { ...corp.aggressive_negotiation, ai: { pairedSearch: true }, play: (g, p) => negotiate({ g, p }) },
  reboot_the_future_is_now: { ai: { pairedSearch: true }, score: (g, p) => future({ g, p }) },
  reboot_priority_requisition: { score: (g, p) => priority({ g, p }) },
  reboot_braintrust: { ...corp.braintrust, score: overadvance(1) },
  reboot_green_level_clearance: { ...corp.green_level_clearance, ai: { refill: { credits: 3, draw: 2 } } },
  reboot_blue_level_clearance: { ...corp.blue_level_clearance, ai: { refill: { credits: 6, draw: 2 } } },
  reboot_big_brother: { ...corp.big_brother, ai: { giveTags: { base: 4, requiresTag: true } }, play: tag(4) },
  reboot_marked_accounts: { ...corp.marked_accounts,
    ai: { startIncome: { credits: 1, stored: true } },
    abilities: ability({ effect: msg('Place {0}₡', 4) }, msg('Place {0}₡', 4), 1, load(4, 'click')) },
  reboot_government_contracts: contracts(5),
  reboot_nbn_the_world_is_yours: { mod: { handSize: () => 3 } },
  reboot_corporate_war: { ai: { scoreBankThreshold: 5 }, score: (g, p) => g.gainFrom(p, g.corp.credits >= 5 ? 7 : -g.corp.credits) },
  reboot_project_wotan: { ...agendas.project_wotan, score: count(6) },
  reboot_sentinel_defense_program: { ...agendas.sentinel_defense_program, on: { damage: (g, p) => g.damage(2, 'net', p) } },
  reboot_thomas_haas: { ...corp.thomas_haas, ai: { cashOutPerAdvance: 3 }, abilities: cashOut(0, p => adv(p) * 3) },
  reboot_successful_demonstration: { ...corp.successful_demonstration, ...opMoney(8) },
  reboot_director_haas: { ...corp.director_haas, ai: { pointsOnAccessTrash: 1 }, trash: onePoint },
  reboot_victoria_jenkins: { ...corp.victoria_jenkins, ai: { pointsOnAccessTrash: 1 }, trash: onePoint },
  reboot_the_board: { ...corp.the_board, ai: { pointsOnAccessTrash: 1, runnerPointTax: 1 }, trash: onePoint },
  reboot_character_assassination: { score: (g, p) => assassinate({ g, p }) },
  reboot_geothermal_fracking: fracking(9),
  reboot_the_cleaners: cleaners(2),
  reboot_tgtbt: { ...agendas.tgtbt, access: tag(2) },
  reboot_veterans_program: retire('reboot_veterans_program', 3),
  reboot_grndl_power_unleashed: { on: { setup: function* (g, p) { g.gain(C, 7, p); return yield* g.badPublicity(1, 'initial') } } },
  reboot_vulcan_coverup: coverup(3),
  reboot_napd_contract: { ...agendas.napd_contract, stealFee: () => 3, ai: { stealCost: { credits: 3 } } },
  reboot_nisei_division_the_next_generation: { psiIncome: 2 },
  reboot_encrypted_portals: boost('code gate', 1, 2),
  reboot_superior_cyberwalls: boost('barrier', 2),
  reboot_labyrinthine_servers: { ...agendas.labyrinthine_servers, score: counters('power', 5) },
  reboot_hades_fragment: { ...agendas.hades_fragment, ai: { recycleToBottom: true }, on: { turnStart: (g, p) => hades({ g, p }) } },
  reboot_utopia_fragment: taxAdvancement(3),
  reboot_firmware_updates: { ...agendas.firmware_updates, score: counters('agenda', 5) },
  reboot_constellation_protocol: { ...atStart((g, p) => origin({ g, p })), ai: { moveAdvance: 'ice' } },
  reboot_genetic_resequencing: { score: (g, p) => gene({ g, p }) },
  reboot_predictive_algorithm: { ai: { stealTax: { credits: 3 } }, mod: { stealCost: () => 3 } },
  reboot_haarpsichord_studios_entertainment_unleashed: { ai: { oneStealPerTurn: 'nonArchives' }, mod: {
    noSteal: (g, _p, t) => +(!!t && accessOrigin(t) !== 'archives' && g.flags.steal > (g.flags.stealArchives || 0)),
  } },
  reboot_ancestral_imager: { on: { jackedOut: (g, p) => g.damage(2, 'net', p) } },
  reboot_24_7_news_cycle: { ai: { forfeitReplayScore: 3 }, play: (g, p) => surrender({ g, p }) },
  reboot_fly_on_the_wall: { ai: { giveTags: { base: 2 } }, score: (g, p) => g.tag(2, false, p) },
}
