import { agendaRace } from '../../heist/timing.ts'
import type { View } from '../../types.ts'
import { has, spec } from '../shared.ts'

// Select the rules once per decision. New tactics belong to ordinary play
// (Skirmish and open heist jobs). Story objectives, introductory bots, the
// timed Relay and old heist saves keep their existing decision policies.
export function corpStrategy(v: View, easy: boolean) {
  const h = v.heist
  const shared = !easy && !v.mission && (!h || ((h.edition ?? 0) >= 11 && h.job !== 'relay'))
  const finale = h?.job === 'hq' && (h.edition ?? 0) >= 9
  const finaleSystems = h?.job === 'hq' && !!h.systems
  const race = !!h && agendaRace(h)
  // Fully Operational needs occupied remotes to fund scoring. Holding
  // the first protected server empty cuts off both draws and credits.
  const reserveRoom = shared ? !v.decklist?.fully_operational : race
  return {
    shared,
    pressure: shared || finale,
    scoringRoom: shared || race || finale,
    reserveRoom,
    reuseVacancy: reserveRoom || (!shared && finale),
    // A finale starts with a rig and a fortified site. Its accelerated
    // agenda race warrants accepting a breach risk earlier in the game.
    aggressiveRace: finale,
    nbnScoring: finaleSystems && spec(v.corp.identity)?.faction === 'nbn',
    keepDescent: shared || finaleSystems,
    multiHQ: has(v.rig, 'docklands_pass') || (finale && !!h?.systems?.runner.includes('switchboard')),
    multiRD: has(v.rig, 'conduit') || (finale && !!h?.systems?.runner.includes('index')),
  }
}
