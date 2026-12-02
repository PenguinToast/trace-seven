/** Compare starting with the original signature, choosing an earned card
 * only at Headquarters, or choosing before every job. Policy inputs are
 * public jobs, reports, loadout and loot. Match seeds are identical. */
import { cards } from '../catalog.ts'
import { equip, prepare, route } from './campaignBench.ts'
import { sideboardFor } from './kits.ts'
import { emptyCollection, leadsFor, nextHeist, planHeist, raid, supplyFor, type Heist } from './model.ts'
import { plan, play } from './raidBench.ts'
import { knownDefense } from './reinforcement.ts'

function select(h: Heist) {
  const available = leadsFor(h)
  const has = (id: string) => available.includes(id)
  const event = cards[sideboardFor(h)[0]].subtypes.includes('run')
  if (h.job === 'lab' && has('conduit')) return 'conduit'
  if (h.job === 'hq' || h.job === 'exchange') {
    // The report describes Headquarters only. At Exchange or with
    // no clear difference, Padma prefers R&D and the other Runners HQ.
    const [hq, rd] = h.job === 'hq' ? [knownDefense(h, 'hq'), knownDefense(h, 'rd')] : []
    const preferRD = rd === null && !!hq || h.runner === 'shaper' && !(hq === null && !!rd)
    if (preferRD && has('conduit')) return 'conduit'
    if (has('docklands_pass')) return 'docklands_pass'
    if (has('conduit')) return 'conduit'
  }
  if (event && has('swift')) return 'swift'
  if (h.job === 'evidence' && has('docklands_pass')) return 'docklands_pass'
  return h.signature
}

const [prefix, amount, offset = '0'] = process.argv.slice(2)
const count = Number(amount), start = Number(offset)
if (!prefix || !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/leadBench.ts prefix count [offset]')

console.log('i,cohort,runner,corp,starter,arm,first,second,third,lead2,lead3,leadHQ,installed2,installed3,installedHQ,loot,stolen,reachHQ,win,turns,actions')
for (let i = start; i < start + count; i++) {
  const { h: mix, seed } = plan(prefix, i)
  for (const cohort of ['fresh', 'I', 'IV']) {
    const fresh = cohort === 'fresh'
    const map: Heist = fresh
      ? { ...planHeist('docklands_pass', 1, 1), ...supplyFor(emptyCollection), runner: mix.runner, corp: mix.corp }
      : { ...mix, security: cohort === 'IV' ? 4 : 1 }
    const jobs = fresh ? map.sites!.slice(0, 3) : route(map, true)
    const cache = new Map<string, ReturnType<typeof play>>()
    for (const arm of ['stock', 'hq', 'all']) {
      let h: Heist = { ...map, first: jobs[0].job, job: jobs[0].job }
      const leads: string[] = [], installed: number[] = []
      let turns = 0, actions = 0, win = false
      for (;;) {
        const finale = h.job === 'hq'
        const ready = finale ? equip(h, true, false) : prepare(h)
        const choose = arm === 'all' || arm === 'hq' && finale
        const lead = choose ? select(ready) : ready.signature
        if (h.stage > 1) leads[h.stage - 2] = lead
        if (lead === ready.signature) delete ready.lead
        else ready.lead = lead
        const key = JSON.stringify(ready)
        const end = cache.get(key) ?? play(ready, seed)
        cache.set(key, end)
        if (h.stage > 1) installed[h.stage - 2] = Number(end.firstInstalled)
        turns += end.turns
        actions += end.actions
        if (finale || end.reason === 'Flatline') {
          win = finale && end.winner === 'runner'
          break
        }
        h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, jobs[h.stage]?.job)
      }
      console.log([i, cohort, h.runner, h.corp, h.signature, arm, ...jobs.map(s => s.job),
        leads[0], leads[1], leads[2], installed[0], installed[1], installed[2], h.loot.length, h.caches, +(h.job === 'hq'), +win, turns, actions].join(','))
    }
  }
}
