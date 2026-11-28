import { corpTraits } from '../traits.ts'
import { cards } from '../../catalog.ts'
import type { Server, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { bank, counters, has, isAgenda, remote, spec, threat } from '../shared.ts'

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
export function suitable(x: Context, id: string, s: Server) {
  if (fixed[id]) return fixed[id] === s.id
  if (id === 'red_team') return !remote(s) && !x.m.runs?.[s.id]
  if (id === 'hannah_wheels_pilintra') return remote(s)
  if (id === 's_dobrado') return !remote(s)
  if (id === 'jailbreak' || id === 'take_a_dive') return s.id === 'hq' || s.id === 'rd'
  if (id === 'bravado' || id === 'kompromat') return s.ice.length > 0
  return true
}

export function centralBonus(x: Context, s: Server, via: string) {
  const { v, m } = x,
    rig = v.rig
  const redirect =
    via === 'maintenance_access' || (via === 'baker' && bank(v, 'mantle') + bank(v, 'trickster_taka') > 0)
  if (s.id === 'archives' && !redirect && via !== 'eru_ayase_pessoa') {
    const unseen = v.corp.discard.filter((f) => !f.id).length
    return unseen ? Math.min(unseen, 4) * 0.55 + (x.runnerStyle().sabotage ? 0.9 : 0) : 0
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
  if (has(rig, 'rotary') && x.runnerStyle().tags) access++
  access += Math.min(
    2,
    counters(
      rig.find((t) => t.id === 'the_twinning'),
      'power',
    ),
  )
  let bonus = access * 1.5 + (s.marked ? 0.45 : 0)
  if (redirect) bonus += via === 'baker' ? 3.9 : 2.8
  if (s.id === 'rd' && x.runnerStyle().rd) bonus += 0.45
  if (!m.success && !x.easy && v.runner.identity.id === 'hoshiko_shiro_untold_protagonist')
    bonus += v.runner.clicks === 1 ? 4.5 : 2.2
  if (!m.success && x.hard && v.runner.hand.length >= 3 && v.runner.clicks <= 2) bonus += 1.35
  if (!m.success && !x.easy) bonus += has(rig, 'dreamnet') ? 1.2 : has(rig, 'leech') ? 0.5 : 0
  return bonus
}
export function runBonus(x: Context, s: Server, id: string) {
  const { v, m } = x,
    r = v.runner
  if (
    x.runnerStyle().deepDive &&
    !remote(s) &&
    !m.reached?.[s.id] &&
    (has(r.hand, 'deep_dive') || has(r.hand, 'chain_reaction'))
  ) {
    const needed = ['rd', 'hq', 'archives'].filter((k) => !m.reached?.[k]).length
    if (r.clicks > needed) return s.id === 'archives' ? 7 : 4
  }
  switch (id) {
    case 'transfer_of_wealth':
      return Math.min(v.corp.credits, 3) * 1.85 + (x.runnerStyle().tags ? 1 : r.clicks <= 1 ? -2.8 : -1.0)
    case 'clean_getaway':
      return 4.6
    case 'raindrops_cut_stone':
      return 2.9
    case 'finality':
      return r.hand.length < 3 ? -12 : 4.5
    case 'bahia_bands':
      return 3.5
    case 'eye_for_an_eye':
      return x.runnerStyle().tags ? 2.8 : 0.8
    case 'joy_ride':
      return r.hand.length <= 4 ? 4 : 1.8
    case 'illumination':
      return Math.min(3, r.hand.filter((f) => spec(f)?.type !== 'event').length) * 2
    case 'stargate':
      return v.corp.deck > 2 ? 2.3 : 0
    case 'chastushka':
      return x.runnerStyle().sabotage ? 3 : 0
    case 'privileged_access':
      return (x.runnerStyle().tags ? 2 : 0) + (r.discard.some((f) => spec(f)?.type === 'resource') ? 4 : 0)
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
  if (q.type === 'asset') {
    if (corpTraits.priorityAssets.has(id)) return 8
    if (corpTraits.swarmAssets.has(id) || corpTraits.utilityAssets.has(id)) return 5.7
    return 3
  }
  if (q.type === 'upgrade') return corpTraits.priorityUpgrades.has(id) ? 7 : 3
  return 0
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

export function runFunding(v: View, s: Server, id: string) {
  let total = id === 'overclock' ? 5 : id === 'trick_shot' || id === 'aircheck' ? 4 : 0
  if (id === 'debbie_downtown_moreira') total += bank(v, id)
  total += v.corp.badPub ?? 0
  for (const t of v.rig)
    if (
      t.id === 'penumbral_toolkit' ||
      t.id === 'trickster_taka' ||
      t.id === 'mantle' ||
      (t.id === 'cezve' && !remote(s))
    )
      total += counters(t, 'credit')
  return total
}
