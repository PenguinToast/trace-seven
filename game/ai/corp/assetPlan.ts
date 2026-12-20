import { cardHints } from '../../registry.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, has, isAgenda, left, plan, type Plan, skip, spec, stealValue } from '../shared.ts'
import { spendsLastTurns } from './drawCount.ts'
import { findScoringLine, defaultServer } from './scoring.ts'
import { acceleration, damage, economy } from './tactics.ts'

const construction = 'mumbad_construction_co'
const hall = 'mumbad_city_hall'
const camp = 'executive_boot_camp'
const museum = 'museum_of_history'
const search = 'Retrieve the card most useful for your next score.'
const open = new Set(['commercial_bankers_group', 'bio_ethics_association', 'clone_suffrage_movement', 'sensie_actors_union'])
const anchors = [hall, construction, 'estelle_moon', 'turtlebacks', 'hostile_infrastructure',
  'public_support', 'commercial_bankers_group', 'urban_renewal']
const active = (x: Context, id: string) => x.roots.some(t => t.id === id && t.rezzed && !t.suppressed)

// Share the same priorities across installs, searches and recycling. The
// first income source opens the expensive rezzes. With a bank, turn the
// next few installs into simultaneous threats to score or punish trashing.
function investment(x: Context, id: string): number | undefined {
  const c = x.v.corp
  const funded = c.credits >= 9 || active(x, 'mumba_temple')
  const copies = x.roots.filter(t => t.id === id).length
  if (copies && cards[id]?.unique) return -1
  switch (id) {
    case 'commercial_bankers_group': return c.credits < 12 && !copies ? 10 : 5
    case 'mumba_temple': return !copies ? 9 : c.credits < 6 ? 6 : 2
    case 'turtlebacks': return !copies && c.deck >= 12 ? 8 : 3
    case 'estelle_moon': return c.deck >= 8 ? 10 : 3
    case 'hostile_infrastructure': return funded ? 11 : 5
    case 'public_support': return 10
    case 'urban_renewal': return 10 + Math.min(2, copies)
    case construction: {
      const ready = c.hand.some(f => spec(f).subtypes.includes('public'))
      return ready && funded ? 11 : !copies && funded ? 8 : 4
    }
    case hall: return copies ? 1 : 8
    case museum: return c.deck < 8 || c.discard.some(isAgenda) ? 11 : 6
    case 'jeeves_model_bioroids': return 8
    case 'mumbad_virtual_tour': return 5
    case camp: return copies ? 3 : 8
    case 'sensie_actors_union': return c.deck > 9 ? 8 : -1
  }
}

// City Hall installs directly. Don't keep spending clicks to search
// after the useful Alliance targets have all left R&D.
function tutorValue(x: Context, source: string, id: string) {
  const c = cards[id]
  if (!c || (source === hall ? !c.subtypes.includes('alliance') : c.type !== 'asset')) return -1
  if (has(x.v.corp.hand, id) || id === source) return 0
  return investment(x, id) ?? 3
}

// With open centrals, waiting for protection only gives the Runner
// more free accesses. Race with short agendas and funded ambushes.
function iceless(x: Context, a: Action, f?: Face) {
  const { v } = x, { corp: c, runner: r, decklist: list } = v
  if (a.kind === 'keep' || a.kind === 'mulligan') {
    const agendas = c.hand.filter(isAgenda)
    const opening = agendas.some(f => left(f) <= 2) || c.hand.some(f =>
      ['snare', 'shi_kyu', 'news_team', 'hedge_fund', 'server_diagnostics', 'mushin_no_shin'].includes(f.id!))
    const keep = opening && agendas.length < 3
    return plan((a.kind === 'keep') === keep ? 8 : 0, 'Keep agendas out of vulnerable servers and Archives.')
  }
  if (v.focus?.id === 'profiteering' && typeof a.mode === 'number')
    return plan(1 + a.mode, economy)
  if (a.kind === 'play' && f?.id === 'server_diagnostics' && a.server === 'new')
    return plan(12, economy)
  if (a.kind === 'play' && a.server && ['snare', 'shock', 'shi_kyu', 'news_team'].includes(f?.id ?? ''))
    return skip
  if (v.phase !== 'action' || v.active !== 'corp') return
  if (x.roots.some(isAgenda)) return
  if (list?.trick_of_light && (f?.id === 'project_junebug' || f?.id === 'cerebral_overwriter') &&
      !x.roots.some(t => counters(t) >= 2)) {
    if (a.kind === 'advance' && c.credits >= 4) return plan(10, acceleration)
    if (a.kind === 'play' && a.server === 'new' && c.clicks >= 3 && c.credits >= 5)
      return plan(9, acceleration)
  }
  const trace = list?.punitive_counterstrike || list?.sea_source || list?.midseason_replacements
  if (a.kind === 'draw' && c.credits >= (trace ? 12 : 6) && c.deck > 6 &&
      c.hand.length < c.handSize && !spendsLastTurns(x, 1))
    return plan(5, 'Refill HQ to find defenses and make agendas harder to steal.')
  if (a.kind !== 'play' || a.server !== 'new' || !f?.id || !isAgenda(f) ||
      r.points + stealValue(f.id) >= r.goal || c.credits < left(f) || left(f) > 3 ||
      findScoringLine(x, defaultServer, f, true)) return
  if (f.id === 'profiteering' || f.id === 'house_of_knives' ||
      f.id === 'philotic_entanglement' && r.scored.length >= 2)
    return plan(11, 'Keep the remote funded and finish this agenda on your next turn.')
}

export function assetPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, c = v.corp
  if (x.easy || a.trigger || f?.selected) return
  if (v.decklist && x.m.corpStyle?.ice === 0) {
    const tactic = iceless(x, a, f)
    if (tactic) return tactic
  }
  const source = v.focus?.id
  // With empty R&D the Museum chooses the mandatory draw. Accumulate
  // two hits, then take the tag operation on the turn we can fire both.
  // Don't keep recycling a trashed asset while the kill is in Archives.
  if (!c.deck && v.decklist?.sea_source && (v.decklist.scorched_earth ?? 0) >= 2 &&
      (source === museum || a.discardCount && active(x, museum))) {
    const hits = c.hand.filter(t => t.id === 'scorched_earth').length
    if (a.discardCount && f?.id === 'scorched_earth' && hits <= 2) return skip
    if (source === museum && a.kind === 'select' &&
        (f?.id === 'scorched_earth' && hits < 2 || f?.id === 'sea_source' && hits >= 2 && !has(c.hand, f.id)))
      return plan(18, damage)
  }
  if (a.kind === 'select' && source === construction && f)
    return isAgenda(f) && left(f) > 0 ? plan(22 - left(f), acceleration) : skip
  const install = a.server && (a.kind === 'play' ? f : a.pickPurpose === 'install' ? v.focus : undefined)
  const s = a.server ? x.server(a.server) : undefined
  // All four political assets lose their payout behind even one ice.
  if (install && s && (open.has(install.id!) && s.ice.length ||
      spec(install)?.type === 'ice' && s.root.some(t => open.has(t.id!)))) return skip
  if (!cardHints[c.identity.id!]?.remoteAccessCost && !(x.m.corpStyle?.swarm && anchors.some(id => v.decklist?.[id]))) return
  if (install && spec(install)?.type === 'asset' && !x.roots.some(isAgenda)) {
    const id = install.id!
    const value = investment(x, id)
    if (value !== undefined) {
      if (a.server !== 'new' || value <= 0) return skip
      const reason = id === 'public_support' || id === construction ? acceleration :
        id === 'hostile_infrastructure' || id === 'urban_renewal' ? damage : economy
      return plan(value, reason)
    }
  }
  if (!f?.id) return
  const id = f.id
  // A public agenda cannot be concealed among facedown assets. Wait
  // for counters instead of exposing it across the Runner turn.
  if (a.kind === 'play' && !s?.ice.length && spec(f).subtypes.includes('public') && has(x.roots, construction) &&
      c.deck > 3 && !findScoringLine(x, s ?? defaultServer, f, true)) return skip
  if (a.kind === 'rez' && !x.roots.some(isAgenda)) {
    if (id === 'mumba_temple') return plan(18, economy)
    if ((id === 'turtlebacks' || id === 'estelle_moon') && v.active === 'corp' && c.clicks)
      return plan(16, economy)
    if (id === 'hostile_infrastructure' && v.active === 'runner' && v.run)
      return plan(11, damage)
    if (id === 'sensie_actors_union' && (c.deck <= 3 || spendsLastTurns(x, 3))) return skip
  }
  if (a.kind === 'ability' && (id === hall || id === camp)) {
    if (v.phase !== 'action' || v.active !== 'corp' || !c.clicks || x.roots.some(isAgenda) ||
        c.deck <= 1 || spendsLastTurns(x, 1)) return skip
    const pool = remainingDeck(v)
    if (!pool) return
    let best = 0
    for (const [name, n] of Object.entries(pool)) if (n) best = Math.max(best, tutorValue(x, id, name))
    return best > 0 ? plan(best, search) : skip
  }
  if (a.kind !== 'select' || a.server) return
  if (source === museum)
    return plan(isAgenda(f) ? 20 : investment(x, id) ?? 2, search)
  if (source === camp && x.roots.includes(f))
    return plan(id === 'mumba_temple' || open.has(id) || id === 'public_support' ? 10 : 2, economy)
  if (source === hall || source === camp)
    return plan(tutorValue(x, source, id), search)
  if (source === 'interns' || source === 'team_sponsorship') {
    const value = investment(x, id)
    if (value !== undefined) return plan(value + Number(c.discard.includes(f)), search)
  }
}
