/** Matched complete attempts. The same seed and public map drive every arm. */
import { fit, plan, play } from './raidBench.ts'
import { presets, runnerFor, startWith } from './kits.ts'
import { nextHeist, raid, type Heist, type Site } from './model.ts'
import { profile } from './corp.ts'
import { pairedCentrals } from './plans.ts'
import { control } from './systems.ts'

// Human-readable strategies chosen on earlier, separate development deals.
// Both routes obey the same restrictions as the player.
export function route(h: Heist, prioritize: boolean) {
  const order = ['warehouse', 'evidence', 'relay', 'lab']
  const rank = (a: Site, b: Site) => order.indexOf(a.job) - order.indexOf(b.job)
  const interest = (s: Site) => !prioritize ? 0 :
    Number(s.loot === 'docklands_pass') +
    Number(['express', 'switchboard', 'voltage'].includes(s.system) || h.corp === 'hb' && s.system === 'salvage') +
    Number(h.corp === 'jinteki' && s.job === 'evidence' || h.corp === 'weyland' && s.job === 'relay')
  return [...h.sites!].sort((a, b) => interest(b) - interest(a) || rank(a, b)).slice(0, 2).sort(rank)
}

export function equip(h: Heist, adaptive: boolean, blind: boolean): Heist {
  const { ice, plan } = h.dossier ?? {}
  const boards = presets(h)
  const breaker = blind ? runnerFor(h).breakers[0] : fit(h).gear![0]
  let sideboard = boards.denial, tool = 'cacophony'
  if (adaptive) {
    const voltage = control(h).runner.includes('voltage')
    if (plan === 'damage') {
      sideboard = boards.protection
      tool = 'dreamnet'
    } else if (plan === 'rush') {
      sideboard = boards.pressure
      tool = voltage ? 'dreamnet' : 'k2cp_turbine'
    } else if (pairedCentrals(h)) {
      sideboard = boards.pressure
      tool = runnerFor(h).breakers[!ice || ice === 'barrier' ? 1 : 0]
    } else if (h.runner === 'criminal' && plan === 'blackout') {
      sideboard = boards.faction
    } else if (h.runner === 'anarch') {
      if (plan === 'skunkworks' || plan === 'paywall')
        sideboard = startWith(boards.faction, 'basilar_synthgland_2kvj')
      else if (plan === 'assets' || plan === 'demolition') sideboard = boards.faction
      if (ice === 'code gate' && !voltage && plan !== 'assets' && plan !== 'overwrite') {
        if (sideboard === boards.denial) sideboard = boards.faction
        tool = 'k2cp_turbine'
      }
    }
  }
  return { ...h, sideboard, gear: [breaker, tool] }
}

type Strategy = { prioritize?: boolean; adapt?: boolean; risk?: 'push' | 'extract'; blind?: boolean; personal?: boolean; medium?: boolean }
const strategies: Record<string, Strategy> = {
  blind: { blind: true },
  fixed: {},
  personal: { personal: true },
  fixedPush: { risk: 'push' },
  refit: { adapt: true },
  plan: { prioritize: true, adapt: true },
  push: { prioritize: true, adapt: true, risk: 'push' },
  safe: { prioritize: true, adapt: true, risk: 'extract' },
  medium: { prioritize: true, adapt: true, medium: true },
}

function run(prefix: string, count: number, start: number) {
  console.log('i,runner,corp,signature,plan,ice,level,strategy,first,second,skipped,stolen,loot,reports,offers,pushes,' +
    'win,flat,exhausted,perfect,turns,hqTurns')
  for (let i = start; i < count + start; i++) {
    const { h: map, seed } = plan(prefix, i)
    const enemy = profile(seed, map.corp) // Reporting only. Never passed to the planner.
    for (const security of [1, 2, 3, 4] as const) {
      const cache = new Map<string, ReturnType<typeof play>>()
      function game(h: Heist, risk: Strategy['risk'], pilot: number) {
        const key = JSON.stringify([h, pilot])
        const normal = cache.get(key) ?? play(h, seed, undefined, pilot)
        cache.set(key, normal)
        if (!risk || !normal.offered || normal.pushed === (risk === 'push')) return normal
        const alternate = cache.get(key + '!') ?? play(h, seed, risk, pilot)
        cache.set(key + '!', alternate)
        return alternate
      }
      for (const [name, s] of Object.entries(strategies)) {
        const [a, b] = route(map, !!s.prioritize)
        const c = map.sites!.find(site => site !== a && site !== b)!
        let h: Heist = { ...map, security, first: a.job, job: a.job }
        let turns = 0, offers = 0, pushes = 0
        while (h.job !== 'hq') {
          const prep = fit(h)
          if (prep.job === 'warehouse') prep.sideboard = presets(h).pressure
          if (prep.job === 'evidence' && h.signature === 'docklands_pass')
            prep.sideboard = startWith(presets(h).signature, 'tread_lightly')
          const end = game(prep, s.risk, 2)
          turns += end.turns
          offers += Number(end.offered)
          pushes += Number(end.pushed)
          if (end.reason === 'Flatline') break
          h = nextHeist(end.heist, end.winner === 'runner' ? raid(h)!.loot : undefined, undefined, b.job)
        }
        const ready = h.job === 'hq' ? equip(h, !!s.adapt, !!s.blind) : undefined
        if (ready && s.personal) ready.sideboard = presets(h).faction
        const end = ready && game(ready, undefined, s.medium ? 1 : 2)
        const win = Number(end?.winner === 'runner')
        const flat = !end || end.reason === 'Flatline' ? h.stage : 0
        const hqTurns = end?.turns ?? 0
        console.log([i, h.runner, h.corp, h.signature, enemy.plan, enemy.ice, security, name,
          a.job, b.job, c.system, h.caches, h.loot.length, Number(!!h.dossier?.plan) + 2 * Number(!!h.dossier?.ice),
          offers, pushes, win, flat, Number(end?.reason === 'R&D exhausted'),
          Number(win && security >= 3 && h.caches === 2), turns + hqTurns, hqTurns].join(','))
      }
    }
  }
}

if (process.argv[1]?.endsWith('/campaignBench.ts')) {
  const [prefix, n, offset] = process.argv.slice(2)
  const count = Number(n), start = Number(offset ?? 0)
  if (!prefix || !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
    throw Error('Usage: node heist/campaignBench.ts prefix count [offset]')
  run(prefix, count, start)
}
