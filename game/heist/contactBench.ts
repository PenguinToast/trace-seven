/** Matched contact trials. The same sites, loot, threats and Corp seed stay
 * in every branch. Compare a regular job, a contract and a pinned loan.
 * All three arms follow the same legal route through the chosen contact. */
import { equip, route } from './campaignBench.ts'
import { contactIds, network } from './contacts.ts'
import { presets } from './kits.ts'
import { nextHeist, planHeist, raid, type Heist } from './model.ts'
import { fit, plan, play } from './raidBench.ts'

function trials(prefix: string, i: number) {
  const id = contactIds[Math.floor(i / 12) % contactIds.length]
  const level = Math.floor(i / (12 * contactIds.length)) % 2 ? 4 : 3
  const { h: base, seed } = plan(prefix, i, level)
  const { job, card } = network[id]
  const contract = { ...planHeist(base.signature, level, base.attempt, undefined, id), runner: base.runner, corp: base.corp }
  const jobs = route(contract, true, s => s.job === job ? 10 : 0)
  const first = jobs[0].job
  for (const arm of ['standard', 'contact', 'loan']) {
    let h: Heist = { ...contract, job: first, first, ...(arm === 'loan' && { lender: id }) }
    if (arm === 'standard') h.sites = h.sites!.map(site => site.job === job
      ? { job, loot: site.loot, system: site.system } : site)
    let bonus = false, primary = false, flat = false
    while (h.job !== 'hq') {
      const ready = fit(h)
      if (h.job === 'warehouse') ready.sideboard = presets(h).pressure
      const result = play(ready, seed)
      if (h.job === job) {
        primary = result.winner === 'runner'
        bonus = primary && !!result.heist.bonus
      }
      if (result.winCondition === 'flatline') { flat = true; break }
      h = nextHeist(result.heist, result.winner === 'runner' ? raid(h)!.loot : undefined, undefined, jobs[h.stage]?.job)
    }
    let win = false
    if (!flat) {
      const ready = equip(h, true, false)
      // One deliberate slot swap. The other five cards and both tools stay
      // identical. Arm three has previously earned the loan.
      if (arm === 'loan') ready.sideboard = [card, ...ready.sideboard!.slice(0, 5)]
      win = play(ready, seed).winner === 'runner'
    }
    console.log([i, id, level, h.runner, h.corp, arm, +primary, +bonus, +flat, +win, +(win && bonus)].join(','))
  }
}

const [prefix, n, offset] = process.argv.slice(2)
const count = Number(n), start = Number(offset ?? 0)
if (!prefix || !Number.isSafeInteger(count) || count <= 0 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/contactBench.ts prefix count [offset]')
console.log('i,contact,tier,runner,corp,arm,primary,bonus,early_flat,win,contract_win')
for (let i = start; i < start + count; i++) trials(prefix, i)
