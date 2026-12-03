// Full attempts on matched deals. Commit to the public map, then let the
// same pilot change its remaining route after earning the R&D report.
import { equip, prepare, route } from './campaignBench.ts'
import { profile } from './corp.ts'
import { nextHeist, planHeist, raid, runnerIds, type Heist } from './model.ts'
import { factionKeys, lineups } from './plans.ts'
import { plan, play } from './raidBench.ts'
import { control } from './systems.ts'

const [prefix, count, offset = '0'] = process.argv.slice(2)
if (!prefix || !Number.isSafeInteger(+count) || +count < 1 || !Number.isSafeInteger(+offset) || +offset < 0)
  throw Error('Usage: bun heist/securityBench.ts prefix count [offset]')

for (let i = +offset; i < +offset + +count; i++) {
  const { h: map, seed } = plan(prefix, i)
  const { runner, corp } = map
  const team = lineups[corp]
  const division = team[Math.floor(i / (runnerIds.length * factionKeys.length)) % team.length]
  for (const security of [1, 2, 3, 4] as const) {
    const cache = new Map<string, ReturnType<typeof play>>()
    for (const arm of ['committed', 'responsive', 'generalist', 'practiced', 'medium']) {
      // Pick the practiced kit before revealing the opponent or the map.
      const deal = arm === 'practiced'
        ? planHeist(runner === 'anarch' ? 'swift' : 'docklands_pass', security, map.attempt) : map
      const [entry] = route(deal, true)
      const pilot = arm === 'medium' ? 1 : 2
      let h: Heist = { ...deal, security, runner, corp, division, first: entry.job, job: entry.job }
      const jobs: string[] = []
      for (;;) {
        const finale = h.job === 'hq'
        // The generalist still fits the reported primary breaker. It keeps
        // the Denial sideboard and Cacophony against every Corp plan.
        const ready = finale ? equip(h, arm !== 'generalist', false) : prepare(h)
        const key = JSON.stringify([ready, pilot])
        const end = cache.get(key) ?? play(ready, seed, undefined, pilot)
        cache.set(key, end)
        if (finale || end.winCondition === 'flatline') {
          console.log(JSON.stringify({ i, security, arm, runner, division, plan: profile(seed, division).plan,
            jobs, stolen: control(h).runner.length, win: end.winner === 'runner',
            reason: finale ? end.winCondition : 'prep', turns: finale ? end.runnerTurns : null,
            points: finale ? end.runnerPoints : null }))
          break
        }
        jobs.push(h.job)
        h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined)
        if (h.job !== 'hq') {
          const ice = arm === 'committed' ? undefined : h.dossier?.ice
          const [next] = route(h, true, site => ice && site.grid === ice ? 10 : 0)
          h.job = next.job
        }
      }
    }
  }
}
