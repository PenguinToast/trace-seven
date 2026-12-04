import type { Game, Piece, Site } from './api.ts'
import { def, printed } from './pieces.ts'
import { central } from './state.ts'

// The last rez window precedes redirects, success and breach replacements.
// Model possible destinations from public information, without performing a
// speculative choice, inspecting a central, or advancing any triggers.
export function approachServers(g: Game): string[] {
  const r = g.run
  if (!r) return []
  const p = r.source
  if (r.server === 'archives' && p && def(p).on?.beforeApproach) {
    if (p.id === 'maintenance_access') return ['hq']
    if (p.id === 'baker' && g.money('runner', 'stealth', p)) return ['archives', 'hq', 'rd']
  }
  return [r.server]
}

export type Route = {
  approach: string
  success: boolean
  breach?: string
  single?: 'pinhole' | 'khusyuk'
  followUpHQ?: boolean
}

export function routes(g: Game): Route[] {
  const r = g.run
  if (!r) return []
  return approachServers(g).map(approach => {
    // Flagship checks the attacked server after the redirect.
    const blocked = approach === r.server ? g.mod('noSuccess') :
      g.activeCards('corp').some(p => p.server === approach && def(p).mod?.noSuccess)
    const success = !r.flags.noSuccess && !blocked
    const source = success && r.source && def(r.source).on?.replaceBreach ? r.source.id : undefined
    const route: Route = { approach, success }
    if (success && !g.flags.markSuccess && g.flags['mark:' + approach] && approach !== 'hq')
      route.followUpHQ = g.activeCards('runner').some(p => p.id === 'virtuoso' && def(p).on?.success)
    if (r.flags.noBreach) return route
    if (source === 'pinhole_threading') {
      if (!r.flags.onlyAccess) route.single = 'pinhole'
    } else if (approach === 'rd' && source === 'khusyuk') {
      if (!r.flags.onlyAccess && g.corp.deck.length && g.rig.some(p => (printed(p)?.cost ?? 0) > 0))
        route.single = 'khusyuk'
    } else if ((approach === 'archives' && source === 'eru_ayase_pessoa') ||
               (approach === 'hq' && source === 'beatriz_friere_gonzalez')) {
      route.breach = 'rd'
    } else if (!(approach === 'hq' && (source === 'chastushka' || source === 'burner') ||
                 approach === 'archives' && source === 'privileged_access' ||
                 approach === 'rd' && source === 'stargate')) {
      // Optional replacements such as Cataloguer can still be declined.
      route.breach = approach
    }
    return route
  })
}

export function breachServers(g: Game): string[] {
  const servers = new Set<string>()
  for (const route of routes(g)) {
    if (route.breach) servers.add(route.breach)
    if (route.followUpHQ) servers.add('hq')
  }
  return [...servers]
}

export function accessRoots(g: Game): Site[] {
  const paths = routes(g)
  return g.servers.filter(s => paths.some(r => r.breach === s.id || (r.followUpHQ && s.id === 'hq') ||
    (r.single === 'pinhole' && r.approach !== s.id)))
}

function possible(g: Game, steal: boolean, includeFollowUp: boolean) {
  const agenda = (p: Piece) => !steal || (!p.faceup && !p.rezzed) || p.card.type === 'agenda'
  return routes(g).some(({ approach, breach, single, followUpHQ }) => {
    // Virtuoso starts a fresh breach after all run restrictions expire.
    if (includeFollowUp && followUpHQ &&
        (g.corp.hand.length || (!steal && g.servers.some(s => s.id === 'hq' && s.root.length)))) return true
    if (steal && g.run!.flags.noSteal) return false
    if (single === 'khusyuk') return true
    if (single === 'pinhole') return !steal && g.servers.some(s => s.id !== approach && s.root.length)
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
