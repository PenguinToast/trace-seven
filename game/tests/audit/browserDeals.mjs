import { cards } from '../../catalog.ts'
import { counters, credit, hidden, power, raid, run, start, virus } from './nativeTable.mjs'

// Every listed card has real alternatives in the same seat's opening hand.
// Fixtures for follow-up windows below start from explicit board positions.
export function deal(id, { corp, servers = [] } = {}) {
  const card = cards[id], { side } = card
  const identity = card.type === 'identity'
  const seats = {
    runner: {
      tags: side === 'corp' ? 2 : 0, scored: ['offworld_office', 'offworld_office'], discard: ['carmen'],
      hand: ['sure_gamble', 'unity', 'jailbreak'],
    },
    corp: { hand: ['offworld_office', 'hedge_fund'], ...corp },
  }
  const hand = seats[side].hand
  const index = hand.length
  if (identity) seats[side].identity = id
  else hand.push(id, side === 'corp' ? 'tithe' : 'creative_commission')
  const g = setup(id, {
    side, ...seats, rig: ['cleaver', 'smartware_distributor', 'dzmz_optimizer'],
    flags: {
      lastSuccess: 1, lastSteal: 1, steal: 1, scoredPoints: 2,
      'success:hq': 1, 'success:rd': 1, 'success:archives': 1,
    },
    servers: [
      { id: 'archives', ice: [hidden('palisade')] }, { id: 'hq', ice: ['whitespace'] },
      { id: 'remote1', root: ['nico_campaign'] }, ...servers,
    ],
  })
  const view = g.project(side)
  const face = identity ? view[side].identity : view[side].hand[index]
  const target = { ...face, owner: side, card }
  const choices = view.actions.filter(a => a.card === target.uid && (identity || a.kind === 'play'))
  return { target, g, choices, view }
}

// Start at the actual decision. Where an offer depends on a previous
// action, take that action through the same signed menu as the probe.
function setup(id, deal) {
  const { corp, runner, flags, rig, servers } = deal
  const add = card => servers.push({ id: 'remote2', root: [card] })
  const print = id.replace(/^reboot_/, '')
  if (print === 'aggressive_negotiation') flags.score = 1
  if (print === 'myoshu') add(counters('offworld_office', 'advancement', 4))
  if (id === '24_7_news_cycle') corp.scored = ['offworld_office', 'offworld_office']
  if (['sacrifice', 'success', 'corporate_town', 'ibrahim_salem', 'oberth_protocol'].includes(id))
    corp.scored = ['offworld_office']
  if (id === 'globalsec_security_clearance') rig.push('dyson_mem_chip', 'dyson_mem_chip')
  if (id === 'observe_and_destroy') runner.credits = 5
  if (id === 'too_big_to_fail') corp.credits = 8
  if (id === 'populist_rally') rig.push('the_nihilist')
  if (id === 'shipment_from_tennin') delete flags.lastSuccess
  if (id === 'transparency_initiative') add('offworld_office')
  const badPub = ['blackmail', 'investigative_journalism'].includes(print) ? 1 : 0
  if (id === 'surge') runner.hand.push('imp')

  const trash = ['hangeki', 'hellion_beta_test', 'riot_suppression', 'threat_assessment',
    'trojan_horse', 'under_the_bus', 'wake_up_call'].includes(id)
  const install = print === 'hellion_alpha_test'
  const fail = print === 'successful_demonstration'
  if (trash) add('pad_campaign')
  if (install) runner.hand.push('daily_casts')
  if (fail) servers.push({ id: 'rd', ice: ['palisade'] })
  const prior = trash || install || fail
  const g = start(prior ? { ...deal, active: 'runner', clicks: 1 } : deal, { badPub })
  if (id === 'myoshu') g.pick(a => a.kind === 'score')
  if (id === 'surge') g.pick(a => a.id === 'imp')
  if (install) g.pick(a => a.id === 'daily_casts')
  if (fail || trash) {
    g.pick(run(fail ? 'rd' : 'remote2'))
    if (trash) {
      g.until(v => v.phase === 'access')
      g.pick(a => a.access === 'trash')
    }
  }
  if (prior) {
    g.until(v => v.actions.some(a => a.kind === 'end-turn'))
    g.pick(a => a.kind === 'end-turn')
    g.until(v => v.phase === 'action')
  }
  return g
}

function encounter(id, subtypes) {
  const print = id.replace(/^reboot_/, '')
  const weak = ['corsair', 'propeller', 'audrey_v2', 'tunnel_vision', 'matryoshka', 'atman',
    'aumakua', 'darwin', 'maven', 'nfr', 'spike']
  const defender = subtypes.includes('killer') || print === 'deus_x' ? 'tithe' :
    subtypes.includes('decoder') ? 'whitespace' : weak.includes(print) ? 'echo' : 'palisade'
  const breaker = ['audrey_v2', 'musaazi', 'yusuf'].includes(print) ? virus(id, 3) :
    print === 'matryoshka' ? { id, hosted: [id] } :
    print === 'baba_yaga' ? { id, hosted: ['cleaver'] } : id
  const host = ['slap_vandal', 'knight'].includes(print)
  // Echo gained one power counter when rezzed. Without it there's no subroutine to break.
  const ice = defender === 'echo' ? power(defender, 1) : { id: defender }
  if (print === 'slap_vandal') ice.hosted = [breaker]
  if (id === 'umbrella') ice.hosted = [virus('botulus', 1)]
  const rig = print === 'slap_vandal' ? [] : [breaker]
  if (['dagger', 'switchblade'].includes(print)) rig.push(credit('mantle', 1), credit('mantle', 1))
  const g = start({
    rig, flags: { 'mark:rd': 1 }, runner: { hand: ['sure_gamble', 'jailbreak'] },
    servers: [{ id: 'rd', ice: id === 'bloop' ? ['wave', ice] : [ice] }],
  })
  if (print === 'knight') g.pick(a => a.id === id)
  g.pick(run('rd'))
  if (['engolo', 'laamb'].includes(print)) g.pick(a => a.answer === false)
  g.until(v => v.phase === 'encounter-ice')
  return { g, face: host ? g.ice.hosted[0] : g.rig[0], host }
}

export function follow(game, target) {
  const { id, card: { type, side, subtypes } } = target
  let g = game, face = target, host = false
  const current = g.project(g.actingSeat)
  if (current.phase === 'choice') return { g, view: current, path: 'choice' }
  const breaker = subtypes.includes('icebreaker')
  if (breaker) {
    ;({ g, face, host } = encounter(id, subtypes))
  } else if (type === 'agenda') {
    const hand = ['sure_gamble', 'jailbreak', 'cleaver']
    // Blood in the Water counts the grip. Azef also needs a card to trash.
    const agenda = counters(id, 'advancement', target.card.advancement ?? hand.length)
    g = start({ side, runner: { hand }, servers: [
      { id: 'remote1', root: [agenda] }, { id: 'remote2', root: ['nico_campaign'] },
    ] })
    face = g.server('remote1').root[0]
  } else if (type === 'ice') {
    // Include a forfeitable agenda and a rezzed harmonic piece for extra rez costs.
    g = raid('rd', { corp: { scored: ['offworld_office'] }, servers: [
      { id: 'rd', ice: [hidden(id)] }, { id: 'hq', ice: ['wave'] },
    ] })
    g.until(v => v.actions.some(a => a.kind === 'rez'))
    face = g.server('rd').ice[0]
  } else if (type === 'asset' || type === 'upgrade') {
    // The Corp's HQ handle expires on installation. Only the new copy can
    // be exercised, even if another copy already waits in the first remote.
    face = g.project(side).servers.flatMap(s => s.root).find(c => c.id === id && c.installedThisTurn)
    if (!face) return
  }
  const view = g.project(side)
  const kind = type === 'agenda' ? 'score' : side === 'corp' ? 'rez' : 'ability'
  const actions = view.actions.filter(a => a.card === face.uid && (a.kind === kind || breaker && a.kind === 'dynamic-ability'))
  const action = actions.find(a => a.dynamic === 'auto-pump-and-break') ??
    actions.find(a => a.breakCount) ?? actions[0]
  if (action) return { g, view, action, host, path: breaker ? 'breaker' : kind }
}
