/** A contact-seeking career. Policy sees only public offers, current
 * collection, and whatever the Runner scouted in actual games. */
import type { WinCondition } from '../outcomes.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { drawOpponent } from './corp.ts'
import { beacon, chooseLender, contactIds, network, outpost } from './contacts.ts'
import { bank, emptyCollection, featuredSignature, maxSecurity, nextHeist, planHeist, raid,
  recruited, supplyFor, souvenirs, validCollection, type Collection, type Heist } from './model.ts'
import { availableRunners } from './roster.ts'
import { plan, play } from './raidBench.ts'

const [prefix, n, cap = '32', offset = '0'] = process.argv.slice(2)
const count = Number(n), limit = Number(cap), start = Number(offset)
if (!prefix || ![count, limit, start].every(Number.isSafeInteger) || count < 1 || limit < 1 || start < 0)
  throw Error('Usage: node heist/collectiveBench.ts prefix count [attempt cap] [offset]')
console.log('i,attempt,win,signatureCount,recruited,loans,security,contractClears,earnedOnLoss,outposts,links,beacons')
for (let i = start; i < start + count; i++) {
  let c: Collection = emptyCollection
  const { h: pair } = plan(prefix, i)
  let lastCorp: Heist['corp']
  for (let attempt = 1; attempt <= limit; attempt++) {
    const seed = prefix + '/' + i + '/' + attempt
    const sig = featuredSignature(c)
    const security = maxSecurity(c)
    const base = planHeist(sig, security, c)
    // Prioritize an unclaimed natural Audit over inserting a new site.
    const audit = !recruited(c, 'journalist') && base.sites!.some(s => s.audit)
    // Recruit and earn each first loan, then revisit a district with
    // another Runner. Prefer the starting identity when already eligible.
    const invited = audit ? undefined : contactIds.find(id => recruited(c, id) && c.favors?.[id] === undefined)
      ?? contactIds.find(id => recruited(c, id) && !outpost(c, id))
      ?? contactIds.find(id => outpost(c, id) && !beacon(c, id))
    const crew = invited && c.crews?.[invited]
    const roster = availableRunners(c)
    const eligible = roster.includes(pair.runner!) ? [pair.runner!, ...roster] : roster
    const runner = eligible.find(id => !crew?.includes(id)) ?? eligible[0]
    const h = { ...planHeist(sig, security, c, undefined, invited), ...supplyFor(c), runner, ...drawOpponent(seed, c, lastCorp),
      lender: chooseLender(c, invited) }
    lastCorp = h.corp
    const objective = audit ? 'evidence' : invited ? network[invited].job : undefined
    const jobs = route(h, true, s => (s.job === objective ? 20 : 0) + (c.unlocked.includes(s.loot) ? 0 : 5))
    const [a] = jobs
    let current: Heist = { ...h, job: a.job, first: a.job }
    let winCondition: WinCondition | undefined
    let win = false
    while (current.job !== 'hq') {
      const end = play(prepare(current), seed, undefined, 2, undefined, audit)
      if (end.winCondition === 'flatline') { winCondition = end.winCondition; break }
      current = nextHeist(end.heist, end.winner === 'runner' ? raid(current)!.loot : undefined, undefined, jobs[current.stage]?.job)
    }
    if (current.job === 'hq') {
      const finale = play(equip(current, true, false), seed)
      win = finale.winner === 'runner'
      winCondition = finale.winCondition
    }
    const result = { id: prefix + '/map/' + i, heist: current, winner: win ? 'runner' as const : 'corp' as const, winCondition }
    const next = bank(c, result, souvenirs(c, current)[0])
    if (!validCollection(next) || next.attempts !== attempt) throw Error('Invalid career on ' + seed)
    const countLoans = (v: Collection) => Object.keys(v.favors ?? {}).length
    const links = (v: Collection) => Object.values(v.crews ?? {}).reduce((total, members) => total + members.length, 0)
    const gained = next.unlocked.length > c.unlocked.length || countLoans(next) > countLoans(c) || links(next) > links(c)
    c = next
    console.log([i, attempt, +win, c.unlocked.length, contactIds.filter(id => recruited(c, id)).length,
      countLoans(c), maxSecurity(c), Object.values(c.favors ?? {}).filter(Boolean).length, +(!win && gained),
      contactIds.filter(id => outpost(c, id)).length, links(c), contactIds.filter(id => beacon(c, id)).length].join(','))
  }
}
