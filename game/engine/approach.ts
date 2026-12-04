import { registry, type BreachPreview, type Game, type Piece, type Site } from './api.ts'
import { def } from './pieces.ts'
import { central } from './state.ts'

// The last rez window precedes redirects, success and breach replacements.
// Model possible destinations from public information, without performing a
// speculative choice, inspecting a central, or advancing any triggers.
export function approachServers(g: Game): string[] {
  const r = g.run
  if (!r) return []
  return (r.source && def(r.source).approachTargets?.(g, r.source)) ?? [r.server]
}

// The printed threat still guards undo even if its effect was suppressed.
// Only effective definitions determine the actual destinations below.
export function hasCentralReplacement(g: Game) {
  const source = g.run?.source
  return !!source && !!registry[source.id].breachPreview?.revealsPile
}

export type Route = {
  approach: string
  success: boolean
  breach?: string
  single?: BreachPreview['single']
  followUp?: 'hq' | 'rd'
}

export function routes(g: Game): Route[] {
  const r = g.run
  if (!r) return []
  return approachServers(g).map(approach => {
    // Check the attacked server after the redirect.
    const blocked = approach === r.server ? g.mod('noSuccess') :
      g.activeCards('corp').some(p => p.server === approach && def(p).mod?.noSuccess)
    const success = !r.flags.noSuccess && !blocked
    const route: Route = { approach, success }
    if (success) for (const p of g.activeCards('runner')) {
      const followUp = def(p).followUpBreach?.(g, approach)
      if (followUp) {
        route.followUp = followUp
        break
      }
    }
    if (r.flags.noBreach) return route
    const replacement = success && r.source && def(r.source).breachPreview
    if (replacement && (!replacement.from || replacement.from === approach)) {
      if (replacement.breach) route.breach = replacement.breach
      if (replacement.single && !r.flags.onlyAccess && replacement.canAccess?.(g) !== false)
        route.single = replacement.single
    } else {
      // An optional replacement can still be declined.
      route.breach = approach
    }
    return route
  })
}

export function breachServers(g: Game): string[] {
  const servers = new Set<string>()
  for (const route of routes(g)) {
    if (route.breach) servers.add(route.breach)
    if (route.followUp) servers.add(route.followUp)
  }
  return [...servers]
}

export function accessRoots(g: Game): Site[] {
  const paths = routes(g)
  return g.servers.filter(s => paths.some(r => r.breach === s.id || r.followUp === s.id ||
    (r.single === 'otherRoot' && r.approach !== s.id)))
}

function possible(g: Game, steal: boolean, includeFollowUp: boolean) {
  const agenda = (p: Piece) => !steal || (!p.faceup && !p.rezzed) || p.card.type === 'agenda'
  return routes(g).some(({ approach, breach, single, followUp }) => {
    // A fresh breach starts after all run restrictions expire.
    if (includeFollowUp && followUp && ((followUp === 'hq' ? g.corp.hand : g.corp.deck).length ||
        (!steal && g.servers.some(s => s.id === followUp && s.root.length)))) return true
    if (steal && g.run!.flags.noSteal) return false
    if (single === 'rd') return true
    if (single === 'otherRoot') return !steal && g.servers.some(s => s.id !== approach && s.root.length)
    if (!breach) return false
    const eligible = (p: Piece) => (!g.run!.flags.onlyAccess || g.run!.flags['only:' + p.uid]) && agenda(p)
    if ((!steal || !central(breach)) && g.servers.find(s => s.id === breach)?.root.some(eligible)) return true
    if (g.run!.flags.onlyAccess) return false
    if (breach === 'archives') return g.corp.discard.some(eligible)
    if (breach === 'hq') return g.corp.hand.length > 0
    return breach === 'rd' && g.corp.deck.length > 0
  })
}

export const mayAccess = (g: Game) => possible(g, false, true)
export const mayAccessDuringRun = (g: Game) => possible(g, false, false)
export const maySteal = (g: Game) => possible(g, true, true)
