import { cards } from '../catalog.ts'
import { goal } from '../story/setup.ts'
import type { Action, Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { classes, openIce, price, runFunding } from './encounters.ts'
import { missionRun } from './mission.ts'
import { features, probability } from './remoteBelief.ts'
import { bank, counters, has, isAgenda, plan, type Plan, remote, skip, spec, threat } from './shared.ts'

const fixed: Record<string, string> = {
  finality: 'rd',
  illumination: 'rd',
  joy_ride: 'rd',
  khusyuk: 'rd',
  trick_shot: 'rd',
  conduit: 'rd',
  stargate: 'rd',
  burner: 'hq',
  transfer_of_wealth: 'hq',
  tailgate: 'hq',
  eye_for_an_eye: 'hq',
  chastushka: 'hq',
  baker: 'archives',
  charm_offensive: 'archives',
  privileged_access: 'archives',
  maintenance_access: 'archives',
  eru_ayase_pessoa: 'archives',
}
export const runTarget = (id: string) => fixed[id]
function suitable(x: Context, id: string, s: Server) {
  if (fixed[id]) return fixed[id] === s.id
  if (id === 'red_team') return !remote(s) && !x.m.runs?.[s.id]
  if (id === 'hannah_wheels_pilintra') return remote(s)
  if (id === 's_dobrado') return !remote(s)
  if (id === 'jailbreak' || id === 'take_a_dive') return s.id === 'hq' || s.id === 'rd'
  if (id === 'bravado' || id === 'kompromat') return s.ice.length > 0
  return true
}

function centralBonus(x: Context, s: Server, via: string) {
  const { v, m } = x,
    rig = v.rig
  const redirect =
    via === 'maintenance_access' || (via === 'baker' && bank(v, 'mantle') + bank(v, 'trickster_taka') > 0)
  if (s.id === 'archives' && !redirect && via !== 'eru_ayase_pessoa') {
    const unseen = v.corp.discard.filter((f) => !f.id).length
    return unseen ? Math.min(unseen, 4) * 0.55 + (x.style.sabotage ? 0.9 : 0) : 0
  }
  if (remote(s)) return 0
  let access = 0
  if (
    has(rig, 'manuel_lattes_de_moura') &&
    (v.runner.tags || ['transfer_of_wealth', 'eye_for_an_eye', 'eru_ayase_pessoa'].includes(via))
  )
    access++
  if (has(rig, 'mu_safecracker') && bank(v, 'mantle') >= (s.id === 'rd' ? 2 : 1)) access++
  if (
    s.id === 'rd' &&
    counters(
      rig.find((t) => t.id === 'devadatta_drone'),
      'power',
    )
  )
    access++
  if (v.runner.identity.id === 'mercury_chrome_libertador' && !m.success && !s.ice.length) access++
  if (redirect && has(rig, 'docklands_pass')) access++
  if (has(rig, 'rotary') && x.style.tags) access++
  access += Math.min(
    2,
    counters(
      rig.find((t) => t.id === 'the_twinning'),
      'power',
    ),
  )
  let bonus = access * 1.5 + (s.marked ? 0.45 : 0)
  if (redirect) bonus += via === 'baker' ? 3.9 : 2.8
  if (s.id === 'rd' && x.style.rd) bonus += 0.45
  if (!m.success && !x.easy && v.runner.identity.id === 'hoshiko_shiro_untold_protagonist')
    bonus += v.runner.clicks === 1 ? 4.5 : 2.2
  if (!m.success && x.hard && v.runner.hand.length >= 3 && v.runner.clicks <= 2) bonus += 1.35
  if (!m.success && !x.easy) bonus += has(rig, 'dreamnet') ? 1.2 : has(rig, 'leech') ? 0.5 : 0
  return bonus
}
function runBonus(x: Context, s: Server, id: string) {
  const { v, m } = x,
    r = v.runner
  if (
    x.style.deepDive &&
    !remote(s) &&
    !m.reached?.[s.id] &&
    (has(r.hand, 'deep_dive') || has(r.hand, 'chain_reaction'))
  ) {
    const needed = ['rd', 'hq', 'archives'].filter((k) => !m.reached?.[k]).length
    if (r.clicks > needed) return s.id === 'archives' ? 7 : 4
  }
  switch (id) {
    case 'transfer_of_wealth':
      return Math.min(v.corp.credits, 3) * 1.85 + (x.style.tags ? 1 : r.clicks <= 1 ? -2.8 : -1.0)
    case 'clean_getaway':
      return 4.6
    case 'raindrops_cut_stone':
      return 2.9
    case 'finality':
      return r.hand.length < 3 ? -12 : 4.5
    case 'bahia_bands':
      return 3.5
    case 'eye_for_an_eye':
      return x.style.tags ? 2.8 : 0.8
    case 'joy_ride':
      return r.hand.length <= 4 ? 4 : 1.8
    case 'illumination':
      return Math.min(3, r.hand.filter((f) => spec(f)?.type !== 'event').length) * 2
    case 'stargate':
      return v.corp.deck > 2 ? 2.3 : 0
    case 'chastushka':
      return x.style.sabotage ? 3 : 0
    case 'privileged_access':
      return (x.style.tags ? 2 : 0) + (r.discard.some((f) => spec(f)?.type === 'resource') ? 4 : 0)
    case 'eru_ayase_pessoa':
      return (threat(v) >= 3 ? 5.4 : 4) + (m.reached?.rd ? -3 : 0)
    case 'hannah_wheels_pilintra':
      return 2.2
    case 'debbie_downtown_moreira':
      return bank(v, id) ? 0.35 : 0
    case 'window_of_opportunity':
      return 2.2
    case 'beta_build':
      return 2.1
    case 'trick_shot':
      return 3.5
    case 'into_the_depths':
      return s.ice.length * 1.5
    case 'pinhole_threading':
      return -5 // Pinhole cannot steal the accessed agenda.
    default:
      return cards[id]?.subtypes.includes('run') && has(v.rig, 'swift') && !m.success ? 1 : 0
  }
}

export function valuable(id: string) {
  const q = cards[id]
  if (!q) return 0
  const text = q.text.toLowerCase()
  if (q.type === 'asset') {
    if (/damage|cannot|may install|advance|click/.test(text)) return 8
    if (/credit|draw|shuffle/.test(text)) return 5.7
  }
  if (q.type === 'upgrade' && /end the run|additional cost|cannot|damage|advanc/.test(text)) return 7
  return q.type === 'asset' || q.type === 'upgrade' ? 3 : 0
}

// An installed Cipher can flatline even if the Corp has no credits.
// Reserve cards through the last ice, using only public evidence. A
// revealed agenda shares its root only with upgrades, never this asset.
export function ambushBuffer(x: Context, s?: Server) {
  if (!s || !remote(s)) return 0
  const known = s.root.find((f) => f.id === 'urtica_cipher')
  if (known) return 2 + counters(known)
  if (spec(x.v.corp.identity)?.faction !== 'jinteki' && !has(x.v.corp.discard, 'urtica_cipher')) return 0
  if (s.root.some((f) => isAgenda(f) || spec(f)?.type === 'asset' || x.m.agendas?.includes(f.uid))) return 0
  // With an empty stack there may never be a safer check. Don't concede
  // match point to an unchecked, advanced card just because it could be bait.
  if (
    !x.v.runner.deck &&
    x.v.corp.points >= x.v.corp.goal - 2 &&
    s.root.some((f) => !f.id && counters(f) > 0 && !x.m.checked?.includes(f.uid))
  )
    return 0
  let damage = 0
  // "Checked" only rules out an agenda. An untrashed ambush fires again.
  for (const f of s.root) if (!f.id) damage = Math.max(damage, 2 + counters(f))
  return damage
}

// Measured Response can punish even an untagged Runner after a successful run.
// Infer the threat from the Corp faction or a public copy, never their decklist.
export function responseRisk(x: Context, grip: number, credits: number) {
  return (
    x.hard && grip < 4 && credits < 8 && threat(x.v) >= 4 &&
    (spec(x.v.corp.identity)?.faction === 'weyland_consortium' || has(x.v.corp.discard, 'measured_response'))
  )
}

// Before making a run, walk known ice outside in with a budget of credits,
// clicks and damage capacity. Unknown ice is a risk term, never looked up.
export function run(x: Context, s: Server, via = ''): Plan {
  const { v, m, hard, easy } = x
  const { runner: r, corp: c } = v
  const mission = v.mission && missionRun(x, s, via)
  const event = cards[via]?.subtypes.includes('run')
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
    if (!mission && (s.id === 'rd' ? !c.deck : !c.hand.length)) return skip
    reward = (hard ? 3.65 : 4.3) + (s.id === 'rd' ? 0.25 : 0)
    if (s.id === 'hq' && has(v.rig, 'docklands_pass') && !repeat) reward += 1.8
    if (extra) reward += (hard ? 1.45 : 1.9) * Math.min(3, extra)
    if (via === 'conduit') reward += 0.8
    if (repeat) {
      // Conduit adds one fresh card each time. Ordinary R&D runs repeat the same card.
      if (!mission && s.id === 'rd' && !extra && !['trick_shot', 'finality', 'stargate'].includes(via))
        return skip
      reward = s.id === 'rd' ? 4.2 : reward - count * (hard ? 2.7 : 2.3)
    }
    if (first && r.identity.id === 'zahya_sadeghi_versatile_smuggler') reward += 0.75
    reason =
      s.id === 'rd'
        ? 'Get to R&D before the Corp draws its next agenda.'
        : 'HQ can hold agendas the Corp cannot safely install.'
    if (extra) reason = 'Several accesses in one breach improve your chance of finding an agenda.'
  } else if (s.id === 'archives') {
    if (repeat && !mission) return skip
    reward = ['maintenance_access', 'privileged_access', 'eru_ayase_pessoa'].includes(via)
      ? 0.4
      : c.discard.some(isAgenda)
        ? 18
        : c.discard.some((f) => !f.id)
          ? 3.4
          : 0.4
    reason = 'A single successful breach lets you check every card in Archives.'
  } else {
    if (repeat && !mission) return skip
    if (s.root.some((f) => isAgenda(f) || m.agendas?.includes(f.uid))) reward = 20
    else if (unknown.length) {
      const placed = Math.max(...unknown.map((f) => counters(f)))
      reward = (easy ? 4 : hard ? 9.5 : 8.8) + (placed ? (hard ? 5 : 3) : 0)
      const weight = m.beliefWeight ?? 12
      if (hard && weight) {
        if (!x.estimates.has(s.id)) x.estimates.set(s.id, probability(features(v, s, m.seen)))
        // A strong read never removes the danger of a lethal ambush.
        const premium = weight * (x.estimates.get(s.id)! - 0.55)
        reward += grip < 2 + placed ? Math.min(0, premium) : premium
      }
      if (!easy && grip < 2 + placed && r.deck > 0 && 2 + placed <= r.handSize + 2) risk += hard ? 15 : 11
    } else if (
      s.root.some((f) => ['nico_campaign', 'regolith_mining_license', 'clearinghouse'].includes(f.id ?? ''))
    ) {
      reward = r.credits >= 3 && hard ? 4.8 : 1.5
    } else {
      const value = Math.max(0, ...s.root.map((f) => valuable(f.id || '')))
      if (!value && !mission) return skip
      reward = value * (x.style.trash ? 0.95 : 0.75)
      if (r.credits < 3 && !has(v.rig, 'gourmand')) reward -= 2
    }
    reason = unknown.length
      ? 'Check this remote before the Corp can score. A facedown card could also be an ambush.'
      : 'Breach the remote to take its agenda or cut off the Corp’s income.'
  }
  if (mission && mission.score >= reward) {
    reward = mission.score + (extra ? 0.45 : 0)
    reason = mission.reason
  }
  if (v.mission?.id === 'photo' && v.mission.progress[0] < goal.photo && via === 'chastushka') {
    reward += 4
    reason = 'Use sabotage to put more cards in Archives.'
  }
  if (easy && !first) reward -= 3
  if (via === 'red_team') reward += 2.9
  if (via === 'bravado') reward += 5
  reward += runBonus(x, s, via)
  if (!repeat) reward += centralBonus(x, s, via)
  const funding = runFunding(v, s, via)
  const entry =
    event && !v.prompt ? Math.max(0, (cards[via].cost ?? 0) - (via === 'tailgate' ? s.ice.length : 0)) : 0
  const budget = r.credits + funding - entry
  let cost = 0,
    clicks = r.clicks - (v.prompt ? 0 : 1),
    damage = 0
  for (let i = s.ice.length - 1; i >= 0; i--) {
    const ice = s.ice[i]
    if (via === 's_dobrado' && s.ice.length - i <= (Math.max(r.points, c.points) >= 4 ? 2 : 1)) continue
    if (!ice.rezzed) {
      const available = c.credits - (via === 'tread_lightly' ? 3 : 0)
      if (available > 0) {
        if (hard) {
          if (grip - damage < 2 && r.deck && spec(c.identity)?.faction === 'jinteki') risk += 6
          const missing = has(v.rig, 'mayfly') ? 0 : Math.max(0, 3 - x.breakers.length)
          risk += 0.25 + missing * (remote(s) ? 0.9 : 0.36)
          if (budget - cost < 4) risk += remote(s) ? 2 : 0.7
        } else risk += x.breakers.length >= 2 ? 0.4 : 0.9
        if (available >= 4 && grip < 2) risk += 3
      }
      if (via === 'tread_lightly' && c.credits > 0) reward += 0.65
      continue
    }
    let passage = price(x, ice, s, via)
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
      if (!easy && v.mission?.id === 'fraud' && v.mission.progress[0] === goal.fraud - 1) return skip
      passage = Math.min(passage, 2)
      risk += 1
    }
    if (!Number.isFinite(passage) || passage > budget - cost) {
      const alternative = openIce(x, ice, s, clicks, budget - cost)
      if (!alternative) return skip
      passage = alternative.cost
      risk += alternative.risk
      clicks -= alternative.clicks
      damage += alternative.damage
    }
    cost += passage
  }
  if (has(s.root, 'manegarm_skunkworks')) {
    if (clicks < 2) cost += 5
    else risk += 1.5
  }
  if (
    v.mission?.id === 'license' &&
    s.ice.some((t) => !t.rezzed || t.id === 'funhouse') &&
    grip < 4 &&
    (clicks < 1 || budget - cost < 2)
  )
    risk += 13
  if (cost > budget || damage > grip) return skip
  // Account for income and draw on success. With clicks left there is
  // usually time to rebuild the grip or take credits after the run.
  const income = via === 'red_team' ? 3 : via === 'clean_getaway' ? 6 : 0
  const spent = entry + Math.max(0, cost - funding)
  if (!clicks && responseRisk(x, grip - damage + Number(via === 'jailbreak'), r.credits - spent + income))
    risk += 5
  if (hard && grip - damage < ambushBuffer(x, s)) return skip
  if (!easy && damage && remote(s) && unknown.length && grip - damage < 2) risk += 6
  // Preserve the bank for contesting a scoring window. Another central
  // access is rarely worth rebuilding several clicks' worth of credits.
  const tax = spent * (hard ? 0.58 : 0.36)
  // Even an empty Archives can pay for the next attack. Compare net
  // income to a basic credit click when no ice threatens the payout.
  if (hard && income && !cost && s.id === 'archives' && !s.ice.length && r.credits < 7 && reward < 5.8 + tax) {
    reward = 5.8 + tax
    reason = 'Earn credits on open Archives to fund your next attack.'
  }
  if (via === 'overclock' && cost === 0 && s.ice.some((f) => !f.rezzed) && x.breakers.length) reward += 0.55
  // Conduit makes a repeat breach reach one card deeper and grows the
  // next turn's threat. Exploit a cheap route before the Corp can purge.
  if (hard && via === 'conduit' && extra < c.deck && cost < (repeat ? 6 : 3)) {
    reward += repeat ? Math.min(3, 6 - cost) : 3 - cost
    reason = 'Run through Conduit to dig deeper into R&D before the Corp can purge.'
  }
  return plan(reward - risk - tax, reason)
}

// Evaluate Tāo's two picks together. On the second pick the first ice is
// absent from the options, so hints and resumed games need no extra memory.
export function taoSwap(x: Context) {
  const { v } = x
  const options = new Map(v.actions.filter((a) => a.kind === 'select' && a.card).map((a) => [a.card, a]))
  if (!options.size) return
  const decline = v.actions.find((a) => a.kind === 'choice' && !a.card)
  const pieces = v.servers.flatMap((server) => {
    const priority =
      server.id === 'rd'
        ? has(v.rig, 'conduit')
          ? 4
          : 2
        : server.id === 'hq'
        ? has(v.rig, 'docklands_pass')
          ? 3
          : 1.8
        : remote(server)
        ? server.root.some((f) => counters(f) > 0)
          ? 3
          : 1
        : 0
    return server.ice.map((ice) => ({
      action: options.get(ice.uid),
      server,
      priority,
      cost: !ice.id ? 4 : Math.min(9, price(x, ice, server)),
    }))
  })
  const pinned = pieces.filter((p) => !p.action)
  if (!decline && pinned.length !== 1) return
  let best = decline && { action: decline, ...plan(0, 'Keep the current routes open.') }
  for (const a of pieces) {
    if (!a.action) continue
    for (const b of decline ? pieces : pinned) {
      if (a.server === b.server || (decline && !b.action)) continue
      const score = (a.cost - b.cost) * (a.priority - b.priority)
      const target = a.priority > b.priority ? a.server : b.server
      if (!best || score > best.score)
        best = { action: a.action, ...plan(score, 'Move costly ice away from ' + target.label + '.') }
    }
  }
  return best
}

export function bestRun(x: Context, id: string) {
  return x.v.servers
    .filter((s) => suitable(x, id, s))
    .reduce((best, s) => {
      const proposal = run(x, s, id)
      return proposal.score > best.score ? proposal : best
    }, skip)
}

// Look ahead at short, affordable lines on the public board. Unknown draws
// count toward surviving damage but are never assumed to be a specific card.
// The next decision always re-plans from the actual observation.
export function prepareRemote(x: Context, best: { action: Action; score: number; reason: string }) {
  const { v } = x
  const targets = v.servers.filter(
    (s) =>
      (remote(s) && s.root.some((c) => isAgenda(c) || (!c.id && !x.m.checked?.includes(c.uid)))) ||
      (v.mission && missionRun(x, s)),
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
    if (classes[f.id] && !has(v.rig, f.id)) steps.push({ a, use: f, install: f, income: -(spec(f).cost ?? 0) })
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
              reason:
                v.mission && !remote(s)
                  ? 'Prepare to breach ' + s.label + ' for this objective.'
                  : step.draw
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
