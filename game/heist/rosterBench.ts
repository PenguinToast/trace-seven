/** Complete three-raid deals. Only the public map, earned reports and
 * permanent collection inform the pilot's route and equipment choices. */
import { route, prepare, equip } from './campaignBench.ts'
import { drawOpponent, profile } from './corp.ts'
import { lineups } from './plans.ts'
import { bank, emptyCollection, featuredSignature, nextHeist, planHeist, raid, runnerIds,
  souvenirs, supplyFor, validCollection, type Collection, type Heist, type RunnerKey } from './model.ts'
import { plan, play } from './raidBench.ts'
import { availableRunners, defeated, factionOf, finalGoal, mastery, masteryGoal, masteryKits, raidWins, teams } from './roster.ts'

function attempt(h: Heist, seed: string, collection?: Collection) {
  const jobs = route(h, true, s => collection && !collection.unlocked.includes(s.loot) ? 5 : 0)
  let current: Heist = { ...h, first: jobs[0].job, job: jobs[0].job }
  let installed = 0
  for (;;) {
    const ready = current.job === 'hq' ? equip(current, true, false) : prepare(current)
    const end = play(ready, seed)
    installed += +end.firstInstalled
    if (current.job === 'hq' || end.winCondition === 'flatline') return { ...end, installed }
    current = nextHeist(end.heist, end.winner === 'runner' ? raid(current)!.loot : undefined, undefined, jobs[current.stage]?.job)
  }
}

const [mode, prefix, amount, offset = '0', set = 'own'] = process.argv.slice(2)
const count = Number(amount), start = Number(offset)
if (!['own', 'faction', 'opponents'].includes(set) || !['base', 'top', 'career'].includes(mode) || !prefix || !Number.isSafeInteger(count) || count < 1 ||
    !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: bun heist/rosterBench.ts base|top|career prefix count [offset] [own|faction|opponents]')

if (mode === 'career') {
  console.log('career,attempt,runner,corp,win,raidWins,shared,runners,mastery,seen,beaten')
  for (let i = start; i < count + start; i++) {
    let c = emptyCollection, last: Heist['corp']
    for (let n = 1; n <= 80; n++) {
      const seed = prefix + '/' + i + '/' + n
      const roster = availableRunners(c)
      // Deliberately chase unfinished mastery and the least played faction.
      // Choose before drawing the Corp, even with only one matchup left.
      const rank = (id: RunnerKey) => Math.min(defeated(c, id), masteryGoal) * (finalGoal + 1) + raidWins(c, factionOf(id))
      const runner = roster.sort((a, b) => rank(a) - rank(b))[0]
      const kits = masteryKits(c, factionOf(runner))
      const signature = kits.find(k => !c.clears[k]) ?? featuredSignature(c)
      const h: Heist = { ...planHeist(signature, 1, c), ...supplyFor(c), runner, ...drawOpponent(seed, c, last) }
      last = h.corp
      const result = attempt(h, seed, c)
      c = bank(c, { ...result, id: prefix + '/map/' + i }, souvenirs(c, result.heist)[0])
      if (!validCollection(c) || c.attempts !== n) throw Error('Invalid career ' + seed)
      const total = runnerIds.filter(id => defeated(c, id) >= masteryGoal).length
      console.log([i, n, runner, last, +(result.winner === 'runner'), result.heist.loot.length, c.unlocked.length,
        availableRunners(c).length, total, Object.keys(c.opposition ?? {}).length, Object.values(c.opposition ?? {}).filter(Boolean).length].join(','))
      if (total === runnerIds.length) break
    }
  }
} else if (set === 'opponents') {
  // Replay the same route, Runner and shuffle seed against all three divisions of a faction.
  console.log('seed,runner,corp,division,signature,plan,ice,scoutedPlan,scoutedIce,raidWins,bonuses,lastJob,reason,win,turns')
  for (let i = start; i < start + count; i++) {
    const { h, seed } = plan(prefix, i, mode === 'base' ? 1 : 4)
    for (const division of lineups[h.corp!]) {
      const end = attempt({ ...h, division }, seed)
      const enemy = profile(seed, division)
      const { dossier, loot, caches, job } = end.heist
      console.log([i, h.runner, h.corp, division, h.signature, enemy.plan, enemy.ice, +!!dossier?.plan,
        +!!dossier?.ice, loot.length, caches, job, end.reason, +(end.winner === 'runner'), end.turns].join(','))
    }
  }
} else {
  console.log('seed,runner,signature,win,raidWins,bonuses,installations,lastJob')
  const tier = mode === 'base' ? 1 : 4
  for (let i = start; i < count + start; i++) {
    const { h, seed } = plan(prefix, i, tier)
    for (const runner of runnerIds) {
      const choices = set === 'faction' ? teams[factionOf(runner)].map(r => mastery[r]) : [h.signature, mastery[runner]]
      for (const signature of choices) {
        const end = attempt({ ...planHeist(signature, tier, h.attempt), runner, corp: h.corp }, seed)
        console.log([i, runner, signature, +(end.winner === 'runner'), end.heist.loot.length,
          end.heist.caches, end.installed, end.heist.job].join(','))
      }
    }
  }
}
