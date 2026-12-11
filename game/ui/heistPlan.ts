import { chooseLender, isContact, type Contact } from '../heist/contacts.ts'
import { changeLender, validSideboard } from '../heist/kits.ts'
import { featuredSignature, maxSecurity, planHeist, recruited, supplyFor, validSecurity,
  type Collection, type Prep, type RunnerKey, type Security } from '../heist/model.ts'
import { availableRunners, signaturesFor } from '../heist/roster.ts'

type Visit = { runner?: RunnerKey; signature?: string; invitation?: Contact; sponsor?: Contact; destination?: Prep }
export type HeistPlan = Visit & {
  attempt?: number; citySeed?: number; security?: Security; path?: Prep[]; sideboard?: string[]; lender?: Contact
}
export type RaidPlan = {
  match?: string; destination?: Prep; path?: Prep[]; sideboard?: string[]; reward?: string; lead?: string; gear?: string[]
}

// The Safehouse and Route must deal the same loot, even with a mastery signature.
export function plannedStarter(c: Collection, saved: HeistPlan, visit: Visit = {}) {
  const available = availableRunners(c)
  const runner = [visit.runner, saved.runner].find(id => id && available.includes(id))
  const kits = signaturesFor(c, runner ?? 'criminal')
  const signature = [visit.signature, saved.signature].find(id => id && kits.includes(id)) ?? featuredSignature(c)
  return { runner, signature }
}

// Only loadout choices survive a new deal. A Safehouse lead uses the open
// route, while choosing a Runner or signature leaves an invitation intact.
export function restoreHeistPlan(c: Collection, saved: HeistPlan, visit: Visit = {}):
  HeistPlan & { replaced?: string[]; lostLender?: Contact } {
  const { runner, signature } = plannedStarter(c, saved, visit)
  const security = validSecurity(saved.security) && saved.security <= maxSecurity(c) ? saved.security : undefined
  const same = saved.attempt === c.attempts + 1 && saved.citySeed === c.citySeed
  const retarget = visit.destination || visit.invitation || visit.sponsor
  const route = retarget ? visit : same ? saved : {}
  const invitation = c.attempts && isContact(route.invitation) && recruited(c, route.invitation) ? route.invitation : undefined
  const request = visit.sponsor ?? (same ? saved.sponsor : undefined)
  const lender = c.attempts ? chooseLender(c, invitation, request) : undefined
  const sponsor = request === lender ? lender : undefined
  const h = { ...planHeist(signature, security ?? maxSecurity(c), c, route.destination, invitation),
    ...supplyFor(c), runner: runner ?? 'criminal', lender }
  const destination = h.sites?.find(site => site.job === route.destination)?.job
  const path = same && !retarget && Array.isArray(saved.path) ? saved.path : []
  const plan = { runner, signature, security, invitation, sponsor, destination, path }
  if (!saved.sideboard) return plan
  if (validSideboard(saved.sideboard, h)) return { ...plan, sideboard: saved.sideboard }

  // Repair a lost loan just as the Contact dialog does. Review a replacement
  // before overwriting an edited deck, including when a new starter needs one.
  const before = plannedStarter(c, saved)
  const old = { ...h, runner: before.runner ?? 'criminal', signature: before.signature,
    lender: isContact(saved.lender) ? saved.lender : undefined }
  if (!validSideboard(saved.sideboard, old)) return plan
  const repaired = changeLender({ ...old, sideboard: saved.sideboard }, lender)
  return { ...plan, replaced: saved.sideboard, lostLender: repaired !== saved.sideboard ? old.lender : undefined,
    sideboard: validSideboard(repaired, h) ? repaired : undefined }
}
