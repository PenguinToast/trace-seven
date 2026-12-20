import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { baseDesign } from '../../reboot.ts'
import { counters, has, isAgenda, plan, type Plan, skip, spec, stealValue, visitRig } from '../shared.ts'
import { chronosPlan } from './chronos.ts'
import { damage, economy } from './tactics.ts'

const pu = 'jinteki_potential_unleashed', pe = 'jinteki_personal_evolution'
const cyber = 'cybernetics_division_humanity_upgraded'
const shrink = 'Lower the Runner’s hand limit before they discard.'
const chips = 'self_destruct_chips'
const bio = 'bio_ethics_association', pavilion = 'genetics_pavilion', hostile = 'hostile_infrastructure'
const naked = new Set([bio, 'clone_suffrage_movement', 'sensie_actors_union'])
const ambush = 'Install the ambush as if it were an agenda. Keep it facedown.'
const protect = 'Keep agendas out of vulnerable servers and Archives.'

// A Ronin can be stopped in one interrupt. Price each shield once,
// without assuming anything about cards in the grip or extra draws.
function armor(x: Context) {
  let shield = 0, filter = false, credits = x.v.runner.credits
  visitRig(x.v, f => {
    if (f.suppressed || f.facedown) return
    if (f.id === 'net_shield' && credits && !f.turnLimits?.[0]?.used) {
      credits--
      shield++
    }
    if (f.id === 'feedback_filter' || f.id === 'caldera') filter = true
    if (f.id === 'deus_x' || f.id === 'on_the_lam') shield += 3
    if (f.id === 'bio_modeled_network' || f.id === 'biometric_spoofing') shield += 2
    if (f.id === 'guru_davinder') shield += 3 * (1 + Math.floor(credits / 4))
  })
  return shield + (filter ? Math.floor(credits / 3) : 0)
}

// An installed Ronin may still need counters and a rez. Consider all three
// together with operations *offered this turn*. Neural EMP requires a run,
// even an unsuccessful one. After each step the legal menu is read again.
type Hit = { action: Action; clicks: number; price: number; damage: number }
const finishes = new WeakMap<Context, Action | null>()
function finish(x: Context) {
  if (finishes.has(x)) return finishes.get(x)
  const { actions, corp: c, runner: r } = x.v
  const hits: Hit[] = []
  for (const f of x.roots) {
    if (f.id !== 'ronin' || f.suppressed) continue
    const advances = Math.max(0, 4 - counters(f))
    if (advances >= c.clicks) continue
    const offers = actions.filter(a => a.card === f.uid)
    const rez = offers.find(a => a.kind === 'rez')
    const advance = offers.find(a => a.kind === 'advance')
    if (!f.rezzed && !rez || advances && !advance) continue
    const action = advances ? advance : rez ?? offers.find(a => a.kind === 'ability')
    if (action) hits.push({ action, clicks: advances + 1, damage: 3,
      price: advances * (advance?.creditCost ?? 1) + (rez?.creditCost ?? 0) })
  }
  for (const action of actions) if (action.kind === 'play' && action.id === 'neural_emp' && !action.secondary)
    hits.push({ action, clicks: action.clickCost ?? 1, price: action.creditCost ?? 2, damage: 1 })

  // Distinct copies, shared credits and spare basic credit clicks.
  const credit = actions.find(a => a.kind === 'credit')
  function search(i: number, grip: number, clicks: number, money: number, first?: Hit): Action | undefined {
    if (clicks < 0 || money + (credit ? clicks : 0) < 0) return
    if (grip < 0 && first) return money < 0 ? credit : first.action
    if (!clicks) return
    for (; i < hits.length; i++) {
      const h = hits[i]
      const choice = search(i + 1, grip - h.damage, clicks - h.clicks, money - h.price, first ?? h)
      if (choice) return choice
    }
  }
  const choice = hits.length ? search(0, r.hand.length + armor(x), Math.min(4, c.clicks), c.credits) : undefined
  finishes.set(x, choice ?? null)
  return choice
}

function mushin(x: Context, f: Face) {
  const { runner: r, corp: c } = x.v
  if (isAgenda(f)) {
    if (r.points + stealValue(f.id!) >= r.goal || f.id === 'the_future_perfect') return -1
    if (baseDesign(c.identity.id!) === cyber) {
      // A fresh server is naked. Only bluff a real agenda if it
      // can force a flatline or mirror another charged remote.
      if (f.id === chips && r.handSize <= 0) return 15
      const twin = x.roots.some(t => t.id === 'cerebral_overwriter' && counters(t) === 3)
      if (!twin) return 0
      if (f.id === chips) return 10
      return (spec(f).advancement ?? 0) <= 4 ? 9 : 0
    }
    if (f.id === 'house_of_knives') return 12
    if (f.id === 'philotic_entanglement' && r.scored.length >= 2) return 13
    if (f.id === 'fetal_ai' || f.id === 'obokata_protocol') return 10
    return (spec(f).advancement ?? 0) <= 4 && c.hand.filter(isAgenda).length >= 2 ? 8 : 0
  }
  if (f.id === 'ronin') return 11
  if (f.id === 'project_junebug' || f.id === 'cerebral_overwriter') return 8
  return 0
}

function engine(x: Context, id: string) {
  switch (id) {
    case bio: return 11
    case hostile: return x.v.corp.credits >= 5 ? 12 : 7
    case pavilion: return !has(x.roots, id) && x.v.runner.deck ? 8.6 : 0
    case 'museum_of_history': return !has(x.roots, id) ? 7.8 : 0
    case 'clone_suffrage_movement': return x.v.corp.discard.some(f => spec(f)?.type === 'operation') ? 8 : 4
  }
}

const leak = 'data_leak_reversal'
const close = 'Remove a tool the Runner would otherwise use every turn.'
const removals = new Set(['best_defense', 'freelancer', 'trust_operation', 'the_all_seeing_i'])

// Both types of attrition race the mandatory draw. Any Corp facing
// Data Leak Reversal can use these lines. Read the displayed resource
// price once available. Fall Guy can force multiple paid attempts.
function stopLeak(x: Context, a: Action, id?: string): Plan | undefined {
  const { v } = x, { corp: c, runner: r } = v
  if (a.pickPurpose === 'trash' && id === leak && !x.face(a.card)?.selected) return plan(20, close)
  if (a.kind !== 'play' && !(a.kind === 'trash-resource' && id === 'paparazzi')) return
  if (v.active !== 'corp' || v.phase !== 'action' || !c.clicks || a.server || !has(v.rig, leak)) return
  const live = (f: Face) => !f.facedown && !f.suppressed
  const leaks = v.rig.filter(f => live(f) && f.id === leak).length
  if (!leaks || x.roots.some(isAgenda)) return
  const urgent = c.deck <= 6
  if (a.kind === 'play' && removals.has(id ?? '') && !(id === 'the_all_seeing_i' && c.badPub))
    return plan(urgent ? 20 : 12, close)
  if (a.kind === 'trash-resource') {
    // Removing the sole source of guaranteed tags switches off every
    // copy at once. Otherwise hit the source of the milling directly.
    const paparazzi = v.rig.filter(f => live(f) && f.id === 'paparazzi').length
    if (!r.tags && paparazzi === 1 && leaks > 1 && !a.trashFromHQ)
      return plan(urgent ? 19 : 11, close)
    return
  }
  // Taking the first shot may strand Hedge Fund and leave the Runner
  // free to use the protected copy next turn. Bank the transaction first
  // if it allows another shot. Keep basic credit clicks for scoring.
  if (id !== 'hedge_fund' || c.clicks < 3) return
  const offered = v.actions.find(t => t.kind === 'trash-resource' && t.id === leak)
  if (!offered || c.credits >= 2 * (offered.creditCost ?? 2)) return
  let guarded = false
  visitRig(v, f => { if (live(f) && f.id === 'fall_guy') guarded = true })
  if (guarded || leaks > 1) return plan(urgent ? 19 : 12, economy)
}

export function grinder(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, { corp: c, runner: r, decklist: list } = v
  const identity = baseDesign(c.identity.id!), id = f?.id
  if (v.side !== 'corp' || !x.skirmish || x.intro) return
  const defense = !x.easy && stopLeak(x, a, id)
  if (defense) return defense
  if (cardHints[c.identity.id!]?.firstNetSelect) {
    const tactic = chronosPlan(x, a, f)
    if (tactic) return tactic
    if (a.kind === 'play' && id === 'neural_emp' && !c.identity.suppressed && c.credits >= 7 &&
        r.hand.length && !x.m.usedTools?.includes(c.identity.uid) && !armor(x) && !finish(x)) return plan(7, damage)
  }
  if (identity === cyber) {
    if (id === chips && r.handSize <= 0 && a.kind === 'advance' &&
        counters(f) < (spec(f).advancement ?? 3)) return plan(45, shrink)
    if (a.kind === 'rez' && id === 'ryon_knight' && v.run && !r.clicks && x.server(v.run.server)?.root.includes(f!))
      return plan(18, shrink)
    if (a.kind === 'play' && id === 'mushin_no_shin') {
      const best = Math.max(0, ...c.hand.map(t => mushin(x, t)))
      if (best > 8) return plan(best, best === 15 ? shrink : protect)
    }
    if (v.focus?.id === 'mushin_no_shin' && f && isAgenda(f) && !f.selected && c.hand.includes(f))
      return plan(mushin(x, f), id === chips ? shrink : protect)
  }
  if (identity !== pu && identity !== pe && !cardHints[c.identity.id!]?.trashPerFacedown &&
      !((list?.[bio] ?? 0) >= 2 && (list?.[hostile] || list?.[pavilion]))) return
  if (v.phase === 'action' && v.active === 'corp' && c.clicks &&
      (id === 'ronin' || id === 'neural_emp' || a.kind === 'credit') && a === finish(x))
    return plan(79, damage)

  if (a.discardCount && id && !f?.selected) {
    // Archives access still fires these. Hold Snare and a finishing
    // EMP ahead of interchangeable assets, but keep scoring targets.
    if (id === 'shock' || id === 'breached_dome') return plan(28, damage)
    if (id === 'neural_emp' || id === 'snare') return plan(7, damage)
  }
  if (a.kind === 'draw' && c.deck >= 10 && c.credits >= 4 && c.hand.length === c.handSize &&
      (has(c.hand, 'shock') || has(c.hand, 'breached_dome') ||
        !!cardHints[c.identity.id!]?.trashPerFacedown && c.hand.some(t => !isAgenda(t))))
    return plan(6, 'Refill HQ to find defenses and make agendas harder to steal.')
  if (a.kind === 'play' && f && id) {
    if (id === 'mushin_no_shin') return plan(Math.max(0, ...c.hand.map(t => mushin(x, t))), ambush)
    if (id === 'load_testing') return plan(has(x.roots, bio) || !r.hand.length ? 8 : 3, damage)
    if (id === 'neural_emp')
      return plan(!r.deck || identity === pu && c.credits >= 5 ? 6 : 0, damage)
    if (!a.server) return
    const site = x.server(a.server)
    if (spec(f).type === 'ice') {
      if (site?.root.some(t => naked.has(t.id!))) return skip
      // Kakugo taxes every pass even against a complete rig. First
      // cover a central they can otherwise breach repeatedly.
      if (id === 'kakugo' && site && !site.ice.length && c.credits >= 4) {
        if (site.id === 'rd' && c.deck) return plan(13, damage)
        if (site.id === 'hq' && c.hand.some(isAgenda)) return plan(13.1, damage)
      }
      return
    }
    if (naked.has(id) && site?.ice.length) return skip
    if (site?.root.some(t => spec(t)?.type !== 'upgrade')) return
    const priority = engine(x, id)
    if (priority !== undefined) return plan(priority, damage)
    if (id === 'ronin' && !site?.ice.length) return plan(2, ambush)
    // Central access hazards are valuable in HQ. A known Snare in a
    // remote rarely draws another visit. Psychic Field needs a server.
    if (id === 'snare' || id === 'shock' || id === 'breached_dome') return skip
    if (id === 'psychic_field' && !site?.ice.length) return plan(6, ambush)
  }
  if (a.kind === 'rez') {
    if (id === bio) {
      if (v.servers.some(s => s.ice.length && s.root.includes(f!))) return skip
      return v.active === 'corp' && v.phase === 'start-window' ? plan(20, damage) : skip
    }
    if (id === hostile) return plan(12, damage)
    if (id === pavilion) return r.deck && !x.roots.some(t => t.id === pavilion && t.rezzed) ? plan(9, damage) : skip
    if (id === 'ronin') return counters(f) >= 4 && v.active === 'corp' && c.clicks ? plan(12, damage) : skip
  }
  if (a.kind === 'advance' && id === 'ronin' && counters(f) < 4)
    return plan(counters(f) >= 2 ? 9 : 6, damage)
  if (a.kind === 'ability' && id === 'ronin') return plan(13, damage)
  if ((a.kind === 'choice' || a.kind === 'select') && f && id && !a.trigger && !f.selected && !v.funding) {
    const source = v.focus?.id
    if (source === 'mushin_no_shin' && a.answer === undefined && c.hand.includes(f))
      return plan(mushin(x, f), ambush)
    if (a.pickPurpose === 'recycle' && c.discard.includes(f)) {
      if (isAgenda(f)) return plan(20, protect)
      if (id === 'shock' || id === 'breached_dome') return c.deck ? skip : plan(1, protect)
      return plan(engine(x, id) ?? (id === 'snare' || id === 'neural_emp' ? 8 : 3), protect)
    }
    if (source === 'clone_suffrage_movement' && c.discard.includes(f))
      return plan(id === 'neural_emp' ? 10 : id === 'load_testing' ? 8 : id === 'hedge_fund' ? 7 : 3, economy)
  }
}
