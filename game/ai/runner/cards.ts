import { baseDesign } from '../../reboot.ts'
import { payoffAbility, rigPayoff } from './rigPayoffs.ts'
import { historicalAbility, historicalEvent, historicalRig, lethalInstall, stacks } from './historical.ts'
import { engineCards, runnerTraits } from '../traits.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { breakCost, classes, price, supports } from '../encounters.ts'
import { uncoveredIceShare } from './ice.ts'
import { bestRun } from './runs.ts'
import { centralPrizes } from './prizes.ts'
import { encounterBudget, lethalTagOperation, responseRisk } from './targets.ts'
import { canRefreshIncome, programFits, programPrice, worthProgramDiscount } from './programs.ts'
import { canRecharge, delayCore, esa, lethalCore } from './core.ts'
import { bank, counters, has, plan, type Plan, remote, skip, spec, strength, subtypes, threat } from '../shared.ts'

export const moneyGoal = (x: Context) => x.hard ? 14 : 7
export const moneyReason = 'Keep enough credits to install a breaker and use it on the same turn.'
const economy = 'Fund the next install or run with fewer clicks.'
export const setupReason = 'Build repeatable income, cards or accesses before spending clicks on runs.'

export function installValue(x: Context, id: string): number {
  const { v } = x,
    style = x.runnerStyle(),
    q = cards[id],
    rig = v.rig
  if (!q) return 1
  if (q.unique && has(rig, id)) return -8
  if (worthProgramDiscount(x, id)) return 8.6
  if (x.opponent?.list && cardHints[id]?.batchPrograms && !subtypes(v, 'console')) return 8.3
  const boost = x.opponent?.list && cardHints[id]?.extraClicks
  if (boost) {
    // The smaller hand limit persists. Check a future turn where the
    // Corp can afford a full hit and we spend down to zero on a run.
    const r = v.runner, limit = r.handSize - boost.coreDamage
    if (limit < 3 || r.tags || r.hand.length < boost.coreDamage + 2 || r.deck < 4 ||
        lethalTagOperation(x, limit, Infinity) || responseRisk(x, limit, 0, Infinity)) return -12
    return 7.2 + 2 * boost.clicks
  }
  const income = x.opponent?.list && cardHints[id]?.powerIncome
  if (income && income.initial * income.gain > (q.cost ?? 0))
    return v.runner.credits < 8 ? 7.5 : 5.5
  const route = x.opponent?.list && cardHints[id]?.alternateAccess
  // A second approach matters most if we can install and take the open
  // route this turn, before the Corp covers it.
  if (route && v.runner.clicks > route.clicks && !x.server(route.from)?.ice.length &&
      x.server(route.breach)?.ice.length && v.corp.deck) return 7.2
  if (q.subtypes.includes('console') && subtypes(v, 'console')) return -3
  if (id === 'muse' && v.runner.deck && v.runner.credits >= 4) return 6.9
  const bypass = cardHints[id]?.bypassIce
  if (bypass && v.servers.some(s => s.ice.some(t =>
    t.rezzed && (strength(t) <= bypass.powerLimit || threat(v) >= bypass.removeAtThreat) &&
    price(x, t, s) >= 3))) return 7.8
  if (id === 'prognostic_q_loop' && v.runner.deck >= 4) return 6.1
  if (id === 'sipa' && x.breakers.length && v.servers.filter(s => s.ice.some(t => t.rezzed)).length > 1) return 6.2
  if (id === 'pan_weave' && v.runner.hand.length >= 4 && v.corp.hand.length) return 6.9
  if (id === 'audrey_v2') return style.trash ? 7.8 : 3
  if (id === 'boomerang' || id === 'botulus' || id === 'chisel') {
    return v.servers.some((s) => s.ice.some((t) => t.rezzed && !Number.isFinite(price(x, t, s)))) ? 7.5 : 3.2
  }
  if (q.subtypes.includes('companion')) return style.stealth && id === 'trickster_taka' ? 8 : 6.7
  const historical = rigPayoff(x, id) ?? historicalRig(x, id)
  if (historical !== undefined) return historical
  if (engineCards.has(id)) return id === 'cezve' && has(rig, id) ? 2 : 7.1
  if (
    style.tags &&
    [
      'amanuensis',
      'manuel_lattes_de_moura',
      'hannah_wheels_pilintra',
      'eru_ayase_pessoa',
      'valentina_ferreira_carvalho',
    ].includes(id)
  )
    return 7.2
  if (
    style.trash &&
    [
      'cookbook',
      'solidarity_badge',
      'gourmand',
      'arruaceiras_crew',
      'demolisher',
      'lago_paranoa_shelter',
      'devil_charm',
      'buffer_drive',
    ].includes(id)
  )
    return 6.4
  if (style.stealth && id === 'baker') return 8.0
  if (style.stealth && (q.subtypes.includes('stealth') || id === 'mu_safecracker')) return 7.6
  if (['the_twinning', 'conduit', 'endurance', 'world_tree', 'stargate', 'pantograph'].includes(id)) return 7.5
  if (['self_modifying_code', 'simulchip', 'gachapon'].includes(id)) return 6.0
  if (id === 'debbie_downtown_moreira') return style.events ? 6.6 : 3.5
  if (id === 'marrow' && style.sabotage) return 7.4
  let value = q.subtypes.includes('console') ? 6 : 2.85
  if (runnerTraits.draw.has(id)) value += 1.35
  if (runnerTraits.income.has(id)) value += 1.3
  if (runnerTraits.multiaccess.has(id)) value += 2.6
  if (runnerTraits.disruption.has(id)) value += 0.85
  return value - 0.14 * (q.cost || 0)
}

export function breakerValue(x: Context, id: string) {
  if (!classes[id]) return -10
  const duplicate = x.breakers.some(b => classes[b.id!] === classes[id])
  // A fixed-strength or server-locked breaker leaves real gaps within
  // its class. A second copy is useful only if it closes such a gap.
  const candidate = { id, uid: '' }
  const missing = x.v.servers.some(s => s.ice.some(ice => ice.id && supports(id, ice) &&
    !Number.isFinite(price(x, ice, s)) && Number.isFinite(breakCost(x, candidate, ice, s))))
  if (duplicate && !missing) return -10
  if (id === 'audrey_v2') return installValue(x, id)
  if (id === 'mayfly') return missing ? 4.3 : 1.2
  if (!missing) {
    // Tutor for the most likely missing class. An exposed, unbreakable
    // layer still takes priority over preparing for a possible one.
    const share = uncoveredIceShare(x, Infinity, id)
    if (share !== undefined) return share ? 2.6 + 1.8 * share : 0
    if (id === 'carmen' && !x.m.success && !x.easy) return 2.4
  }
  return (missing ? 7.4 : x.hard ? 2.6 : 4.2) + (classes[id] === 'barrier' ? 0.6 : 0)
}

function installNow(x: Context, id: string) {
  const { v } = x,
    r = v.runner
  let value = installValue(x, id)
  if (
    x.hard &&
    !engineCards.has(id) &&
    !['the_twinning', 'baker', 'manuel_lattes_de_moura', 'eru_ayase_pessoa'].includes(id)
  ) {
    if (r.credits - (cards[id]?.cost || 0) < 3 && !bank(v, 'paladin_poemu')) value -= 1.4
    if (cards[id]?.type === 'program' && (r.maxMemory || 4) - (r.memory || 0) < (cards[id].memory || 0))
      value -= 1.3
    if (id === 'gourmand' && has(v.rig, id)) value -= 4
  }
  return plan(value, setupReason)
}

// Overdrawing can save the install click. The discount is only on
// clicks, so keep the credits, memory and damage buffer for the install.
export function discardInstallValue(x: Context, id: string) {
  const { runner: r, rig } = x.v
  const types = x.opponent?.list && !r.identity.suppressed && cardHints[r.identity.id!]?.discardInstall
  const card = cards[id]
  if (!types || !types.includes(card.type) || card.subtypes.includes('trojan')) return 0
  if ((has(rig, id) || has(x.breakers, id)) && !worthProgramDiscount(x, id) && !canRefreshIncome(x.v, id)) return 0
  const cost = card.type === 'program' ? programPrice(x.v, id) : card.cost ?? 0
  if (cost > r.credits || !programFits(x.v, id) ||
      (card.subtypes.includes('console') && subtypes(x.v, 'console')) ||
      delayCore(x, id) || lethalCore(r, id, true)) return 0
  return classes[id] ? 6 : installValue(x, id)
}

export function playValue(x: Context, a: Action, id: string): Plan {
  const { v, m, easy, hard } = x
  const { runner: r, rig } = v
  const hand = r.hand.length, money = r.credits
  const heap = a.card && r.discard.some(t => t.uid === a.card)
  const reverse = heap && cardHints[id]?.stealBonus?.fromHeap
  if (reverse && !a.replaces?.length) return plan(has(rig, reverse) ? 3 : 7.7, setupReason)
  if (lethalInstall(x, id, !heap)) return plan(-200, 'Choose an install that leaves you enough cards to survive.')
  if (lethalCore(r, id, !heap)) return plan(-200, 'Draw first so you can survive the core damage.')
  if (delayCore(x, id)) return plan(-2, 'Save the core damage for a turn when it is worth losing hand size.')
  // Mag can draw into another card and keep the hardware install. Recheck
  // affordability after every action, including the final discard itself.
  if (x.opponent?.list && cards[id].type === 'hardware' && hand >= r.handSize && money >= 3 &&
      (hand > r.handSize || r.deck) && discardInstallValue(x, id) >= 5)
    return plan(1, 'Save the hardware for the end-of-turn install.')
  if (worthProgramDiscount(x, id)) return plan(8.6, 'Discount the programs still in your grip and stack.')
  if (x.opponent?.list && cardHints[id]?.extraClicks)
    return plan(installValue(x, id), 'Trade hand size for more clicks on future turns.')
  if (x.opponent?.list && cardHints[id]?.drawRemainingClicks) {
    const draw = Math.min(r.deck, r.clicks - 1)
    if (draw < 2 || (hand > r.handSize && !cardHints[r.identity.id!]?.discardInstall)) return skip
    return plan(draw >= 3 ? 9.5 : 6.6, 'Draw before spending the clicks that determine how many cards you get.')
  }
  if (x.opponent?.list && cardHints[id]?.powerIncome) {
    // A spent copy can stay in play as material for a later trade.
    // Never evict a working program just to raise money.
    if (a.replaces?.length || (cards[id].memory ?? 0) > (r.maxMemory ?? 4) - (r.memory ?? 0) ||
        rig.some(t => t.id === id && counters(t, 'power'))) return skip
    return plan(installValue(x, id), economy)
  }
  if (hard && id === 'self_modifying_code' && r.identity.id === 'arissana_rocha_nahu_street_artist' &&
      !has(rig, id) && !m.usedTools?.includes(r.identity.uid) && hand <= r.handSize)
    return plan(1.5, 'Keep Self-modifying Code in hand. Install it with Arissana during a run to save a click.')
  if (classes[id]) return plan(breakerValue(x, id), 'Cover an ice type your rig is missing.')
  if (hard && id === 'boomerang' && a.replaces?.length) {
    // Boomerang is unique. Replacing one sacrifices its old mark. Only
    // trade it when that route is already open or the marked ice is gone.
    const old = rig.find(f => f.id === id)
    const mark = old && m.marks?.[old.uid]
    const bare = { ...x, v: { ...v, rig: rig.filter(f => f !== old) } }
    const blocked = v.servers.some(s => s.ice.some(t => t.uid === mark && t.rezzed &&
      !Number.isFinite(price(bare, t, s)) && (!remote(s) || s.root.length > 0)))
    if (blocked) return skip
    const needed = v.servers.some(s => s.ice.some(t => t.uid !== mark && t.rezzed && t.id !== 'semak_samun' &&
      !Number.isFinite(price(bare, t, s)) && (!remote(s) || s.root.length > 0)))
    return needed ? plan(7.5, 'Replace Boomerang to cover ice blocking a live route.') : skip
  }
  if (a.replaces?.length) return skip
  if (id === 'pan_weave' && hand < 3) return skip
  if (id === 'world_tree' && ((r.maxMemory ?? 4) - (r.memory ?? 0) < 2 || money < 9 || r.deck < 5)) return skip
  if (v.heist && id === 'wake_implant_v2a_jrj' && hand < 2) return skip
  if (v.heist && id === 'lie_low') {
    if ((r.tags ?? 0) >= 2) return plan(12, 'Clear two tags and save three credits over basic removal.')
    // One basic removal saves a click and keeps this card for a refill.
    if (r.tags || r.deck < 4 || hand > r.handSize - 2) return skip
    return plan(hand <= 2 ? 7.5 : 5, 'Spend two clicks to refill your grip.')
  }
  if (
    rig.some(t => t.id === id && !t.facedown) && !stacks.has(baseDesign(id)) && !cardHints[id]?.passiveCredits &&
    !['daily_casts', 'fermenter', 'rezeki', 'gourmand', 'friend_of_a_friend', 'cezve'].includes(id)
  )
    return skip
  if (v.heist?.job === 'hq') {
    if (id === 'basilar_synthgland_2kvj' && v.heist.systems)
      return plan(11, 'Take 2 core damage for an extra click on future turns. Marrow can restore hand space.')
    if (id === 'coalescence' && canRecharge(x))
      return plan(8.4, 'Fund future runs by recharging Coalescence on R&D.')
    if (id === 'jeitinho' && v.heist.centralRuns) {
      const last = r.scored.filter(f => f.id === id).length === 2
      if (v.heist.centralRuns.length === 3)
        return plan(19, 'You hit all three centrals. Install Jeitinho now to score it at turn end.')
      return plan(last ? 22 : 10, 'Install Jeitinho for your next sweep of all three centrals.')
    }
    if (id === 'jeitinho') return plan(7.5, 'Hit all three centrals in one turn to score this copy of Jeitinho.')
    if (id === 'wake_implant_v2a_jrj') return plan(7.9, 'Charge Wake Implant on HQ before spending its counters at R&D.')
    if (id === 'pichacao') return plan(7, 'Gain a click when you pass this ice.')
    if (id === 'tsakhia_bankhar_gantulga') return plan(6.5, 'Turn a stop into damage on your first encounter next turn.')
    if (id === 'airbladex_jsrf_ed') return plan(7, 'Prevent net damage during runs.')
    if (id === 'devil_charm' && v.decklist?.chisel) return plan(7, 'Lower the strength of ice before Chisel resolves.')
    if (id === 'alarm_clock' && v.decklist?.wake_implant_v2a_jrj)
      return plan(6.5, 'Use the free HQ run to charge Wake Implant.')
  }
  const reset = cardHints[id]?.resetStack
  if (reset) return plan(r.deck <= reset.draw ? 9 : -2, 'Recycle the heap before running out of cards.')
  if (cardHints[id]?.allCentrals) return plan(20, 'Use the three successful central runs this turn.')
  switch (id) {
    case 'marrow':
      if (hard && r.identity.id === esa)
        return plan(9.5, 'Increase your hand limit before taking more core damage.')
      return installNow(x, id)
    case 'sure_gamble':
      return plan(10, 'Turn five credits into nine. Spending below five first could strand this card.')
    case 'wildcat_strike':
      return plan(
        hand <= 4 || money >= 5 ? 6.5 : 3.6,
        'Either outcome gives you resources for future runs.',
      )
    case 'vrcation':
      return plan(
        r.clicks === 1 && hand <= 4 ? 9 : hand < 2 ? 6.2 : 1.8,
        'Use this on your last click to avoid its extra click cost.',
      )
    case 'creative_commission':
      return plan(
        r.clicks === 1 ? 10 : money < 3 ? 6.8 : 1.8,
        'Use this on your last click to keep the entire four-credit profit.',
      )
    case 'strike_fund':
    case 'carpe_diem':
      return plan(8.6, moneyReason)
    case 'running_hot':
      return plan(x.runnerStyle().sabotage && r.hand.length > 2 ? 9 : 2, 'Exchange damage for extra actions.')
    case 'the_price':
    case 'rigging_up':
    case 'spark_of_inspiration':
      return plan(7.4, 'Install a tool at a discount.')
    case 'steelskin_scarring':
      return plan(r.hand.length <= r.handSize ? 7 : 1.2, 'Draw into new options and buffer against damage.')
    case 'in_the_groove':
      return plan(r.hand.length >= 4 && r.credits >= 4 ? 6 : 2, setupReason)
    case 'spec_work':
      // Only pay with a spare program. The ordinary trash prompt already
      // protects unique coverage, but cannot decline the additional cost.
      if (!rig.some(f => spec(f)?.type === 'program' && (!classes[f.id!] ||
        rig.some(other => other !== f && classes[other.id!] === classes[f.id!])))) return skip
      return plan(4.5, economy)
    case 'isolation':
    case 'sell_out':
      return plan(4.5, economy)
    case 'dreamnet':
      return plan(8.5, 'Draw a card each turn you make a successful run.')
    case 'swift':
      return plan(7.8, 'Your first run event each turn refunds a click.')
    case 'docklands_pass':
    case 'conduit': {
      // Invest before the first open breach so it already benefits.
      const site = id === 'docklands_pass' ? 'hq' : 'rd'
      const open = hard && v.heist?.job === 'hq' && v.heist.systems && r.clicks > 1 &&
        !m.reached?.[site] && !x.server(site)?.ice.length && (site === 'rd' || v.corp.hand.length > 1)
      return plan(open ? 11 : easy ? 3.9 : hard ? 7.9 : 6.3, 'Build repeatable access to several cards in one breach.')
    }
    case 'red_team':
      return plan(
        hard ? 7.5 : 5.3,
        'Run through this card’s ability to earn credits on successful central runs.',
      )
    case 'pennyshaver':
    case 'telework_contract':
      return plan(7.6, moneyReason)
    case 'mutual_favor':
      return plan(
        x.breakers.length >= 3 ? 0 : m.success ? 8 : 3.5,
        'Search for a missing breaker. After a successful run this turn, you can install it right away.',
      )
    case 'verbal_plasticity':
    case 'dzmz_optimizer':
      return plan(
        x.breakers.length < 2 ? 5.4 : 2.7,
        'Invest early so this card can help you build out your rig.',
      )
    case 'smartware_distributor':
      return plan(easy ? 4.4 : 3.1, moneyReason)
    case 'leech':
      return plan(3.8, 'Store counters from central runs to make expensive ice easier to break.')
    case 't400_memory_diamond':
      if (hard && r.handSize < 5) return plan(6.8, 'Raise your hand limit to survive more damage.')
      return plan(1.9, 'Additional memory leaves room for a larger rig.')
    default:
      if (cards[id]?.subtypes.includes('run')) return bestRun(x, id, a.runTargets)
      if (cards[id]?.type === 'event') {
        const event = historicalEvent(x, id)
        if (event) return event
      }
      return installNow(x, id)
  }
}

// Save installation-turn breaker bonuses for the encounter. An economy
// program or tutor can instead use the install on either player's turn.
export function batchValue(x: Context, id: string) {
  const q = cards[id]
  if (q.type !== 'program' || q.subtypes.includes('trojan') || (has(x.v.rig, id) && !canRefreshIncome(x.v, id)) ||
      !programFits(x.v, id) || lethalCore(x.v.runner, id, false)) return 0
  if (classes[id]) return x.breakers.some(f => classes[f.id!] === classes[id]) ? 0 : 6
  const value = installValue(x, id)
  return value >= 6 ? value : 0
}

function batchPrograms(x: Context, a: Action, f: Face) {
  const { v } = x, r = v.runner
  const ready = (id: string) => !classes[id] && batchValue(x, id) && programPrice(v, id) <= r.credits
  if (a.abilityMode === 'install')
    return f.hosted?.some(t => t.hostedState === 'held' && t.id && ready(t.id))
      ? plan(9.7, 'Install a hosted program without spending a click.') : skip
  if (a.abilityMode !== 'host' || r.tags || r.hand.length < 4 || (f.hosted?.length ?? 0) >= 2 ||
      (x.m.success && responseRisk(x, r.hand.length - 2, r.credits))) return skip
  const batch = r.hand.filter(t => batchValue(x, t.id!) && !has(f.hosted ?? [], t.id!))
  if (new Set(batch.map(t => t.id)).size < 2 || !batch.some(t => ready(t.id!))) return skip
  return plan(8.1, 'Store several programs with one click and install them on separate turns.')
}

export function abilityValue(x: Context, a: Action, f?: Face): Plan {
  if (!f) return skip
  const { v } = x, r = v.runner
  const money = r.credits
  const id = f.id ?? ''
  const hint = cardHints[id], installFee = hint?.paidProgramInstall
  if (installFee !== undefined || v.run && (hint?.installHeapProgram || hint?.installHostedDiscount !== undefined)) {
    const ice = x.face(v.run?.ice)
    // Pay or sacrifice the enabler only for a live gap. Reserve both
    // the cost of the install and the cost of breaking the current ice.
    const pool = hint?.installHeapProgram ? r.discard : installFee !== undefined ? r.hand : f.hosted ?? []
    const gap = pool.some(t => {
      const id = t.id!
      if (!classes[id] || !programFits(v, id) || lethalCore(r, id, pool === r.hand) || breakerValue(x, id) < 7) return false
      const cost = Math.max(0, programPrice(v, id) - (hint?.installHostedDiscount ?? 0)) + (installFee ?? 0)
      return cost <= money && (!ice || supports(id, ice) &&
        cost + breakCost(x, t, ice, x.server(v.run?.server)) <= encounterBudget(v))
    })
    return gap ? plan(10, 'Cover an ice type your rig is missing.') : skip
  }
  if (cardHints[id]?.powerRun) return bestRun(x, id, a.runTargets)
  const historical = payoffAbility(x, a, f) ?? historicalAbility(x, a, f)
  if (historical) return historical
  if (x.opponent?.list && cardHints[id]?.alternateAccess) return bestRun(x, id)
  const pile = cardHints[id]?.clickBreach
  // A click plus a counter can omit clickCost on the legal menu.
  if (x.opponent?.list && pile && v.phase === 'action' && r.clicks) {
    const line = centralPrizes(x, x.server(pile)!, id, {
      hand: r.hand.length, credits: money, clicks: r.clicks - (a.clickCost ?? 1), runCredits: 0, afterRun: 0,
    })
    if (line) return line
  }
  if (x.opponent?.list && cardHints[id]?.batchPrograms) return batchPrograms(x, a, f)
  const limit = x.opponent?.list && cardHints[id]?.hostDrawLimit
  if (limit && f.hosted?.length && (f.hosted.length >= limit || r.deck <= 2))
    return plan(10, 'Recover the stored cards and free the memory for another program.')
  switch (id) {
    case 'topan_ormas_leader':
      if (r.hand.length < 4 || r.credits >= 6 || r.tags || v.heist?.plan === 'damage') return skip
      return r.hand.some(t => t.id && (spec(t).cost ?? 0) >= 2 && (spec(t).cost ?? 0) <= money + 2 &&
        spec(t).type !== 'event' && !has(v.rig, t.id) && (classes[t.id] || installValue(x, t.id) >= 6))
        ? plan(8.6, 'Trade a card for a two-credit install discount while your grip is full.') : skip
    case 'prognostic_q_loop':
      return money >= 6 && r.deck && r.clicks > 1 ? plan(6.4, 'Try to install from the top of the stack without spending a click.') : skip
    case 'telework_contract':
      return plan(
        money < moneyGoal(x) ? 7.6 : 2.2,
        'Telework yields three credits in one click, once each turn.',
      )
    case 'smartware_distributor':
      return plan(counters(f, 'credit') ? 0 : 3.9, 'Set up three turns of income with one click.')
    case 'pennyshaver':
      return plan(counters(f, 'credit') >= 2 && money < moneyGoal(x) ? 7.4 : 0, moneyReason)
    case 'fermenter':
      return plan(counters(f, 'virus') >= 3 && money < moneyGoal(x) ? 7.3 : 0, moneyReason)
    case 'hannah_wheels_pilintra':
      return a.abilityMode === 'run' ? bestRun(x, id) : plan(r.tags ? 9 : 0.4, 'Recover a click and clear a tag.')
    case 'debbie_downtown_moreira':
    case 'eru_ayase_pessoa':
    case 'baker':
    case 'stargate':
    case 'red_team':
    case 'conduit':
      return bestRun(x, id)
  }
  if (id === 'friend_of_a_friend')
    return plan(a.abilityMode === 'take-tag' ? (x.runnerStyle().tags ? 9 : 7.4) : r.tags ? 10 : 6.8, economy)
  if (id === 'self_modifying_code') return skip
  if (id === 'gachapon' && r.deck >= 4) return plan(6.5, setupReason)
  if (id === 'simulchip') {
    // Keep the discount and the choice of breaker until the Corp rezzes.
    // Recover a repeatable engine outside a run if it needs time to pay off.
    return r.discard.some(t => t.id && spec(t)?.type === 'program' && !classes[t.id] &&
      !spec(t).subtypes.includes('trojan') && !has(v.rig, t.id) && installValue(x, t.id) >= 7)
      ? plan(4.9, setupReason) : skip
  }
  if (x.opponent?.list && cardHints[id]?.powerIncome) return plan(15, economy)
  if (a.abilityMode === 'draw' || id === 'dr_nuka_vrolyck')
    return plan(
      r.deck > 0 && (r.hand.length < r.handSize ||
        (r.hand.length === r.handSize && x.opponent?.list && cardHints[r.identity.id!]?.discardInstall)) ? 7 : -1,
      'Replace cards efficiently and leave room to survive damage.',
    )
  if (a.abilityMode === 'gain' || id === 'coalescence' || id === 'rent_rioters')
    return plan(r.credits < 12 ? 6 : 1, economy)
  if (id === 'matryoshka' && v.phase === 'action') return plan(7, setupReason)
  return skip
}
