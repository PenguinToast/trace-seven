// Shared loadout and public board data used by the UI and native checks.
// Keep the build-only match interpreter out of these imports.
import type { Deck } from '../catalog.ts'
import type { Control, System } from './systems.ts'
import type { CorpPlan, IceClass } from './plans.ts'
import type { Contact } from './contacts.ts'
import { breakerSlot, breakersFor, gearFor, kitCards, kitFor, runnerFor, sideboardFor, type Loadout } from './kits.ts'
import { freightCredits, localLift } from './routes.ts'
import { leadFor, raid, usesRoster, type Central, type Heist, type Job } from './model.ts'

export type SystemView = Control & {
  used: System[]
  probe?: { id: string; installed: boolean; live: boolean }
  expressServer?: string
  repeatTargets?: string[]
  endCredits?: Partial<Record<System, number>>
}

export function heistDeck(h: Loadout): Deck {
  const runnerKit = runnerFor(h)
  return {
    name: runnerKit.name, side: 'runner', format: 'open',
    identity: runnerKit.identity,
    cards: h.edition ? kitCards(h) : {
      sure_gamble: 3, vrcation: 2, clean_getaway: 3, mutual_favor: 3,
      creative_commission: 2, carpe_diem: 2, daily_casts: 3,
      carmen: 2, unity: 2, cleaver: 2,
      [h.signature]: 2, [h.loot[0] ?? 'side_hustle']: 2, [h.loot[1] ?? 'verbal_plasticity']: 2,
    },
  }
}

export const prepCreditBonus = 2
export const safeExitCredits = 3
export const auditBadPub = 1
export const auditCredits = 9
export const headquartersCredits = (h: Heist) => h.sites
  ? 7 + safeExitCredits * h.sites.filter(s => s.result === 'off' || s.result === 'scored').length
    + (h.payload === 'sell' ? auditCredits : 0) + (localLift(h) ? freightCredits : 0)
  : 5 + (h.edition ? h.loot.length * prepCreditBonus : 0)

export const pinnedOpening = (h: Pick<Heist, 'edition'>) => (h.edition ?? 0) >= 14
export const opensWithBoomerang = (h: Heist) => !pinnedOpening(h) && (h.edition ?? 0) >= 9 && h.job === 'hq' && h.security === 1

export function openingGrip(h: Heist) {
  if (pinnedOpening(h)) return [leadFor(h), sideboardFor(h)[0]]
  const focus = h.focus ?? h.signature
  const pickup = h.edition === 2 && focus !== h.signature ? focus : h.loot.at(-1)
  const grip = h.sites ? [h.signature, ...h.loot] : pickup ? [h.signature, pickup] : [h.signature]
  // Draw from the existing three copies. Keep the sideboard pin last.
  if (opensWithBoomerang(h)) grip.push('boomerang')
  if (usesRoster(h)) grip.push(sideboardFor(h)[0])
  else if (h.edition && h.job === 'hq') grip.push(kitFor(h, focus).support[0])
  return grip
}

// Before Headquarters the Runner pays for each breaker on the table.
// Older editions also dealt the suggested breaker in the five-card opening.
export function raidBreaker(h: Heist) {
  const [wall, gate, killer] = runnerFor(h).breakers
  if (h.job === 'relay') return h.gear?.[0] ?? wall
  return h.job === 'warehouse' ? killer : h.job === 'lab' ? gate : wall
}

export function prepKit(h: Heist) {
  if (pinnedOpening(h)) {
    const credits = (h.edition ?? 0) < 15 ? 7 : h.job === 'warehouse' ? 5 : h.job === 'relay' ? 9 : 7
    return { credits, hand: openingGrip(h), rig: [] as string[] }
  }
  if ((h.edition ?? 0) >= 13) {
    const [wall, gate] = runnerFor(h).breakers
    const contact = raid(h)?.contract
    const gift = contact === 'courier' ? gate : contact === 'technician' ? wall : undefined
    const hand = openingGrip(h)
    for (const id of [raidBreaker(h), gift, 'mutual_favor', 'sure_gamble']) {
      if (id && !hand.includes(id) && hand.length < 5) hand.push(id)
    }
    return { credits: hand.includes('sure_gamble') ? 7 : 11, hand, rig: [] as string[] }
  }
  const first = h.attempt === 1
  if (usesRoster(h)) {
    const [fracter, decoder, killer] = runnerFor(h).breakers
    const [borrowed, missing] = h.job === 'lab' ? [decoder, fracter] : [fracter, decoder]
    const rig = first ? [killer, borrowed] : [h.job === 'relay' ? h.gear?.[0] ?? fracter : killer]
    const hand = [...openingGrip(h), 'sure_gamble', first ? missing : 'mutual_favor']
    // Contacts direct you to a third lane. Pull its breaker from the
    // ordinary deck. Paying to install it still competes with leaving safely.
    const contact = raid(h)?.contract
    const extra = contact === 'courier' ? decoder : contact === 'technician' ? fracter : undefined
    if (extra && !rig.includes(extra) && !hand.includes(extra)) {
      // On the second job the prior pickup already occupies the fifth slot.
      // Trade the guaranteed Gamble for the breaker, keeping Mutual Favor.
      if (hand.length === 5) hand[hand.indexOf('sure_gamble')] = extra
      else hand.push(extra)
    }
    return { credits: 7, hand, rig }
  }
  return {
    credits: 7,
    hand: [...openingGrip(h), 'sure_gamble', first ? 'carmen' : 'mutual_favor'],
    rig: first ? ['unity', 'cleaver'] : ['carmen'],
  }
}

export function probeHost(h: Heist) {
  if (!h.sites?.some(s => s.system === 'probe' && s.result === 'stolen' && !s.audit)) return
  if (h.job !== 'hq' && (h.edition ?? 0) >= 13) {
    const pin = sideboardFor(h)[0]
    return pinnedOpening(h) && breakerSlot(h, pin) ? pin : raidBreaker(h)
  }
  const equipped = h.job === 'hq' ? gearFor(h) : prepKit(h).rig
  return breakersFor(h).find(id => equipped.includes(id))
}

export type HeistView = {
  edition?: number
  job: Job
  contract?: Contact
  systemTarget?: { id: string; lane: string; status: 'installed' | 'stolen' | 'scored' | 'archives' | 'removed' | 'unknown' }
  boardCards?: true
  project?: 'remote1' | 'archives' | 'stolen' | 'scored' | 'unknown'
  projectAdvancement?: number
  payload?: Heist['payload']
  systems?: SystemView
  progress: number
  targets: string[]
  pushing: boolean
  pushDeadline?: number
  bonus: boolean
  intel: string[]
  scouted?: Central[]
  centralRuns?: string[]
  plan?: CorpPlan
  ice?: IceClass
  scouts?: Heist['scouts']
}
