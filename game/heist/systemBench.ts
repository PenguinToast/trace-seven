// Rewards and systems use the three-raid map. The original studies use two raids.
/** Matched system finales and whole heists using the two players' projected views.
 * See bench/heist-systems.md for controls, sample sizes and interpretation.
 */
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import { equipmentFor, poolFor, sideboardLimit, validSideboard } from './kits.ts'
import { heistLevel, nextHeist, planHeist, raid, type Heist, type Site, type Security } from './model.ts'
import { fit, plan, play } from './raidBench.ts'
import { heistDeal, report } from './setup.ts'
import { legacySystemIds, systemIds, systems, type System } from './systems.ts'
import { systemId } from './physical.ts'

type Arm = 'cash' | 'hardware' | 'upgrade'

function finale(h: Heist, seed: string, arm: Arm, id: System, refit?: 'standard' | 'events') {
  // Preserve the map's jobs and loot. Normalize away contracts and audits
  // so the first site always tests an ordinary stolen / scored / off system.
  const sites: Site[] = h.sites!.map(({ job, loot }, i) => ({
    job, loot, system: systemIds[(systemIds.indexOf(id) + i) % systemIds.length],
  }))
  let end = nextHeist({
    ...h, sites, job: sites[0].job, first: sites[0].job,
    bonus: arm === 'hardware', systemScored: arm === 'upgrade',
  }, sites[0].loot)
  while (end.job !== 'hq') end = nextHeist(end, raid(end)!.loot)
  const ready = fit({ ...end, ...report(end, seed, ['hq', 'rd']) })
  if (refit === 'events') {
    // Hold the scouted equipment fixed. Pin the first available event,
    // with Creative Commission as filler in kits short on run events.
    const pool = poolFor(ready)
    const order = ['jailbreak', 'bravado', 'trick_shot', 'tread_lightly', 's_dobrado', 'carpe_diem',
      'into_the_depths', 'overclock', 'creative_commission']
    ready.sideboard = order.filter(id => pool.includes(id)).flatMap(id => Array(sideboardLimit(id, ready)).fill(id)).slice(0, 6)
    if (!validSideboard(ready.sideboard, ready)) throw Error('Illegal refit on ' + seed)
    if (ready.loot.includes('swift')) ready.lead = 'swift'
  }
  const gear = ready.gear!
  ready.gear = equipmentFor(ready).filter(k => gear.includes(k))
  const { corp, runner, setup } = heistDeal(ready, seed)
  const upgrade = systemId(id, 'upgrade')
  const hardware = systemId(id, 'hardware')
  // Remove the skipped upgrade in every arm. Only physical cards actually
  // on the board can be active. This keeps the same server and no combos.
  setup.systemCards = setup.systemCards!.filter(c => c.id === upgrade || c.id === hardware)
  const g = new Match(seed + '/hq', corp, runner, { heist: ready, setup })
  const memories: Record<'runner' | 'corp', Memory> = { runner: {}, corp: {} }
  const procs = new Set<number>()
  let offered = false, trashed = false, moves = 0
  while (!g.winner) {
    if (++moves > 4000) throw Error('Stalled: ' + seed)
    const side = g.actingSeat, v = g.project(side)
    const key = choose(v, side === 'runner' ? 2 : heistLevel(ready), memories[side])
    if (side === 'runner' && v.focus?.id === upgrade && v.actions.some(a => a.access === 'trash')) {
      offered = true
      if (v.actions.find(a => a.key === key)?.access === 'trash') trashed = true
    }
    const turn = g.turn
    g.apply(side, key)
    // A turn-end payout can finish and clear its flag in the same input.
    if (g.flags['system:' + id] || g.resources.project('runner')?.some(r => r.source === systems[id].name && r.amount > 0))
      procs.add(turn)
  }
  console.log([seed, ready.security, ready.runner, ready.corp, ready.dossier!.plan, ready.dossier!.ice,
    arm, arm === 'cash' ? '-' : id, Number(g.winner === 'runner'), Number(g.winCondition === 'flatline'), g.turn,
    g.runner.points, g.corp.points, procs.size, Number(offered), Number(trashed), ...(refit ? [refit] : [])].join(','))
}

type Played = ReturnType<typeof play>
const result = (g?: Played) => !g ? 'none' : g.winner !== 'runner' ? 'lost'
  : g.heist.bonus ? 'stolen' : g.heist.systemScored ? 'scored' : 'off'

function route(h: Heist, seed: string, i: number, fresh: boolean, medium: boolean) {
  // Alternate route cohorts in blocks of 12 to cover every Runner/Corp
  // pair. For the ordinary cohort half the maps start with an invitation.
  const contacts = ['courier', 'technician', 'fence', 'dockworker'] as const
  const invite = !fresh && Math.floor(i / 12) % 4 >= 2 ? contacts[Math.floor(i / 48) % 4] : undefined
  if (fresh) h = { ...planHeist('docklands_pass', 1, 1, 'warehouse', undefined, false, 2), runner: h.runner, corp: h.corp }
  else if (invite) {
    h = { ...planHeist(h.signature, h.security, h.attempt, undefined, invite, false, 2), runner: h.runner, corp: h.corp }
    h.job = h.first = h.sites!.find(s => s.contract === invite)!.job
  }
  const run = (deal: Heist) => play(fit(deal), seed, undefined, medium ? 1 : 2)
  const advance = (g: Played) => nextHeist(g.heist, g.winner === 'runner' ? raid(g.heist)!.loot : undefined,
    undefined, fresh && g.heist.stage === 1 ? (Math.floor(i / 12) % 2 ? 'evidence' : 'lab') : undefined)
  const a = raid(h)!, one = run(h)
  const second = one.winCondition === 'flatline' ? undefined : advance(one)
  const b = second && raid(second)
  const two = second && run(second)
  const last = two && two.winCondition !== 'flatline' ? run(advance(two)) : undefined
  console.log([seed, h.security, h.runner, h.corp, a.job, a.system, result(one), one.firstRun, b?.job, b?.system,
    result(two), two?.firstRun, !two ? 1 : !last ? 2 : last.winCondition === 'flatline' ? 3 : 0,
    Number(last?.winner === 'runner'), one.turns, two?.turns, last?.turns, a.contract].join(','))
}

const [mode, prefix, n, offset] = process.argv.slice(2)
const count = Number(n), start = Number(offset ?? 0)
const rewards = mode === 'rewards'
const current = mode === 'systems'
if (!['rewards', 'systems', 'finales', 'routes', 'fresh', 'medium'].includes(mode) || !prefix || prefix.includes(',') ||
    !Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/systemBench.ts systems|rewards|finales|routes|fresh|medium prefix count [start]')
console.log(current || rewards || mode === 'finales'
  ? 'seed,security,runner,corp,plan,ice,arm,id,win,flat,turns,rp,cp,triggerTurns,offered,trashed' + (rewards ? ',refit' : '')
  : 'seed,level,runner,corp,job1,sys1,result1,open1,job2,sys2,result2,open2,flat,win,turn1,turn2,turn3,contact')
for (let i = start; i < start + count; i++) {
  const level: Security = Math.floor(i / (current ? 48 : 12)) % 2 === 0 ? 1 : 3
  const { h, seed } = plan(prefix, i, level, rewards || current ? 3 : 2)
  if (current || rewards || mode === 'finales') {
    const refit = rewards ? 'standard' : undefined
    finale(h, seed, 'cash', 'switchboard', refit)
    const study = current ? systemIds.filter(id => !legacySystemIds.includes(id))
      : rewards ? ['index', 'slipstream', 'workbench'] as const : legacySystemIds
    for (const id of study) {
      finale(h, seed, 'hardware', id, refit)
      finale(h, seed, 'upgrade', id, refit)
    }
    if (rewards) {
      finale(h, seed, 'cash', 'switchboard', 'events')
      finale(h, seed, 'hardware', 'slipstream', 'events')
    }
  } else route(h, seed, i, mode !== 'routes', mode === 'medium')
}
