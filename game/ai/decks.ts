import { canEndRun, classes } from './encounters.ts'
import { relayGuards, warehouseGuards } from '../heist/plans.ts'
import { cashEvents, corpTraits, engineCards } from './traits.ts'
import { esa, padma } from './runner/core.ts'
import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import type { View } from '../types.ts'

const centralPayoffs = Object.keys(cardHints).filter(id => cardHints[id]?.allCentrals)
const stealthCosts = Object.keys(cardHints).filter(id => cardHints[id]?.stealthCost)
const rdPayoffs = Object.keys(cardHints).filter(id => {
  const h = cardHints[id]!
  return h.bottomAccess || h.trashFirstRD || h.rdTop === 'trashOne' || h.access?.server === 'rd' && h.access.cards
})
const trashPayoffs = Object.keys(cardHints).filter(id => cardHints[id]?.trashCentralIncome || cardHints[id]?.firstRunTrashDiscount)

const tagEngines = Object.keys(cardHints).filter(id => cardHints[id]?.playsTagged && cards[id].type !== 'identity')
export function welcomesTags(identity: string | undefined, available: (id: string) => boolean) {
  return !!cardHints[identity!]?.playsTagged || tagEngines.some(id => available(id))
}

// A deck can pursue several plans. Never infer its contents from the
// opponent's list or the ordering of an unseen stack.
export function runnerStyle(v: View) {
  const deck = v.side === 'runner' ? v.decklist : undefined
  const pool = deck || Object.fromEntries(v.rig.concat(v.runner.hand).map((f) => [f.id || '', 1]))
  const owns = (...ids: string[]) => ids.some((id) => !!pool[id])
  const id = v.runner.identity.id || ''
  return {
    tags: welcomesTags(id, owns) || owns('data_leak_reversal') && owns('paparazzi'),
    trash: owns('audrey_v2', 'solidarity_badge', 'gourmand', 'demolisher') || trashPayoffs.some(id => !!pool[id]),
    stealth: stealthCosts.some(id => !!pool[id]),
    sabotage: !!(cardHints[id]?.millVirusInstall || cardHints[id]?.centralSabotage) ||
      owns('data_leak_reversal', 'keyhole') || id === esa || owns('chastushka', 'marrow'),
    events: owns('debbie_downtown_moreira', 'swift', 'sang_kancil', 'aniccam'),
    deepDive: centralPayoffs.some(id => !!pool[id]),
    rd: rdPayoffs.some(id => !!pool[id]) || owns('keyhole', 'the_twinning') || id === padma,
  }
}
// The two anchored cards survive the redraw. Judge what the loose three
// contribute to the current job, using only the public Corp and our hand.
export function heistRedraw(v: View) {
  const h = v.heist!
  const ids = v.runner.hand.map(f => f.id ?? '')
  const fixed = ids.slice(0, 2), loose = ids.slice(2)
  const jinteki = cards[v.corp.identity.id!]?.faction === 'jinteki'
  const lanes = h.job === 'relay' && h.ice ? relayGuards(h.ice) : undefined
  const want: string[] = h.job === 'warehouse' ? [warehouseGuards(h.edition, v.corp.identity.id).hq, ...(jinteki ? ['sentry'] : [])] :
    h.job === 'switchyard' ? ['barrier', 'code gate', 'sentry'] :
    h.job === 'sluice' ? ['sentry'] :
    h.job === 'exchange' || h.job === 'skyhook' ? ['barrier', 'code gate'] :
    h.job === 'lab' ? ['code gate'] : h.job === 'relay' ? lanes ? [lanes.hq, lanes.rd] : ['code gate'] : []
  const route = loose.some(id => id === 'mutual_favor' ||
    (want.includes(classes[id]) && !fixed.some(pin => classes[pin] === classes[id])))
  if (h.job === 'warehouse' || h.job === 'relay') {
    const guaranteedRun = fixed.some(id => id === 'overclock' || id === 'tread_lightly')
    const immediate = loose.some(id => ['sure_gamble', 'creative_commission', 'overclock'].includes(id))
    const profitableRun = loose.some(id => ['clean_getaway', 'tread_lightly', 'bravado'].includes(id))
    if (loose.includes('mutual_favor'))
      return { redraw: false, reason: 'Keep Mutual Favor. A successful run lets you fetch and install your missing breaker in one click.' }
    if (immediate || (h.job === 'warehouse' && profitableRun && !guaranteedRun))
      return { redraw: false, reason: 'Keep the early funding for your runs and installs.' }
    if (route)
      return { redraw: false, reason: h.job === 'relay' && !lanes
        ? 'Keep a decoder until you know which ice protects the central servers.'
        : 'Keep the breaker that covers a lane your pin leaves open.' }
    return { redraw: true, reason: 'Redraw for immediate funding or a breaker you can use on this job.' }
  }
  const funded = loose.some(id => cashEvents.has(id) || id === 'daily_casts')
  const draw = loose.some(id => ['vrcation', 'steelskin_scarring', 'diesel'].includes(id))
  const covered = fixed.some(id => want.includes(classes[id]))
  if (route) return { redraw: false, reason: 'Keep the extra breaker or tutor for this raid.' }
  // With three chances to draw a tutor, a strong existing economy can be
  // worth more than risking another slow grip, especially for expensive rigs.
  if (funded && (loose.includes('sure_gamble') || loose.filter(id => cashEvents.has(id)).length >= 2))
    return { redraw: false, reason: 'Keep the income. You can afford to draw and install a breaker.' }
  if (want.length && !covered && !draw)
    return { redraw: true, reason: 'Redraw for a breaker, Mutual Favor or more draw.' }
  if (funded || draw || loose.some(id => engineCards.has(id) && !fixed.includes(id)))
    return { redraw: false, reason: 'The other three cards offer early income, draw or setup.' }
  return { redraw: true, reason: 'Look for income or draw in the other three cards.' }
}

export function runnerRedraw(v: View) {
  const hand = v.runner.hand.map((f) => f.id || '')
  return !hand.some(id => {
    if (engineCards.has(id) || cashEvents.has(id)) return true
    const h = cardHints[id]
    if (h && !h.conditionalPlay && (cards[id].cost ?? 0) <= v.runner.credits &&
        ((h.refill?.draw ?? 0) >= 3 || h.counterPayout && !h.counterPayout.handPenalty ||
          h.economyAction?.repeat && h.economyAction.credits > h.economyAction.clicks)) return true
    return ['modded', 'marjanah', 'the_price', 'rigging_up'].includes(id)
  })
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
      if (c.subtypes.includes('barrier') && canEndRun(id)) barriers += n
    }
    if (c.type === 'asset') assets += n
    if (cardHints[id]?.protectedRemotePayoff) horizontal += n
    if (cardHints[id]?.advancedInstall || corpTraits.fastAdvance.has(id)) fast += n
    if (corpTraits.tagPayoff.has(id)) punish += n
    if ((c.type === 'operation' || c.type === 'asset') && corpTraits.damage.has(id)) lethal += n
    if (corpTraits.sustainedAssets.has(id)) engines += n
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
    // An ice-heavy list can use remote payoffs opportunistically without
    // spreading its ice across more sites than it can keep occupied.
    horizontal: horizontal >= 2 && assets * 2 >= ice,
    punish: punish >= 2,
    lethal: lethal / size >= 0.065,
  }
}
