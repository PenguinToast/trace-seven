// Historical two-raid study. Use campaignBench --lengths for paired current heists.
/** Matched finales. Keep the same first theft, earned reports, build and enemy. */
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { equip } from './campaignBench.ts'
import { equipmentFor } from './kits.ts'
import { heistLevel, nextHeist, type Heist, type Site } from './model.ts'
import { plan } from './raidBench.ts'
import { heistDeal, report } from './setup.ts'
import { systemIds } from './systems.ts'

function trial(first: Heist, seed: string, mode: string) {
  const h = nextHeist({ ...first, bonus: mode === 'stolen' || mode === 'masked' },
    mode === 'lost' ? undefined : first.sites![1].loot)
  const ready = equip({ ...h, ...report(h, seed, ['hq', 'rd']) }, true, false)
  ready.gear = equipmentFor(ready).filter(id => ready.gear!.includes(id))
  const { corp, runner, setup } = heistDeal(ready, seed)
  const g = new Match(seed + '/hq', corp, runner, { heist: ready, setup })
  const memories: { corp: Memory; runner: Memory } = { corp: {}, runner: {} }
  const triggered = new Set<number>()
  let jacks = 0, probes = 0, moves = 0
  while (!g.winner) {
    if (++moves > 4000) throw Error('Possible stall on ' + seed)
    const side = g.actingSeat, v = g.project(side)
    // Mask just the tactical hint. The actual patch still pays in full.
    if (side === 'runner' && mode === 'masked') delete v.heist!.systems!.probe
    const key = choose(v, side === 'runner' ? 2 : heistLevel(ready), memories[side])
    if (v.actions.some(a => a.key === key && a.kind === 'jack-out') && g.run?.flags.probe) jacks++
    const starts = !g.run
    g.apply(side, key)
    if (starts && g.run && g.servers.find(s => s.id === g.run!.server)?.ice.some(f => !f.rezzed)) probes++
    if (g.flags['system:probe']) triggered.add(g.turn)
  }
  console.log([seed, ready.runner, ready.dossier!.plan, h.security, mode, +(g.winner === 'runner'),
    +(g.winCondition === 'flatline'), g.turn, triggered.size, jacks, probes].join(','))
}

const [prefix, n, skip] = process.argv.slice(2)
const count = Number(n), start = Number(skip ?? 0)
if (!prefix || !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/probeBench.ts prefix count [offset]')
console.log('seed,runner,plan,tier,mode,win,flatline,turns,triggers,jacks,unknownIceRuns')
for (let i = start; i < start + count; i++) {
  const { h, seed, roll } = plan(prefix, i, Math.floor(i / 12) % 2 ? 4 : 3, 2)
  const pool = systemIds.filter(k => k !== 'probe')
  const systems = [pool.splice(roll[6] % pool.length, 1)[0], 'probe', pool[roll[7] % pool.length]] as const
  const sites: Site[] = h.sites!.map(({ job, loot }, j) => ({ job, loot, system: systems[j] }))
  const first = nextHeist({ ...h, sites, job: sites[0].job, first: sites[0].job, bonus: true }, sites[0].loot)
  for (const mode of ['stolen', 'masked', 'off', 'lost']) trial(first, seed, mode)
}
