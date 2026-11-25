import { cards } from '../catalog.ts'
import type { View } from '../types.ts'

// A deck can pursue several plans. Never infer its contents from the
// opponent's list or the ordering of an unseen stack.
export const engineCards = new Set([
  'daily_casts',
  'rezeki',
  'fermenter',
  'pennyshaver',
  'telework_contract',
  'red_team',
  'environmental_testing',
  'friend_of_a_friend',
  'mystic_maemi',
  'paladin_poemu',
  'penumbral_toolkit',
  'open_market',
  'cezve',
  'the_class_act',
  'dr_nuka_vrolyck',
  'dreamnet',
])
export const cashEvents = new Set([
  'sure_gamble',
  'strike_fund',
  'creative_commission',
  'clean_getaway',
  'carpe_diem',
  'bravado',
  'transfer_of_wealth',
  'raindrops_cut_stone',
])
export function runnerStyle(v: View) {
  const deck = v.side === 'runner' ? v.decklist : undefined
  const pool = deck || Object.fromEntries(v.rig.concat(v.runner.hand).map((f) => [f.id || '', 1]))
  const owns = (...ids: string[]) => ids.some((id) => !!pool[id])
  const id = v.runner.identity.id || ''
  return {
    tags: id.startsWith('sebastiao_') || owns('manuel_lattes_de_moura', 'eru_ayase_pessoa'),
    trash: owns('audrey_v2', 'solidarity_badge', 'gourmand', 'demolisher'),
    stealth: owns('afterimage', 'corsair', 'mu_safecracker', 'penrose'),
    sabotage: id.startsWith('esa_') || owns('chastushka', 'marrow'),
    events: owns('debbie_downtown_moreira', 'swift', 'sang_kancil', 'aniccam'),
    deepDive: owns('deep_dive', 'chain_reaction'),
    rd:
      owns('conduit', 'stargate', 'finality', 'the_twinning', 'trick_shot') || id.startsWith('captain_padma_'),
  }
}
export function runnerRedraw(v: View) {
  const hand = v.runner.hand.map((f) => f.id || '')
  if (hand.some((id) => engineCards.has(id) || cashEvents.has(id))) return false
  return !hand.some((id) => ['marjanah', 'the_price', 'steelskin_scarring', 'rigging_up'].includes(id))
}

// These priors use only our own list. A hint rendered from an old snapshot
// can still use the basic policy without access to the list.
export interface CorpStyle {
  fortress: boolean
  attrition: boolean
  swarm: boolean
  horizontal: boolean
  fast: boolean
  punish: boolean
  lethal: boolean
  ice: number
}
export function corpStyle(v: View): CorpStyle {
  let size = 0,
    ice = 0,
    barriers = 0,
    strong = 0,
    assets = 0,
    fast = 0,
    lethal = 0,
    punish = 0,
    horizontal = 0,
    engines = 0
  for (const [id, n] of Object.entries(v.decklist ?? {})) {
    const c = cards[id]
    if (!c || c.side !== 'corp') continue
    size += n
    if (c.type === 'ice') {
      ice += n
      if ((c.strength ?? 0) >= 5) strong += n
      if (c.subtypes.includes('barrier') && /end the run/i.test(c.text)) barriers += n
    }
    if (c.type === 'asset') assets += n
    if (/each remote server that/i.test(c.text)) horizontal += n
    if (
      c.type === 'operation' &&
      /gain \[click\]\[click\]|place [2-9] advancement/i.test(c.text) &&
      !/did not install this turn/i.test(c.text)
    )
      fast += n
    if (c.type === 'upgrade' && /place [2-9] advancement/i.test(c.text)) fast += n
    if (
      c.type === 'operation' &&
      /if the runner is tagged|remove .*tag|runner has at least .*tag/i.test(c.text)
    )
      punish += n
    if (['operation', 'asset'].includes(c.type) && /do .*?(?:net|meat|core) damage/i.test(c.text)) lethal += n
    if (c.type === 'asset' && /when your turn begins|load .*credit/i.test(c.text)) engines += n
  }
  if (!size) size = 1
  const fortress = ice / size >= 0.32 && strong / ice >= 0.4 && barriers / ice >= 0.25
  const swarm = assets / size >= 0.28 && assets >= ice
  return {
    fortress,
    swarm,
    ice: ice / size,
    attrition: !fortress && ice / size >= 0.3 && engines / size < 0.08,
    fast: fast > 0,
    horizontal: horizontal >= 2,
    punish: punish >= 2,
    lethal: lethal / size >= 0.065,
  }
}
