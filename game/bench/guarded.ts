/** Campaign and constructed opponents. These policies only consume the same projection as a human seat. */
import { cards } from '../catalog.ts'
import type { View, Face, Server, Action } from '../types.ts'

export type Difficulty = 'easy' | 'medium' | 'hard'
export interface Memory {
  turn?: number
  runs?: Record<string, number>
  success?: boolean
  checked?: string[]
  reached?: Record<string, boolean>
  runCard?: string
  installedAgenda?: boolean
  standardCorp?: boolean
}
type Plan = { score: number; reason: string }
const plan = (score: number, reason: string): Plan => ({ score, reason })
const skip = plan(-100, 'Keep your resources for the next window.')
const spec = (c?: Face) => cards[c?.id ?? '']
const counters = (c?: Face, type = 'advancement') => c?.counters?.[type] ?? 0
const remote = (s: Server) => !['hq', 'rd', 'archives'].includes(s.id)
const isAgenda = (c: Face) => spec(c)?.type === 'agenda'
const left = (c: Face) => (c.advancement ?? spec(c)?.advancement ?? 0) - counters(c)
const has = (list: Face[], id: string) => list.some((c) => c.id === id)
const strength = (c: Face) => c.strength ?? spec(c)?.strength ?? 0
const classes: Record<string, string> = {
  cleaver: 'barrier',
  marjanah: 'barrier',
  carmen: 'sentry',
  echelon: 'sentry',
  unity: 'code gate',
  buzzsaw: 'code gate',
  mayfly: 'ai',
}
for (const c of Object.values(cards)) {
  if (!c.subtypes.includes('icebreaker')) continue
  const type = c.subtypes.find((t) => ['fracter', 'decoder', 'killer', 'ai'].includes(t))
  if (type)
    classes[c.id] =
      type === 'fracter' ? 'barrier' : type === 'decoder' ? 'code gate' : type === 'killer' ? 'sentry' : 'ai'
}
const supports = (id: string, ice: Face) =>
  classes[id] === 'ai' ||
  (ice.iceTypes ?? spec(ice)?.subtypes)?.some((x) => x.toLowerCase().replace(/_/g, ' ') === classes[id])
const defaultServer: Server = { id: 'new', label: 'New remote', root: [], ice: [] }
function context(v: View, difficulty: Difficulty, m: Memory) {
  const faces = new Map<string, Face>()
  function register(c: Face) {
    faces.set(c.uid, c)
    c.hosted?.forEach(register)
  }
  for (const p of [v.runner, v.corp]) {
    ;[p.identity, ...p.hand, ...p.scored, ...p.discard, ...p.other].forEach(register)
  }
  v.rig.forEach(register)
  v.servers.forEach((s) => [...s.root, ...s.ice].forEach(register))
  if (v.focus && !faces.has(v.focus.uid)) register(v.focus)
  return {
    v,
    m,
    easy: difficulty === 'easy',
    hard: difficulty === 'hard',
    faces,
    breakers: v.rig.filter((c) => classes[c.id ?? '']),
    roots: v.servers.flatMap((s) => s.root),
    server: (key?: string) => v.servers.find((s) => s.id === key || s.label === key),
  }
}
type Context = ReturnType<typeof context>

// Estimate the price of a full break. During an encounter, actual legal
// dynamic abilities from the rules engine always take precedence over estimates.
function breakCost(x: Context, b: Face, ice: Face, s?: Server) {
  if (!b.id || !ice.id || !supports(b.id, ice)) return Infinity
  let power = strength(ice)
  if (!ice.rezzed && ice.id === 'palisade' && s && remote(s)) power = 4
  if (ice.id === 'sandstone' && !x.v.run) power--
  if (!ice.rezzed && ice.id === 'pharos' && counters(ice) >= 3) power = 10
  const diff = Math.max(0, power - strength(b))
  const n =
    ice.id === 'envelopment'
      ? ice.rezzed
        ? Math.max(0, counters(ice, 'power') - (ice.subs?.filter((sub) => sub.broken).length ?? 0))
        : 4
      : ice.subs?.length || spec(ice)?.text.match(/\[subroutine\]/gi)?.length || 1
  switch (b.id) {
    case 'cleaver':
      return 2 * diff + Math.ceil(n / 2)
    case 'buzzsaw':
      return 3 * diff + Math.ceil(n / 2)
    case 'marjanah':
      return diff + (x.m.success ? 1 : 2) * n
    case 'unity':
      return Math.ceil(diff / Math.max(1, x.breakers.length)) + n
    case 'carmen':
      return 2 * Math.ceil(diff / 3) + n
    case 'echelon':
      return 3 * Math.ceil(diff / 2) + n
    case 'mayfly':
      return diff + n
    default:
      return diff + n // Approximation for unfamiliar constructed breakers
  }
}
const price = (x: Context, ice: Face, s?: Server) =>
  Math.min(...x.breakers.map((b) => breakCost(x, b, ice, s)))

// Before making a run, walk known ice outside in with a budget of credits,
// clicks and damage capacity. Unknown ice is a risk term, never looked up.
function run(x: Context, s: Server, via = ''): Plan {
  const { v, m, hard, easy } = x
  const { runner: r, corp: c } = v
  const event = ['overclock', 'tread_lightly', 'jailbreak', 'tailgate', 'bravado'].includes(via)
  const grip = r.hand.length - (event && !v.prompt ? 1 : 0)
  const count = m.runs?.[s.id] ?? 0
  const repeat = count > 0 && (easy || m.reached?.[s.id])
  const unknown = s.root.filter((card) => !card.id && !m.checked?.includes(card.uid))
  const first = !Object.values(m.runs ?? {}).some(Boolean)
  const extra =
    via === 'conduit'
      ? counters(
          v.rig.find((f) => f.id === 'conduit'),
          'virus',
        )
      : via === 'tailgate'
      ? 2
      : via === 'jailbreak'
      ? 1
      : 0
  let reward: number,
    reason: string,
    risk = 0
  if (s.id === 'rd' || s.id === 'hq') {
    if (s.id === 'rd' ? !c.deck : !c.hand.length) return skip
    reward = (hard ? 3.65 : 4.3) + (s.id === 'rd' ? 0.25 : 0)
    if (s.id === 'hq' && has(v.rig, 'docklands_pass') && !repeat) reward += 1.8
    if (extra) reward += (hard ? 1.45 : 1.9) * Math.min(3, extra)
    if (via === 'conduit') reward += 0.8
    if (repeat) {
      // Conduit adds one fresh card each time. Ordinary R&D runs repeat the same card.
      if (s.id === 'rd' && !extra) return skip
      reward = s.id === 'rd' ? 4.2 : reward - count * (hard ? 2.7 : 2.3)
    }
    if (first && r.identity.id === 'zahya_sadeghi_versatile_smuggler') reward += 0.75
    reason =
      s.id === 'rd'
        ? 'Get to R&D before the Corp draws its next agenda.'
        : 'HQ can hold agendas the Corp cannot safely install.'
    if (extra) reason = 'Several accesses in one breach improve your chance of finding an agenda.'
  } else if (s.id === 'archives') {
    if (repeat) return skip
    reward = c.discard.some(isAgenda) ? 18 : c.discard.some((f) => !f.id) ? 3.4 : 0.4
    reason = 'A single successful breach lets you check every card in Archives.'
  } else {
    if (repeat) return skip
    if (s.root.some(isAgenda)) reward = 20
    else if (unknown.length) {
      const placed = Math.max(...unknown.map((f) => counters(f)))
      reward = (easy ? 4 : hard ? 9.5 : 8.8) + (placed ? (hard ? 5 : 3) : 0)
      if (!easy && grip < 2 + placed && r.deck > 0 && 2 + placed <= r.handSize + 2) risk += hard ? 15 : 11
    } else if (
      s.root.some((f) => ['nico_campaign', 'regolith_mining_license', 'clearinghouse'].includes(f.id ?? ''))
    ) {
      reward = r.credits >= 3 && hard ? 4.8 : 1.5
    } else return skip
    reason = unknown.length
      ? 'Check this remote before the Corp can score. A facedown card could also be an ambush.'
      : 'Breach the remote to take its agenda or cut off the Corp’s income.'
  }
  if (easy && !first) reward -= 3
  if (via === 'red_team') reward += 2.9
  if (via === 'bravado') reward += 5
  const funding = via === 'overclock' ? 5 : 0
  const entry =
    event && !v.prompt ? Math.max(0, (cards[via].cost ?? 0) - (via === 'tailgate' ? s.ice.length : 0)) : 0
  const budget = r.credits + funding - entry
  let cost = 0,
    clicks = r.clicks - (v.prompt ? 0 : 1),
    damage = 0
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const ice = s.ice[i]
    if (!ice.rezzed) {
      const available = c.credits - (via === 'tread_lightly' ? 3 : 0)
      if (available > 0) {
        if (hard) {
          const missing = has(v.rig, 'mayfly') ? 0 : Math.max(0, 3 - x.breakers.length)
          risk += 0.25 + missing * (remote(s) ? 0.9 : 0.36)
          if (budget - cost < 4) risk += remote(s) ? 2 : 0.7
        } else risk += x.breakers.length >= 2 ? 0.4 : 0.9
        if (available >= 4 && grip < 2) risk += 3
      }
      if (via === 'tread_lightly' && c.credits > 0) reward += 0.65
      continue
    }
    let passage = price(x, ice, s)
    if (ice.id === 'bran_1_0' && clicks >= 2 && passage > 5 && !easy) {
      clicks -= 2
      risk += 2.2
      passage = 0
    } else if (hard && ice.id === 'karuna' && !Number.isFinite(passage) && grip - damage >= 4) {
      damage += 4
      passage = 0
      risk += 4
    } else if (ice.id === 'envelopment' && !counters(ice, 'power')) passage = 0
    else if (ice.id === 'whitespace' && r.credits - cost >= 10) passage = Math.min(passage, 3)
    else if (ice.id === 'tithe' && passage > budget - cost) {
      damage++
      passage = 0
      risk += 1
    } else if (ice.id === 'diviner' && !Number.isFinite(passage) && grip - damage >= 3) {
      damage++
      passage = 0
      risk += 2
    } else if (ice.id === 'funhouse') {
      passage = Math.min(passage, 2)
      risk += 1
    }
    if (!Number.isFinite(passage)) return skip
    cost += passage
  }
  if (has(s.root, 'manegarm_skunkworks')) {
    if (clicks < 2) cost += 5
    else risk += 1.5
  }
  if (cost > budget || damage > grip) return skip
  if (!easy && damage && remote(s) && unknown.length && grip - damage < 2) risk += 6
  // An unopposed HQ or R&D breach remains worthwhile even with an empty bank.
  const tax = (Math.max(0, cost - funding) + entry) * (hard ? 0.26 : 0.36)
  if (via === 'overclock' && cost === 0 && s.ice.some((f) => !f.rezzed) && x.breakers.length) reward += 0.55
  return plan(reward - risk - tax, reason)
}

function breakerValue(x: Context, id: string) {
  if (!classes[id] || x.breakers.some((b) => classes[b.id!] === classes[id])) return -10
  const missing = x.v.servers.some((s) =>
    s.ice.some((ice) => ice.id && supports(id, ice) && !Number.isFinite(price(x, ice))),
  )
  if (id === 'mayfly') return missing ? 4.3 : 1.2
  if (id === 'carmen' && !missing && !x.m.success && !x.easy) return 2.4
  return (missing ? 7.4 : x.hard ? 2.6 : 4.2) + (classes[id] === 'barrier' ? 0.6 : 0)
}
function bestRun(x: Context, id: string) {
  const suitable = x.v.servers.filter((s) =>
    id === 'jailbreak'
      ? ['hq', 'rd'].includes(s.id)
      : id === 'bravado'
      ? s.ice.length > 0
      : id === 'red_team'
      ? !remote(s) && !x.m.runs?.[s.id]
      : id === 'conduit'
      ? s.id === 'rd'
      : id === 'tailgate'
      ? s.id === 'hq'
      : true,
  )
  return suitable.reduce((best, s) => {
    const proposal = run(x, s, id)
    return proposal.score > best.score ? proposal : best
  }, skip)
}

function runner(x: Context, a: Action, f?: Face): Plan {
  const { v, hard, easy, m } = x
  const { runner: r, rig } = v
  const hand = r.hand.length,
    money = r.credits
  const id = f?.id ?? ''
  const moneyGoal = hard ? 14 : 7
  const moneyReason = 'Keep enough credits to install a breaker and use it on the same turn.'
  const blocker = x.faces.get(v.run?.ice ?? '')
  if (v.run) {
    if (hard && blocker?.id === 'envelopment' && f && supports(id, blocker) && classes[id]) {
      // Leave the final self-trash subroutine intact.
      if (!blocker.subs?.some((t) => !t.broken && !t.fired && /end the run/i.test(t.label))) return skip
      if (a.dynamic === 'auto-pump-and-break' || /fully break/i.test(a.label)) return skip
      if (
        r.credits + (v.run.credits ?? 0) >= breakCost(x, f, blocker) &&
        (/^Break/.test(a.label) || (strength(f) < strength(blocker) && a.label.includes('strength')))
      )
        return plan(12, 'Break only the subroutines that end the run. Let this ice trash itself.')
    }
    if (blocker && (a.dynamic === 'auto-pump-and-break' || /fully break/i.test(a.label)) && f) {
      const cost = breakCost(x, f, blocker)
      return plan(
        14 - 0.3 * (Number.isFinite(cost) ? cost : 4) - (id === 'mayfly' ? 2 : 0),
        'Break the remaining subroutines before they fire.',
      )
    }
    if (
      blocker?.id === 'afshar' &&
      f &&
      supports(id, blocker) &&
      a.kind === 'ability' &&
      blocker.subs?.some((s) => !s.broken && !s.fired && /end the run/i.test(s.label))
    ) {
      if (/^Break/.test(a.label) || (strength(f) < strength(blocker) && a.label.includes('strength')))
        return plan(5, 'Afshar allows a single break at HQ. Use it on the last subroutine.')
    }
    if (a.kind === 'runner-ability' && id === 'bran_1_0') {
      const need =
        blocker?.subs?.filter((s) => !s.broken && !s.fired && /end the run/i.test(s.label)).length ?? 0
      return need && r.clicks >= need
        ? plan(
            hard && price(x, blocker!) > 5 ? 14 : 6,
            'Spend a click to break an end-the-run subroutine on this bioroid.',
          )
        : skip
    }
    if (
      id === 'leech' &&
      blocker &&
      x.breakers.some((b) => supports(b.id!, blocker) && strength(b) < strength(blocker))
    ) {
      return plan(21, 'Lower the ice’s strength first to save credits on the break.')
    }
    return skip
  }
  switch (a.kind) {
    case 'credit':
      return plan(money < 2 ? 5 : money < 5 ? 3.5 : money < moneyGoal ? (hard ? 3.5 : 2.4) : 0.8, moneyReason)
    case 'draw': {
      if (!r.deck) return skip
      const danger =
        hard &&
        v.servers.some(
          (s) =>
            remote(s) &&
            s.root.some(
              (t) => !t.id && !m.checked?.includes(t.uid) && hand < 2 + counters(t) && hand < r.handSize + 1,
            ),
        )
      const urgent = hand < 2 || danger || (!!r.tags && hand < 4)
      return plan(
        urgent ? 6.7 : hand < r.handSize ? (hard ? 4.2 : 3.2) : money >= moneyGoal ? 1.5 : 0,
        urgent
          ? 'Each point of damage trashes a card. Draw before risking a facedown remote.'
          : 'Look for income or a missing icebreaker.',
      )
    }
    case 'remove-tag':
      return plan(
        easy ? 3 : hard && (r.clicks === 1 || hand < 4) ? 6.6 : 4.6,
        'While tagged, your resources are vulnerable and some Corp cards can deal heavy damage.',
      )
    case 'run': {
      const s = x.server(a.server)
      return s ? run(x, s) : skip
    }
    case 'ability': {
      if (a.abilityIndex && id !== 'smartware_distributor') return skip
      switch (id) {
        case 'telework_contract':
          return plan(
            money < moneyGoal ? 7.6 : 2.2,
            'Telework yields three credits in one click, once each turn.',
          )
        case 'smartware_distributor':
          return plan(counters(f, 'credit') ? 0 : 3.9, 'Set up three turns of income with one click.')
        case 'pennyshaver':
          return plan(counters(f, 'credit') >= 2 && money < moneyGoal ? 7.4 : 0, moneyReason)
        case 'fermenter':
          return plan(counters(f, 'virus') >= 3 && money < moneyGoal ? 7.3 : 0, moneyReason)
        case 'red_team':
        case 'conduit':
          return bestRun(x, id)
        default:
          return skip
      }
    }
    case 'play': {
      if (classes[id]) return plan(breakerValue(x, id), 'Cover an ice type your rig is missing.')
      if (has(rig, id)) return skip
      switch (id) {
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
        case 'bravado':
        case 'tailgate':
        case 'jailbreak':
        case 'overclock':
        case 'tread_lightly':
          return bestRun(x, id)
        case 'dreamnet':
          return plan(8.5, 'Draw a card each turn you make a successful run.')
        case 'swift':
          return plan(7.8, 'Your first run event each turn refunds a click.')
        case 'docklands_pass':
        case 'conduit':
          return plan(
            easy ? 3.9 : hard ? 7.9 : 6.3,
            'Build repeatable access to several cards in one breach.',
          )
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
          return plan(1.9, 'Additional memory leaves room for a larger rig.')
        default:
          return plan(1.2, 'Consider adding this card to your setup.')
      }
    }
    default:
      return skip
  }
}

// Judge the *passage*, not the printed rez cost. In particular, a tax
// that can be taken as damage is not a wall against a full grip.
function iceThreat(x: Context, f: Face, s: Server) {
  const r = x.v.runner
  const cost = price(x, f, s)
  const threat = Math.min(9, cost)
  switch (f.id) {
    case 'tithe':
      return 0.6
    case 'diviner':
      return Math.min(threat, 1.9)
    case 'karuna':
      return Math.min(threat, r.hand.length >= 4 ? 3 : 5)
    case 'bran_1_0':
      return Math.min(threat, 4.5)
    case 'funhouse':
      return Math.min(threat + 1.3, 2.3)
    case 'whitespace':
      return r.credits >= 7 ? Math.min(threat, 2.6) : threat
    case 'ping':
      return threat + (!f.rezzed ? 0.6 : 0)
    case 'sandstone':
      return Math.max(1, threat - 0.75)
    case 'afshar':
      return s.id === 'hq' ? Math.max(3, threat) : threat
    case 'envelopment':
      return f.rezzed && !counters(f, 'power') ? 0 : threat
    default:
      return threat
  }
}
// Pay for the defenses in the order the Runner encounters them. A
// rezzed layer costs nothing. A facedown upgrade still needs a budget.
function barrier(x: Context, s: Server, budget: number) {
  let tax = 0,
    paid = 0,
    stop = false
  for (const ice of [...s.ice].reverse()) {
    const fee = ice.rezzed ? 0 : spec(ice).cost ?? 0
    if (budget - paid < fee) continue
    const value = iceThreat(x, ice, s)
    if (!value) continue
    paid += fee
    tax += value
    if (value >= 7 && !Number.isFinite(price(x, ice, s))) stop = true
  }
  const gate = s.root.find((f) => f.id === 'manegarm_skunkworks')
  if (gate && (gate.rezzed || budget - paid >= 2)) {
    if (!gate.rezzed) paid += 2
    tax += 3
  }
  return { tax, paid, stop }
}
const protection = (x: Context, s: Server, budget: number) => barrier(x, s, budget).tax
const incomeOnAdvance = (x: Context) => (x.v.corp.identity.id === 'weyland_consortium_built_to_last' ? 2 : 0)
const bonusAdvance = (x: Context) => x.v.corp.hand.filter((f) => f.id === 'seamless_launch').length
function agendaRoom(x: Context, s: Server, f: Face) {
  const { corp: c, runner: r } = x.v
  const needed = left(f)
  if (
    c.clicks > needed &&
    c.credits >= Math.max(1, needed - incomeOnAdvance(x)) &&
    f.id !== 'vulnerability_audit'
  )
    return plan(27, 'Install, advance and score in one turn.')
  if (!s.ice.length) return skip
  const now = Math.max(0, needed - 3 - (x.easy ? 0 : bonusAdvance(x)))
  // Leave no more work than can be finished next turn. If that
  // requires an advance now, reserve the promised credits first.
  if (now >= c.clicks) return skip
  const income = now ? incomeOnAdvance(x) : 0
  const reserve = Math.max(0, c.credits - now + income)
  const guard = barrier(x, s, reserve)
  if (guard.tax < 1.3) return skip
  const minTax = x.hard ? Math.min(r.credits + 4, fortress(x) ? 19 : 13) : x.easy ? 1.3 : 5
  // R&D running out can justify taking a calculated risk, never
  // offering a free steal. Wait to draw or finance another layer.
  if (!guard.stop && guard.tax < minTax && c.deck >= 6) return skip
  if (x.hard && !c.credits && now) return skip
  let score = x.easy ? 5.7 : x.hard ? (fortress(x) ? 12 : 10) : 7.7
  score += Math.min(12, guard.tax) * 0.13
  if (x.hard) {
    const later = needed - now
    const nextActions = Math.max(Math.ceil(later / 2), later - bonusAdvance(x))
    const after = reserve - guard.paid + c.clicks - 1 - now + (incomeOnAdvance(x) ? 1 : 0)
    if (after + 3 - nextActions < nextActions) score -= 3.2
    score += f.id === 'offworld_office' && c.credits < 10 ? 1 : (spec(f).points ?? 0) * 0.45
    if (c.points + (spec(f)?.points ?? 0) >= c.goal) score += 1.4
  }
  return plan(score, 'Keep the remote funded and finish this agenda on your next turn.')
}
// Switchyard can hold a remote with repeatable barriers. Gateway Weyland
// and Jinteki shift more resources to HQ and R&D to slow central multi-access.
// Distinguish them only through our own revealed cards and identity.
const fortress = (x: Context) =>
  x.hard && x.m.standardCorp && x.v.corp.identity.id === 'weyland_consortium_built_to_last'
function corpInstall(x: Context, s: Server, f: Face): Plan {
  const { v, easy, hard } = x
  const { corp: c, runner: r } = v
  const agendas = c.hand.filter(isAgenda)
  const deployed = x.roots.some(isAgenda)
  const attrition =
    hard &&
    (c.identity.id === 'jinteki_restoring_humanity' ||
      (c.identity.id === 'weyland_consortium_built_to_last' && !x.m.standardCorp))
  const occupied = s.root.some((g) => spec(g)?.type === 'asset' || isAgenda(g))
  const budget = c.credits + c.clicks - 1
  const defense = protection(x, s, budget)
  const id = f.id!
  switch (spec(f)?.type) {
    case 'ice': {
      if (s.id === 'archives' || c.credits < s.ice.length) return skip
      if (
        deployed &&
        s.ice.length &&
        v.servers.some(
          (room) => room.root.some(isAgenda) && protection(x, room, c.credits - s.ice.length) === 0,
        )
      )
        return skip
      const cost = spec(f).cost ?? 0
      const duplicate = s.ice.some((i) => i.id === id)
      const coverage = iceThreat(x, f, s)
      let score: number
      if (remote(s)) {
        // Keep investments concentrated in one scoring server.
        if (!s.ice.length && v.servers.some((other) => remote(other) && other.ice.length)) return skip
        if (occupied && !s.root.some(isAgenda) && !has(s.root, 'urtica_cipher')) return skip
        if (!agendas.length && !deployed) score = hard ? 4.5 : 3.3
        else if (s.ice.length === 0) score = easy ? 5.5 : attrition ? 6 : fortress(x) ? 8 : hard ? 7.5 : 6.3
        else
          score =
            defense < (hard ? Math.min(r.credits + 5, 13) : easy ? 2 : 6)
              ? fortress(x)
                ? 6.55
                : hard
                ? 7.3
                : 6.9
              : 3.7
        if (coverage < 1.3) return skip
        if (hard && c.credits < s.ice.length + cost && deployed) score -= 3
      } else {
        const pressure =
          s.id === 'rd'
            ? has(v.rig, 'conduit')
            : agendas.length > 1 || (agendas.length > 0 && has(v.rig, 'docklands_pass'))
        score =
          s.id === 'rd'
            ? attrition
              ? 8
              : fortress(x)
              ? 4.55
              : 6.3
            : agendas.length
            ? attrition
              ? 8
              : fortress(x)
              ? 4.45
              : 6.25
            : 2.7
        if (pressure && hard) score += 1.1
        if (s.ice.length) {
          if (hard) score -= pressure && defense <= 10 ? 0.5 : fortress(x) ? 1.3 : 2.5
          else score -= pressure && defense <= 4 ? 1.5 : 3.2
        }
      }
      score +=
        (attrition ? 0.85 : fortress(x) ? 0.16 : hard ? 0.2 : 0.31) * (coverage - 3.2) -
        Math.max(0, cost - budget) * 0.42
      score -= s.ice.length * 0.95 + (duplicate ? 1.3 : 0) + cost * 0.065
      return plan(
        score,
        remote(s)
          ? 'Protect a remote before installing an agenda. Keep credits available to rez this ice.'
          : s.id === 'rd'
          ? 'Force the Runner to deal with ice before seeing your next draw.'
          : 'Protect agendas in HQ from repeated random accesses.',
      )
    }
    case 'agenda': {
      if (deployed || (occupied && !has(s.root, 'urtica_cipher'))) return skip
      return agendaRoom(x, s, f)
    }
    case 'asset': {
      if (occupied) return skip
      if (id === 'urtica_cipher') {
        if (has(x.roots, id) || deployed) return skip
        return plan(
          easy ? 1.6 : hard && r.hand.length < 4 && c.clicks >= 2 ? 6.9 : 3.3,
          'Install the ambush as if it were an agenda. Keep it facedown.',
        )
      }
      if (has(x.roots, id) || s.ice.length) return skip
      return plan(
        id === 'nico_campaign' ? 7.1 : c.credits <= 8 ? 6.7 : 4.3,
        'An economy asset turns this remote into a source of credits.',
      )
    }
    case 'upgrade':
      return remote(s) && s.ice.length && !has(s.root, id)
        ? plan(id === 'manegarm_skunkworks' ? 6.7 : 3.5, 'A remote can have both an upgrade and an agenda.')
        : skip
    default:
      return skip
  }
}

function corp(x: Context, a: Action, f?: Face): Plan {
  const { v, easy, hard, roots } = x
  const { corp: c, runner: r } = v
  const id = f?.id ?? ''
  const money = c.credits
  const reserve = hard ? 14 : 9
  const installed = roots.find(isAgenda)
  const scoreNow =
    !!installed &&
    left(installed) <= c.clicks &&
    left(installed) <= money + c.clicks - left(installed) + (counters(installed) ? 0 : incomeOnAdvance(x))
  const remoteAgenda = installed && v.servers.find((s) => s.root.includes(installed))
  const fullBudget = remoteAgenda ? barrier(x, remoteAgenda, Infinity).paid : 0
  if (remoteAgenda) {
    // The legal rez quote includes modifiers such as Tread Lightly.
    const optionalCost =
      a.kind === 'rez' && !remoteAgenda.root.includes(f!) && !remoteAgenda.ice.includes(f!)
        ? Number(a.label.match(/· (\d+) cr/)?.[1] ?? spec(f).cost ?? 0)
        : a.kind === 'advance' && f !== installed
        ? 1
        : a.kind === 'expend'
        ? spec(f).cost ?? 0
        : a.kind === 'trash-resource'
        ? 2
        : a.kind === 'play' && ['public_trail', 'retribution'].includes(id)
        ? spec(f).cost ?? 0
        : 0
    if (optionalCost > 0 && money - optionalCost < fullBudget) return skip
  }
  switch (a.kind) {
    case 'credit':
      return plan(
        money < fullBudget
          ? 7.2
          : money < 3
          ? 6.8
          : money < 5
          ? 5
          : money < reserve
          ? fortress(x)
            ? 3
            : 3.3
          : 0.8,
        'Ice only protects your agenda if you can pay its rez cost.',
      )
    case 'draw':
      return plan(
        !c.deck
          ? -100
          : !installed && !c.hand.some(isAgenda) && c.hand.length < c.handSize
          ? fortress(x)
            ? 2.6
            : 4.7
          : c.hand.length < 3
          ? 3.8
          : money >= reserve && c.deck > 6
          ? 1.4
          : 0,
        'Look for the next agenda or another way to protect it.',
      )
    case 'score':
      return plan(40, 'This agenda is ready. Scoring it costs no click.')
    case 'advance': {
      if (!f) return skip
      if (isAgenda(f)) {
        // Avoid identifying a facedown agenda when the following turn already
        // has enough clicks to score, including a possible Seamless Launch.
        const nextTurn = 3 + (easy ? 0 : bonusAdvance(x))
        if (left(f) <= 0 || (x.m.installedAgenda && left(f) <= nextTurn && !scoreNow)) return skip
        if (scoreNow && x.m.installedAgenda) return plan(27, 'Finish scoring before the Runner gets a turn.')
        if (
          !scoreNow &&
          remoteAgenda &&
          !barrier(x, remoteAgenda, money - 1 + (counters(f) ? 0 : incomeOnAdvance(x))).tax
        )
          return skip
        let score = scoreNow ? 16 : 11
        if (
          hard &&
          scoreNow &&
          left(f) === 1 &&
          id === 'orbital_superiority' &&
          !r.tags &&
          has(c.hand, 'public_trail') &&
          c.clicks >= 2 &&
          c.credits >= 5
        )
          score = 8.2
        return plan(
          score,
          'Each basic advance costs one click and one credit. Meet the requirement, then score.',
        )
      }
      if (id === 'urtica_cipher' && counters(f) < 2)
        return plan(
          counters(f) ? 3.1 : 6.1,
          'Advancing this facedown ambush makes it look like an agenda and increases its damage.',
        )
      if (id === 'pharos' && counters(f) < 3 && money > 6)
        return plan(
          hard && v.servers.some((s) => remote(s) && s.ice.includes(f)) ? 5 : 2.6,
          'At three advancements Pharos becomes much more expensive to break.',
        )
      return skip
    }
    case 'rez':
      if (spec(f)?.type === 'ice') {
        const s = x.server(v.run?.server)
        if (remoteAgenda && s !== remoteAgenda && money - (spec(f).cost ?? 0) < fullBudget) return skip
        if (hard && s?.id === 'hq' && !c.hand.some(isAgenda) && money < 6 && !has(v.rig, 'red_team'))
          return skip
        return plan(14, 'Rezzing the approached ice makes the Runner face its subroutines.')
      }
      if (id === 'regolith_mining_license' && c.clicks && v.active === 'corp' && !scoreNow)
        return plan(8, 'Rez the mine so you can take three credits at a time.')
      if (id === 'nico_campaign' && !scoreNow)
        return plan(9, 'Rez before your next turn to collect the first payout.')
      if (v.run && x.server(v.run.server)?.root.includes(f!) && spec(f)?.type === 'upgrade')
        return plan(10, 'Rez the upgrade before the Runner reaches this server.')
      return skip
    case 'ability':
      if (id === 'regolith_mining_license')
        return plan(
          money < Math.max(fullBudget, reserve) ? 8.4 : money < 16 ? 3.6 : 0.9,
          'Taking three credits from the mine is more efficient than a basic credit action.',
        )
      if (id === 'nico_campaign') return plan(9, 'Collect credits before your turn begins.')
      return skip
    case 'expend':
      return id === 'tree_line' &&
        v.servers.some((s) => s.ice.some((i) => i.id === 'pharos' && counters(i) < 3))
        ? plan(9, 'Reach three advancements on Pharos with a single click.')
        : skip
    case 'purge':
      return plan(
        hard &&
          counters(
            v.rig.find((c) => c.id === 'conduit'),
            'virus',
          ) >= 3 &&
          !installed
          ? 7.6
          : 0,
        'Purge virus counters to reduce the number of R&D cards the Runner can access.',
      )
    case 'trash-resource':
      return plan(hard && money > 5 ? 5.2 : 0, 'Remove the Runner’s income while they are tagged.')
    case 'play':
      if (a.server && f) return corpInstall(x, x.server(a.server) ?? defaultServer, f)
      switch (id) {
        case 'seamless_launch':
          return installed && !x.m.installedAgenda && left(installed) >= 2
            ? plan(22, 'Two advancements in one click can let you score before another run.')
            : skip
        case 'hedge_fund':
        case 'hansei_review':
        case 'government_subsidy':
        case 'predictive_planogram':
          return plan(money < 12 ? 9 : 4.5, 'Use this operation to fund ice and advancements.')
        case 'retribution':
          return plan(v.rig.length ? 10 : 0, 'Trash a key part of the Runner’s rig while they are tagged.')
        case 'public_trail':
          return plan(
            money > 4 && !r.tags && (has(c.hand, 'retribution') || installed?.id === 'orbital_superiority')
              ? 10
              : 0,
            'A tag can enable a follow-up attack on the Runner or their rig.',
          )
        case 'neurospike':
          return plan(x.m.success ? 18 : -20, 'Use the agenda you just scored to deal net damage.')
        default:
          return skip
      }
    default:
      return skip
  }
}

function retain(x: Context, id: string) {
  if (cards[id]?.type === 'agenda') return 18
  if (has(x.v.rig, id)) return 0
  if (classes[id]) return Math.max(1, breakerValue(x, id))
  if (
    [
      'sure_gamble',
      'hedge_fund',
      'seamless_launch',
      'telework_contract',
      'mutual_favor',
      'conduit',
      'hansei_review',
    ].includes(id)
  )
    return 7
  return cards[id]?.type === 'ice' ? 3 : 2
}
function choice(x: Context, a: Action, f?: Face): Plan {
  const { v, m } = x
  const { runner: r, corp: c } = v
  const source = v.focus?.id
  const label = a.label.toLowerCase(),
    prompt = (v.prompt ?? '').toLowerCase()
  const id = f?.id ?? a.id ?? ''
  const s = x.server(a.server ?? a.label)
  if (s && v.side === 'runner' && !v.run) return run(x, s, source ?? m.runCard)
  if (/trash an existing/.test(prompt) && label === 'decline')
    return plan(15, 'Keep your existing defenses in place.')
  if (f?.selected) return skip
  if (/steal/i.test(label)) return plan(25, 'Stealing this agenda adds its points to your score.')
  if (/jack out/i.test(prompt) || source === 'karuna') {
    const jack = /jack out|^yes/.test(label)
    return plan(
      jack === r.hand.length < (x.hard ? 2 : 3) ? 12 : 1,
      jack ? 'Leave before suffering more damage.' : 'You have cards to spare for another subroutine.',
    )
  }
  if (v.side === 'runner' && v.run && /trash/.test(label) && !/do not|don.t/.test(label)) {
    const valuable =
      source === 'manegarm_skunkworks' || source === 'nico_campaign' || source === 'regolith_mining_license'
    const afford = m.runCard === 'overclock' || r.credits >= (valuable ? 3 : 6)
    return plan(afford ? 8 : -1, 'Trashing an accessed asset or upgrade denies the Corp its future use.')
  }
  if (/no action|leave|decline/.test(label)) return plan(0.7, 'Save the credits for another run.')
  if (/end the run/.test(label)) {
    const breakIt = /break/.test(prompt) || source === 'bran_1_0'
    return plan(breakIt ? 12 : -2, 'Prioritize end-the-run subroutines when you cannot break them all.')
  }
  if (v.side === 'runner' && /spend .*click|pay 5/.test(label))
    return plan(
      /click/.test(label) && r.credits <= 8 ? 9 : 7,
      'Pay this upgrade’s cost to reach the cards behind it.',
    )
  if (v.side === 'runner' && /take.*tag|pay 8|pay 4/.test(label)) {
    const accept = r.clicks > 0 || (r.credits < 10 && !has(v.rig, 'telework_contract'))
    return plan(
      /tag/.test(label) === accept ? 8 : 4,
      'A tag costs one click and two credits to remove later.',
    )
  }
  if (source === 'wildcat_strike')
    return plan(/draw/.test(label) ? 3 : 1, 'Deny the Runner immediate income.')
  if (source === 'predictive_planogram')
    return plan(/both/.test(label) ? 12 : /gain/.test(label) ? 8 : 1, 'Fund your next ice or advancement.')
  if (source === 'superconducting_hub' && c.deck < 3 && /^yes|draw/.test(label)) return skip
  if (source === 'seamless_launch' && f)
    return isAgenda(f) ? plan(16, 'Advance the agenda you want to score this turn.') : skip
  if (source === 'mutual_favor' && classes[id])
    return plan(
      14 + breakerValue(x, id) - (!x.easy && has(r.hand, id) ? 10 : 0),
      'Find a breaker for the ice you have seen.',
    )
  if (source === 'tree_line' && id === 'pharos' && counters(f) < 3)
    return plan(18, 'Pharos gains five strength at three advancement counters.')
  if (source === 'send_a_message' && cards[id]?.type === 'ice')
    return plan(5 + (cards[id].cost ?? 0), 'Take the most expensive rez for free.')
  if (source === 'bran_1_0' && v.side === 'corp' && cards[id]?.type === 'ice')
    return plan(
      8 + Math.min(0, c.credits - (cards[id].cost ?? 0)),
      'Install another layer of defense without a click.',
    )
  if (v.side === 'corp' && cards[id]?.side === 'runner')
    return plan(
      id === 'conduit' || classes[id] ? 9 : 5,
      'Remove a tool the Runner would otherwise use every turn.',
    )
  if (
    id &&
    (a.kind === 'discard' ||
      /discard|trash.*(grip|hq|hand|program)|memory/.test(prompt) ||
      source === 'hansei_review')
  ) {
    const duplicates = v[v.side].hand.filter((g) => g.id === id).length > 1
    return plan(
      21 - retain(x, id) + (duplicates ? 2 : 0),
      'Keep agendas, income and tools you have no other copy of.',
    )
  }
  if (id === 'overclock' || /overclock/.test(label))
    return plan(8, 'Use temporary hosted credits before your own pool.')
  if (/^cancel|^no$|^skip|^done/.test(label)) return plan(-0.5, 'Finish the selection.')
  if (/^yes/.test(label)) return plan(5, 'Use the optional effect this card offers.')
  return plan(1, 'Resolve this effect to continue play.')
}

function evaluate(x: Context, a: Action): Plan {
  const { v } = x
  const f = x.faces.get(a.card ?? '') ?? (a.id ? { uid: '', id: a.id } : undefined)
  switch (a.kind) {
    case 'keep':
    case 'mulligan': {
      const hand = v[v.side].hand
      const redraw =
        v.side === 'corp'
          ? !hand.some((t) => spec(t)?.type === 'ice') || hand.filter(isAgenda).length >= 3
          : !hand.some((t) =>
              [
                'sure_gamble',
                'telework_contract',
                'red_team',
                'creative_commission',
                'pennyshaver',
                'marjanah',
              ].includes(t.id ?? ''),
            )
      return plan(
        (a.kind === 'mulligan') === (!x.easy && redraw) ? 8 : 0,
        v.side === 'corp'
          ? 'Look for ice and enough money to protect a server.'
          : 'Look for early income before investing in breakers.',
      )
    }
    case 'choice':
    case 'select':
    case 'discard':
      return choice(x, a, f)
    case 'start-turn':
    case 'continue':
    case 'pass':
    case 'end-phase-12':
    case 'end-turn':
    case 'unbroken-subroutines':
    case 'start-next-phase':
      return plan(0, 'Continue to the next decision without spending anything else.')
    case 'undo':
    case 'concede':
    case 'hold':
      return plan(-10000, 'Leave this match decision to the player.')
    default:
      return v.side === 'runner' ? runner(x, a, f) : corp(x, a, f)
  }
}

// Look ahead at short, affordable lines on the public board. Unknown draws
// count toward surviving damage but are never assumed to be a specific card.
// The next decision always re-plans from the actual observation.
function prepareRemote(x: Context, best: { action: Action; score: number; reason: string }) {
  const { v } = x
  const targets = v.servers.filter(
    (s) => remote(s) && s.root.some((c) => isAgenda(c) || (!c.id && !x.m.checked?.includes(c.uid))),
  )
  if (!targets.length || v.runner.clicks < 2 || v.prompt || v.phase !== 'action') return best
  type Step = { a: Action; income: number; draw?: boolean; use?: Face; install?: Face }
  const steps: Step[] = []
  for (const a of v.actions) {
    const f = x.faces.get(a.card ?? '')
    if (a.kind === 'credit') steps.push({ a, income: 1 })
    if (a.kind === 'draw') steps.push({ a, income: 0, draw: true })
    if (!f?.id) continue
    if (a.kind === 'ability' && f.id === 'pennyshaver') steps.push({ a, income: 1 + counters(f, 'credit') })
    if (a.kind === 'ability' && f.id === 'telework_contract') steps.push({ a, income: 3 })
    if (a.kind !== 'play') continue
    if (f.id === 'sure_gamble' || f.id === 'strike_fund')
      steps.push({ a, use: f, income: f.id === 'sure_gamble' ? 4 : 3 })
    if (classes[f.id] && !has(v.rig, f.id))
      steps.push({ a, use: f, install: f, income: -(spec(f).cost ?? 0) })
  }
  // Compare running now with a run after installing a breaker, funding the
  // run, or drawing against an ambush. Second steps model only basic actions.
  const events = ['', ...['overclock', 'tread_lightly', 'bravado'].filter((id) => has(v.runner.hand, id))]
  for (const step of steps) {
    const h = v.runner.hand.filter((f) => f !== step.use)
    if (step.draw) h.push({ uid: '' })
    const rig = step.install ? [...v.rig, step.install] : v.rig
    const breakers = step.install ? [...x.breakers, step.install] : x.breakers
    const more = x.hard && v.runner.clicks > 2 ? ['', 'credit', 'draw'] : ['']
    for (const extra of more) {
      if (extra === 'draw' && v.runner.deck < 1 + Number(!!step.draw)) continue
      const runner = {
        ...v.runner,
        credits: v.runner.credits + step.income + Number(extra === 'credit'),
        hand: extra === 'draw' ? [...h, { uid: '' }] : h,
        clicks: v.runner.clicks - 1 - Number(!!extra),
      }
      const next = { ...x, breakers, v: { ...v, rig, runner } }
      for (const s of targets) {
        for (const event of events) {
          if (event && ((cards[event].cost ?? 0) > runner.credits || (event === 'bravado' && !s.ice.length)))
            continue
          const line = run(next, s, event)
          const score = line.score - (step.income > 1 ? 0.55 : 0.95) - (extra ? 1 : 0)
          if (score > best.score)
            best = {
              action: step.a,
              score,
              reason: step.draw
                ? 'Draw before the run to survive damage from a possible ambush.'
                : step.install
                ? 'Install a matching breaker before contesting the scoring remote.'
                : 'Fund an attack on this remote before the Corp gets another turn.',
            }
        }
      }
    }
  }
  return best
}

function rank(x: Context) {
  let best: { action: Action; reason: string; score: number } | undefined
  for (const action of x.v.actions) {
    const result = evaluate(x, action)
    if (!best || result.score > best.score) best = { action, ...result }
  }
  return best && !x.easy && x.v.side === 'runner' ? prepareRemote(x, best) : best
}

/** A hint is read-only and cannot change the match or opponent's observations. */
export function recommend(view: View): { action: Action; reason: string } | undefined {
  return rank(context(view, 'hard', {}))
}

/** The caller persists this memory alongside the match. Only observations and
 * legal options from the bot's own seat enter it. */
export function choose(view: View, difficulty: Difficulty, m: Memory): string {
  if (m.turn !== view.turn) {
    m.turn = view.turn
    m.runs = {}
    m.reached = {}
    m.success = false
    m.installedAgenda = false
    m.runCard = undefined
    const visible = new Set(view.servers.flatMap((s) => s.root.map((f) => f.uid)))
    m.checked = (m.checked ?? []).filter((uid) => visible.has(uid))
  }
  if (view.side === 'corp' && view.corp.hand.some((t) => !spec(t)?.formats.includes('system_gateway')))
    m.standardCorp = true
  const x = context(view, difficulty, m)
  if (view.side === 'runner' && view.run && /success|access|breach/.test(view.run.phase)) {
    m.success = true
    m.reached ??= {}
    m.reached[view.run.server] = true
    const s = x.server(view.run.server)
    if (s && remote(s)) {
      m.checked = [...new Set([...(m.checked ?? []), ...s.root.map((f) => f.uid)])]
    }
  }
  const selected = rank(x)
  if (!selected) throw Error('No legal decision for this seat')
  const a = selected.action
  if (view.side === 'runner' && !view.run) {
    const id = x.faces.get(a.card ?? '')?.id ?? a.id
    if (['run', 'play', 'ability'].includes(a.kind)) m.runCard = id
    const target =
      a.server ??
      (id === 'conduit' && a.kind === 'ability'
        ? 'rd'
        : id === 'tailgate' && a.kind === 'play'
        ? 'hq'
        : a.label)
    const server = x.server(target)
    if (server && ['run', 'choice', 'ability', 'play'].includes(a.kind)) {
      m.runs ??= {}
      m.runs[server.id] = (m.runs[server.id] ?? 0) + 1
    }
  }
  if (a.kind === 'play' && cards[a.id ?? '']?.type === 'agenda') m.installedAgenda = true
  if (a.kind === 'score') m.success = true
  return a.key
}
