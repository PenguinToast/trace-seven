import type { CorpStyle } from '../decks.ts'
import type { Opponent } from '../opponent.ts'
import { agendaRisk, centralAccesses } from './agendaRisk.ts'
import type { Face, Server, View } from '../../types.ts'
import { cardHints } from '../../registry.ts'
import { has, isAgenda, remote, spec } from '../shared.ts'
import type { Context } from '../context.ts'

const remoteIncome = Object.keys(cardHints).filter(id => cardHints[id]?.protectedRemotePayoff === 'economy')
const remoteAdvance = Object.keys(cardHints).filter(id => cardHints[id]?.protectedRemotePayoff === 'advancement')

// The third basic install can be free. Count only an active refund or
// a legal rez that leaves enough credits for the income operation.
export function cashOutAfterInstall(x: Context) {
  if (x.strategy.prepareIncome) return true
  const { v } = x, taken = x.m.wageActions?.install
  if (!x.opponent?.list || v.phase !== 'action' || v.corp.clicks !== 1 || !taken) return false
  return x.roots.some(f => {
    if (f.suppressed || cardHints[f.id!]?.repeatClick !== taken + 1) return false
    const fee = f.rezzed ? 0 : v.actions.find(t => t.kind === 'rez' && t.card === f.uid)?.creditCost
    return fee != null && v.corp.hand.some(t =>
      remoteIncome.includes(t.id!) && fee + (spec(t).cost ?? 0) <= v.corp.credits)
  })
}

// Recheck each decision. Returning an operation from Archives or losing a
// productive remote can make it worthwhile to spread out again.
function expandRemotes(v: View, reserveIce: boolean) {
  const c = v.corp
  if (remoteAdvance.some(id => (v.decklist?.[id] ?? 0) >
    c.discard.filter(f => f.id === id).length + c.other.filter(f => f.id === id).length)) return true
  // Three occupied, iced remotes already give an income operation four
  // payouts. A list with fewer assets needs the spare ice for its scoring
  // server. Expand for income in hand or while still building the bank.
  if (v.servers.filter(s => remote(s) && s.ice.length && s.root.length).length >= 3) return false
  return !reserveIce || remoteIncome.some(id => has(c.hand, id)) ||
    (c.credits < 8 && !c.hand.some(isAgenda))
}

// Select the rules once per decision. New tactics belong to ordinary play
// (Skirmish and open heist jobs). Story objectives, introductory bots, the
// timed Relay keep their own policies. All heist editions use the same AI.
export function corpStrategy(v: View, depth: number, opponent?: Opponent, style?: CorpStyle, skirmish = !!opponent?.list, top?: readonly string[]) {
  const h = v.heist
  const shared = depth > 0 && !v.mission && h?.job !== 'relay'
  const finale = shared && h?.job === 'hq'
  const hard = shared && depth === 2 && v.side === 'corp'
  // Own-card payoffs require the Corp's seat and its own deck, even
  // when the Runner's list is closed. Apprentice keeps immediate plays.
  const conserve = skirmish && depth >= 0 && v.side === 'corp'
  const planFromDeck = conserve && shared
  const accesses = (id: string) => {
    const server = hard && v.servers.find(s => s.id === id)
    return server ? centralAccesses(v, server) : 1
  }
  const hq = accesses('hq'), rd = accesses('rd')
  // Installing any one ice from HQ removes one non-agenda. The result
  // is shared across all candidate ice and destinations on this menu.
  let risks: Map<string, ReturnType<typeof agendaRisk>> | undefined
  function breach(s: Server, ice?: Face) {
    if (!hard) return
    const removed = s.id === 'hq' && ice && v.corp.hand.includes(ice) ? ice : undefined
    const key = removed ? 'hq-after-ice' : s.id
    risks ??= new Map()
    if (!risks.has(key)) risks.set(key, agendaRisk(v, s, s.id === 'hq' ? hq : rd, removed, undefined, top))
    return risks.get(key)
  }
  // Complete a remote before collecting its payout, leaving a click
  // and enough credits for the operation. The first ice installs free.
  return {
    shared, breach, conserve, planFromDeck,
    expandRemotes: style?.horizontal && (!planFromDeck || expandRemotes(v, !!opponent?.list && !style.swarm)),
    reserveRoom: shared && !remoteIncome.some(id => v.decklist?.[id]),
    prepareIncome: planFromDeck && v.corp.clicks >= 2 &&
      v.corp.hand.some(f => remoteIncome.includes(f.id!) && (spec(f).cost ?? 0) <= v.corp.credits),
    // A finale starts with a rig and a fortified site. Its accelerated
    // agenda race warrants accepting a breach risk earlier in the game.
    aggressiveRace: finale,
    nbnScoring: finale && spec(v.corp.identity)?.faction === 'nbn',
    // An HQ breach can charge WAKE or pay Switchboard without finding an
    // agenda. Red Team is another reason to tax an otherwise empty HQ.
    hqIncome: has(v.rig, 'red_team') ||
      v.rig.some(f => f.id === 'wake_implant_v2a_jrj' && (f.counters?.power ?? 0) < 3) ||
      (finale && !!h?.systems?.runner.includes('switchboard') && !h.systems.used.includes('switchboard')),
    // Potential run events suggest where to add ice. Keep actual breach odds
    // tied to the visible rig and the event declared on this run.
    repeatHQ: hard ? opponent?.expectedExtraAccesses('hq') ?? 0 : 0,
    repeatRD: hard ? opponent?.expectedExtraAccesses('rd') ?? 0 : 0,
    multiHQ: has(v.rig, 'docklands_pass') || has(v.rig, 'nerve_agent') || hq > 1 || (finale && !!h?.systems?.runner.includes('switchboard')),
    multiRD: has(v.rig, 'conduit') || has(v.rig, 'medium') || rd > 1 || (finale && !!h?.systems?.runner.includes('index')) ||
      v.rig.some(f => (f.id === 'devadatta_drone' || f.id === 'wake_implant_v2a_jrj') && !!f.counters?.power),
  }
}
