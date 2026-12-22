import type { Decision, Option, Piece, Run } from './api.ts'
import type { Match } from './match.ts'
import { windowAbilities } from './actions.ts'
import { offerKey } from './choices.ts'
import { priorityStop } from './priority.ts'
import { noteIceRez } from './rez.ts'
import { bag } from './state.ts'

// Quote only a paid window the player would actually see. The preview
// shares read-only card data with the match. Never run effects on it.
function preview(g: Match, run: Run, changes: Partial<Match> = {}): Match {
  return Object.assign(Object.create(g), changes, { run })
}

// Movement and the paid window after the jack-out decision use different
// positions. Never forecast past a trigger that can change the approached ice.
export function nextApproach(g: Match, position: number) {
  const r = g.run!
  const ice = g.servers.find(s => s.id === r.server)?.ice[position - 1]
  if (position && !ice) return
  const next = preview(g, {
    ...r, position, ice, subs: [], pastIce: undefined, phase: ice ? 'approach-ice' : 'approach-server',
    ...(ice && { boosts: bag(), flags: { ...r.flags, lastFullyBroken: 0, bypass: 0, noEtr: 0 } }),
  })
  if (!ice || !next.observes('approachIce', ice)) return next
}

export function beforeApproach(g: Match, position: number) {
  return preview(g, { ...g.run!, position, ice: undefined, subs: [], pastIce: undefined, phase: 'movement' })
}

function afterRez(g: Match, r: Run, ice: Piece, option: Option) {
  const d = g.abilitiesOf(ice), cost = option.creditCost
  if (ice.card.unique || d.rez || d.payRez || d.additionalRezCost || d.rezMarkPrefix || d.recurring || g.heistEffects ||
      cost == null || cost > g.corp.credits || (cost && g.money('corp', 'rez', ice) !== g.corp.credits)) return
  const up = ice.snapshot()
  up.rezzed = true
  // Subtype and strength modifiers compare hosts by reference, including
  // GameDragon Pro on a breaker that is itself hosted on the ice.
  const copies = new Map<Piece, Piece>([[ice, up]])
  function rehost(p: Piece): Piece {
    const known = copies.get(p)
    if (known) return known
    if (!p.host) return p
    const host = rehost(p.host)
    if (host === p.host) return p
    const copy = p.snapshot({ host })
    copies.set(p, copy)
    return copy
  }
  const next = preview(g, { ...r, ice: up }, {
    servers: g.servers.map(s => s.id === r.server ? { ...s, ice: s.ice.map(p => p === ice ? up : p) } : s),
    rig: g.rig.map(rehost),
    corp: { ...g.corp, credits: g.corp.credits - cost },
    flags: { ...g.flags },
  })
  noteIceRez(next)
  if (!next.observes('rez', up)) return next
}

// The Corp can have an inward window before the quoted Runner approach.
// Never carry a Runner pass through a rez or into an encounter.
export function approachPass(g: Match, d: Decision) {
  const r = g.run
  if (!r || r.ended || r.flags.redirected || r.flags.forcedDepth || r.flags.offRun) return
  const side = d.side
  let option: Option | undefined, next: Match | undefined, ice: Piece | undefined
  if (side === 'runner') {
    if (d.phase !== 'movement' || d.window || !d.options.some(a => a.kind === 'jack-out')) return
    option = d.options.find(a => a.kind === 'continue')
    next = nextApproach(g, Math.max(0, r.position - 1))
    ice = next?.run?.ice
  } else {
    if (d.window !== 'approach-ice' || !r.ice || r.ice.rezzed) return
    ice = r.ice
    option = d.options.find(a => a.kind === 'rez' && a.card === r.ice?.uid)
    if (option) next = afterRez(g, r, ice, option)
  }
  if (!option || !next) return
  const window: 'approach-ice' | 'approach-server' = ice ? 'approach-ice' : 'approach-server'
  const options = windowAbilities(next, side, window)
  if (!priorityStop(next, side, 'smart', window, options, false)) return
  const expected = offerKey(next.run, { side, phase: window, window, options }, g.legacyChoices)
  return {
    option, window, expected,
    matches: (actual: Decision) => g.run === r && r.ice === ice && offerKey(r, actual, g.legacyChoices) === expected,
  }
}
