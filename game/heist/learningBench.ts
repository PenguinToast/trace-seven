// Historical two-raid study. Use campaignBench --lengths for paired current heists.
/** Held-out pairs across the first two deals, plus higher-tier response studies.
 * Keep the first two maps on Security I and Docklands Pass even after a win,
 * so any improvement must come from choices and execution. No seeded losses.
 */
import { fit, play, plan } from './raidBench.ts'
import { equip, route } from './campaignBench.ts'
import { drawCorp, profile } from './corp.ts'
import { heistLevel, nextHeist, planHeist, raid, type Heist, type Security } from './model.ts'
import { equipmentFor, presets, startWith } from './kits.ts'
import { responseFor } from './response.ts'
import { heistDeal, report } from './setup.ts'
import { Match } from '../engine.ts'
import { choose, type Memory } from '../ai.ts'

function prepare(h: Heist) {
  const prep = fit(h)
  if (h.job === 'warehouse' && h.attempt > 1) prep.sideboard = presets(h).pressure
  if (h.job === 'evidence' && h.signature === 'docklands_pass')
    prep.sideboard = startWith(presets(h).signature, 'tread_lightly')
  return prep
}

function early(prefix: string, i: number, all: boolean) {
  const { h: pair } = plan(prefix, i, 3, 2)
  let last: Heist['corp']
  for (const attempt of [1, 2]) {
    const seed = `${prefix}/${i}/${attempt}`
    const base = planHeist('docklands_pass', 1, attempt, undefined, undefined, false, 2)
    // The all-matchups study deliberately fixes the pair across both
    // deals. Ordinary fresh starts draw the opponent like the live game.
    const map = all ? { ...base, runner: pair.runner, corp: pair.corp } : { ...base, corp: drawCorp(seed, last) }
    last = map.corp
    const cache = new Map<string, ReturnType<typeof play>>()
    function playOnce(h: Heist, pilot: number) {
      const key = JSON.stringify([h, pilot])
      if (!cache.has(key)) cache.set(key, play(h, seed, undefined, pilot))
      return cache.get(key)!
    }
    for (const arm of ['previous', 'stock', 'equip', 'play', 'plan']) {
      // All but the last take the same route with the same stock prep kit.
      const strategic = arm === 'plan'
      const pilot = arm === 'play' || strategic ? 2 : 1
      const [a, b] = strategic ? route(map, true) : map.sites!
      let h: Heist = { ...map, first: a.job, job: a.job }
      if (arm === 'previous') h.edition = 6
      while (h.job !== 'hq') {
        const end = playOnce(strategic ? prepare(h) : h, pilot)
        if (end.winCondition === 'flatline') break
        h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
      }
      const ready = h.job === 'hq' && (strategic || arm === 'equip') ? equip(h, true, false) : h
      const end = h.job === 'hq' ? playOnce(ready, pilot) : undefined
      console.log([i, attempt, arm, h.runner, h.corp, profile(seed, h.corp).plan, a.job, b.job, h.loot.length,
        Number(end?.winner === 'runner'), Number(!end), Number(end?.winCondition === 'flatline')].join(','))
    }
  }
}

function higher(prefix: string, i: number) {
  const { h: map, seed } = plan(prefix, i, 3, 2)
  const [a, b] = route(map, true)
  for (const security of [1, 2, 3, 4] as Security[]) {
    let h: Heist = { ...map, job: a.job, first: a.job, security }
    while (h.job !== 'hq') {
      const end = play(prepare(h), seed)
      if (end.winCondition === 'flatline') break
      h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
    }
    const response = responseFor(h)
    const won = (r: Heist) => r.job === 'hq' && play(equip(r, true, false), seed).winner === 'runner'
    // Override only the start position of a single guard. This isolates
    // its value from the cost of baiting the response in the raids.
    const base = won({ ...h, response: undefined })
    const moved = response ? won({ ...h, response: 2 }) : base
    console.log([i,security,h.runner,h.corp,profile(seed,h.corp).plan,a.job,b.job,response?.target,
      Number(!!response?.triggered), Number(base), Number(moved), Number(response?.triggered ? moved : base),
      Number(h.job === 'hq'), Number(!!h.dossier?.plan)].join(','))
  }
}

// After scouting both centrals, compare two genuine opportunities. One
// route needs the watched central, while the other can avoid it. A separate
// replay without the response isolates what the guard contributes to each.
function bait(prefix: string, i: number) {
  const tier = Math.floor(i / 12) % 2 ? 4 : 3
  const { h: map, seed } = plan(prefix, i, tier, 2)
  const sites = map.sites!
  if (!sites.some(s => s.job === 'lab') || !sites.some(s => s.job === 'warehouse')) return
  const first = sites.find(s => s.job !== 'lab' && s.job !== 'warehouse')!
  const start = { ...map, job: first.job, first: first.job }
  const one = play(prepare(start), seed)
  if (one.winCondition === 'flatline' || !one.heist.dossier?.plan || !one.heist.dossier.ice) return
  const watched = responseFor(one.heist)!.target
  const branch = (job: 'lab' | 'warehouse') => {
    const h = nextHeist(one.heist, one.winner === 'runner' ? first.loot : undefined, undefined, job)
    const end = play(prepare(h), seed)
    if (end.winCondition === 'flatline') return [0, 0, 0]
    const finale = equip(nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined), true, false)
    const triggered = responseFor(finale)!.triggered
    const win = Number(play(finale, seed).winner === 'runner')
    const stay = triggered ? Number(play({ ...finale, response: undefined }, seed).winner === 'runner') : win
    return [Number(triggered), win, stay]
  }
  const press = watched === 'hq' ? 'warehouse' : 'lab'
  console.log([i, tier, first.job, one.heist.dossier.plan, watched, ...branch(press),
    ...branch(press === 'lab' ? 'warehouse' : 'lab')].join(','))
}

// Force identical successful preps and reveal both reports, then compare
// a guard standing still, moving for free, or moving for a 2-credit cost.
// Sample the two plans where a move had opposite effects during tuning.
function fee(prefix: string, i: number) {
  const tier = Math.floor(i / 12) % 2 ? 4 : 3
  const { h: map, seed, roll } = plan(prefix, i, tier, 2)
  const enemy = profile(seed, map.corp)
  if (!['assets', 'fortress'].includes(enemy.plan)) return
  let f: Heist = { ...map, sites: map.sites!.map(({ audit, ...site }) => site) }
  for (const token of [roll[10], roll[11]]) {
    f = nextHeist({ ...f, bonus: token < 140 }, raid(f)!.loot)
  }
  f = equip({ ...f, ...report(f, seed, ['hq', 'rd']) }, true, false)
  function trial(response: 1 | 2, cash: number) {
    const h = { ...f, response, gear: equipmentFor(f).filter(id => f.gear!.includes(id)) }
    const { corp, runner, setup } = heistDeal(h, seed)
    setup.corp!.credits = cash
    const match = new Match(seed + '/hq', corp, runner, { heist: h, setup })
    const memories: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
    let steps = 0
    while (!match.winner) {
      if (++steps > 4000) throw Error('Possible stall on ' + seed)
      const side = match.actingSeat
      const view = match.project(side)
      match.apply(side, choose(view, side === 'corp' ? heistLevel(h) : 2, memories[side]))
    }
    return Number(match.winner === 'runner')
  }
  console.log([i, tier, enemy.plan, responseFor(f)!.target, trial(1, 11), trial(2, 11), trial(2, 9)].join(','))
}

const [cmd, prefix, n, offset] = process.argv.slice(2)
const count = Number(n), first = Number(offset ?? 0)
if (!['early', 'roster', 'tiers', 'bait', 'fee'].includes(cmd) || !prefix || !Number.isSafeInteger(count) || count < 1 ||
    !Number.isSafeInteger(first) || first < 0)
  throw Error('Usage: node heist/learningBench.ts early|roster|tiers|bait|fee prefix count [offset]')
console.log(cmd === 'tiers' ? 'i,tier,runner,corp,plan,first,second,watched,trigger,stay,move,win,finale,hq_report'
  : cmd === 'fee' ? 'i,tier,plan,watched,stay,move,fee'
  : cmd === 'bait' ? 'i,tier,first,plan,watched,bait_trigger,bait_win,bait_stay,avoid_trigger,avoid_win,avoid_stay'
  : 'i,attempt,arm,runner,corp,plan,first,second,loot,win,early_flat,finale_flat')
for (let i = first; i < first + count; i++) {
  if (cmd === 'tiers') higher(prefix, i)
  else if (cmd === 'bait') bait(prefix, i)
  else if (cmd === 'fee') fee(prefix, i)
  else early(prefix, i, cmd === 'roster')
}
