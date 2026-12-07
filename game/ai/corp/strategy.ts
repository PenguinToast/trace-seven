import type { View } from '../../types.ts'
import { has, spec } from '../shared.ts'

// Select the rules once per decision. New tactics belong to ordinary play
// (Skirmish and open heist jobs). Story objectives, introductory bots, the
// timed Relay keep their own policies. All heist editions use the same AI.
export function corpStrategy(v: View, depth: number) {
  const h = v.heist
  const shared = depth > 0 && !v.mission && h?.job !== 'relay'
  const finale = shared && h?.job === 'hq'
  const extraAccess = (id: string) => shared && depth === 2 && (
    (v.runner.identity.id === 'mercury_chrome_libertador' && v.servers.some(s => s.id === id && !s.ice.length)) ||
    v.rig.some(f => f.id === 'the_twinning' && !!f.counters?.power))
  // Fully Operational needs occupied remotes to fund scoring. Holding
  // the first protected server empty cuts off both draws and credits.
  return {
    shared,
    reserveRoom: shared && !v.decklist?.fully_operational,
    // A finale starts with a rig and a fortified site. Its accelerated
    // agenda race warrants accepting a breach risk earlier in the game.
    aggressiveRace: finale,
    nbnScoring: finale && spec(v.corp.identity)?.faction === 'nbn',
    // An HQ breach can charge WAKE or pay Switchboard without finding an
    // agenda. Red Team is another reason to tax an otherwise empty HQ.
    hqIncome: has(v.rig, 'red_team') ||
      v.rig.some(f => f.id === 'wake_implant_v2a_jrj' && (f.counters?.power ?? 0) < 3) ||
      (finale && !!h?.systems?.runner.includes('switchboard') && !h.systems.used.includes('switchboard')),
    multiHQ: has(v.rig, 'docklands_pass') || extraAccess('hq') || (finale && !!h?.systems?.runner.includes('switchboard')),
    multiRD: has(v.rig, 'conduit') || extraAccess('rd') || (finale && !!h?.systems?.runner.includes('index')) ||
      v.rig.some(f => (f.id === 'devadatta_drone' || f.id === 'wake_implant_v2a_jrj') && !!f.counters?.power),
  }
}
