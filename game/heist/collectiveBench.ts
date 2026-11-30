/** A contact-seeking career. Policy sees only public offers, current
 * collection, and whatever the Runner scouted in actual games. */
import { equip, route } from './campaignBench.ts'
import { drawCorp } from './corp.ts'
import { contactIds, network } from './contacts.ts'
import { bank, emptyCollection, featuredSignature, maxSecurity, nextHeist, planHeist, raid,
  recruited, souvenirs, validCollection, type Collection, type Heist } from './model.ts'
import { fit, plan, play } from './raidBench.ts'

const [prefix, n, cap = '32', offset = '0'] = process.argv.slice(2)
const count = Number(n), limit = Number(cap), start = Number(offset)
if (!prefix || ![count, limit, start].every(Number.isSafeInteger) || count < 1 || limit < 1 || start < 0)
  throw Error('Usage: node heist/collectiveBench.ts prefix count [attempt cap] [offset]')
console.log('i,attempt,win,signatureCount,recruited,loans,security,contractClears,earnedOnLoss')
for (let i = start; i < start + count; i++) {
  let c: Collection = emptyCollection
  const { h: pair } = plan(prefix, i)
  let lastCorp: Heist['corp']
  for (let attempt = 1; attempt <= limit; attempt++) {
    const seed = prefix + '/' + i + '/' + attempt
    const sig = featuredSignature(c)
    const security = maxSecurity(c)
    const base = planHeist(sig, security, attempt)
    // Prioritize an unclaimed natural Audit over inserting a new site.
    const audit = !recruited(c, 'journalist') && base.sites!.some(s => s.audit)
    const invited = !audit ? contactIds.find(id => recruited(c, id) && c.favors?.[id] === undefined) : undefined
    const h = { ...planHeist(sig, security, attempt, undefined, invited), runner: pair.runner, corp: drawCorp(seed, lastCorp) }
    lastCorp = h.corp
    const objective = audit ? 'evidence' : invited ? network[invited].job : undefined
    const order = route(h, true)
    const rank = (s: typeof order[number]) => (s.job === objective ? 10 : 0)
      + (c.unlocked.includes(s.loot) ? 0 : 3) + (order.includes(s) ? 1 : 0)
    const [a, b] = attempt === 1 ? h.sites! : [...h.sites!].sort((x, y) => rank(y) - rank(x))
    let current: Heist = { ...h, job: a.job, first: a.job }
    let reason = '', win = false
    while (current.job !== 'hq') {
      const end = play(fit(current), seed)
      if (end.reason === 'Flatline') { reason = end.reason; break }
      current = nextHeist(end.heist, end.winner === 'runner' ? raid(current)!.loot : undefined, undefined, b.job)
    }
    if (current.job === 'hq') {
      const finale = play(equip(current, true, false), seed)
      win = finale.winner === 'runner'
      reason = finale.reason ?? ''
    }
    const result = { heist: current, winner: win ? 'runner' as const : 'corp' as const, reason }
    const next = bank(c, result, souvenirs(c, current)[0])
    if (!validCollection(next) || next.attempts !== attempt) throw Error('Invalid career on ' + seed)
    const countLoans = (v: Collection) => Object.keys(v.favors ?? {}).length
    const gained = next.unlocked.length > c.unlocked.length || countLoans(next) > countLoans(c)
    c = next
    console.log([i, attempt, +win, c.unlocked.length, contactIds.filter(id => recruited(c, id)).length,
      countLoans(c), maxSecurity(c), Object.values(c.favors ?? {}).filter(Boolean).length, +(!win && gained)].join(','))
  }
}
