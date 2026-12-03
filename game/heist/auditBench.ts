// Historical two-raid study. Use campaignBench --lengths for paired current heists.
/** Matched openings, plus alternate finale rewards on exactly the same thefts.
 *   ./with-bun bun heist/auditBench.ts audit 1200
 * Each row covers an Audit first job, a second raid and Headquarters.
 * Cash/publicity columns are conditional on a successful Audit retrieval.
 */
import { fit, plan, play } from './raidBench.ts'
import { nextHeist, raid, type Heist } from './model.ts'

const [prefix = 'audit', count = '1200', start = '0'] = process.argv.slice(2)
if (![count, start].every(n => Number.isSafeInteger(+n) && +n >= 0)) throw Error('Expected count and offset')
console.log('seed,runner,corp,open,first,plan,ice,projectStatus,project,cleared,win,sell,publish')
for (let i = +start; i < +start + +count; i++) {
  const { h, seed } = plan(prefix, i, 3, 2)
  const list = h.sites!
  const index = list.findIndex(s => s.job === 'evidence')
  const sites = list.map((s, k) => k === (index < 0 ? 0 : index)
    ? { ...s, job: 'evidence' as const, audit: true as const } : s)
  const raid1 = fit({ ...h, first: 'evidence', job: 'evidence', sites })
  function advance(end: ReturnType<typeof play>) {
    return fit(nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined))
  }
  const scores = new Map<string, number>()
  function finale(hq: Heist) {
    const key = JSON.stringify(hq)
    if (!scores.has(key)) scores.set(key, Number(play(hq, seed).winner === 'runner'))
    return scores.get(key)!
  }
  for (const opening of ['remote1', 'rd', undefined] as const) {
    const one = play(raid1, seed, undefined, 2, opening)
    const two = one.winCondition !== 'flatline' ? play(advance(one), seed) : undefined
    const last = two && two.winCondition !== 'flatline' ? advance(two) : undefined
    const projectStatus = one.heist.systemScored ? 'scored' : one.heist.bonus ? 'stolen' : 'missed'
    const win = last ? finale(last) : 0
    const paired = (p: Heist['payload']) => one.heist.payload ? last ? finale({ ...last, payload: p }) : 0 : ''
    console.log([seed, h.runner, h.corp, opening ?? 'adaptive', one.firstRun, one.heist.dossier?.plan ?? '',
      one.heist.dossier?.ice ?? '', projectStatus, Number(one.heist.bonus), Number(one.winner === 'runner'),
      win, paired('sell'), paired('publish')].join(','))
  }
}
