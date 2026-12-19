import { catalogKey, formatMessage } from '../engine/messageFormat.ts'
import { theftTarget } from './contacts.ts'
import type { Central, Heist, Site } from './model.ts'
import type { CorpKey } from './plans.ts'

// Every guard is drawn from the same ice as the Corp deck.
export const commonIce = {
  jinteki: { barrier: 'palisade', 'code gate': 'n_pot', sentry: 'karuna' },
  nbn: { barrier: 'gold_farmer', 'code gate': 'n_pot', sentry: 'vasilisa' },
  weyland: { barrier: 'maskirovka', 'code gate': 'descent', sentry: 'flywheel' },
  hb: { barrier: 'ablative_barrier', 'code gate': 'scatter_field', sentry: 'drafter' },
} satisfies Record<CorpKey, Record<'barrier' | 'code gate' | 'sentry', string>>

export function guardedPrize(site?: Site) {
  return !!site && site.job !== 'evidence' && theftTarget(site.contract) === 'remote1'
}

// Only the previous edition published a fixed, already-rezzed guard.
export function raidGuard(h: Heist, site?: Site) {
  if (h.edition !== 12 || !site || !guardedPrize(site)) return
  const type = site.job === 'lab' ? 'barrier' : 'code gate'
  return { type, id: h.corp && commonIce[h.corp][type] } as const
}

export function theftGuard(h: Heist, lane: Central) {
  // Old deals could fill an empty central when the Runner stole hardware.
  const edition = h.edition ?? 1
  if (edition < 9 || edition >= 22 || h.security > 2 || (edition >= 15 && h.security === 1)) return
  const type = lane === 'hq' ? 'barrier' : 'code gate'
  return { lane, type, id: commonIce[h.corp ?? 'jinteki'][type] }
}

// A theft in raid one covers HQ. Later thefts can cover the same R&D
// slot only once. A sold or published Audit doesn't supply a guard.
export function reinforced(h: Heist, lane: Central) {
  const site = h.sites?.find(s => s.result === 'stolen' && !s.audit && (s.job === h.first) === (lane === 'hq'))
  return site && theftGuard(h, lane)
}

// Use only the reports earned so far for the player-facing forecast.
// An unknown Security II slot could already contain a guard.
export function theftWarning(h: Heist, site: Site, scouts = h.scouts, t = formatMessage) {
  const lane = h.stage === 1 ? 'hq' : 'rd'
  const guard = theftGuard(h, lane)
  if (h.job === 'hq' || site.audit || !guard || scouts?.[lane] || reinforced(h, lane)) return
  const zone = lane === 'hq' ? 'HQ' : 'R&D'
  const conditional = h.security === 2 && scouts?.[lane] === undefined
  return t(conditional ? '{0} starts the finale with a {1} if unguarded.' : '{0} starts the finale with a {1}.',
    { 0: t(zone), 1: t(catalogKey(guard.type)) })
}

// A scouted report describes base ice. Apply a successful theft when
// presenting it. A missing report at II must remain unknown.
export function knownDefense(h: Heist, lane: Central) {
  const known = h.scouts?.[lane]
  if (known || (known === undefined && h.security !== 1)) return known
  return reinforced(h, lane)?.id ?? ((h.edition ?? 0) >= 9 && h.security === 1 ? null : known)
}
