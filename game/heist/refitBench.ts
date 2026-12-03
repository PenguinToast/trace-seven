// Historical two-raid study. Use campaignBench --lengths for paired current heists.
/** Play one real first job per map. Every alternative for job two sees the
 * same earned reports, loot and starting rig. The HQ arms share a single
 * raid-two outcome. Only explicit tool arms change the second install. */
import { fit, plan, play } from './raidBench.ts'
import { equip } from './campaignBench.ts'
import { loanPreset, presets, runnerFor, startWith, type Loadout } from './kits.ts'
import { contactIds, network } from './contacts.ts'
import { knownDefense } from './reinforcement.ts'
import { cards } from '../catalog.ts'
import { nextHeist, raid, type Heist, type Prep, type Security } from './model.ts'

type Played = ReturnType<typeof play>
function advance(end: Played, job?: Prep) {
  return nextHeist(end.heist, end.winner === 'runner' ? raid(end.heist)!.loot : undefined, undefined, job)
}
const won = (end?: Played) => Number(end?.winner === 'runner')
function boards(h: Loadout): Record<string, string[]> {
  const p = presets(h)
  const loot = h.loot.at(-1)
  return {
    ...p, loot: loot ? presets({ ...h, signature: loot }).signature : p.signature,
    overclock: startWith(p.denial, 'overclock'),
    shield: ['airbladex_jsrf_ed', 'airbladex_jsrf_ed', 'steelskin_scarring', 'gourmand', 'overclock', 'overclock'],
  }
}
// One slot changes. Pin it so it always costs an install, never a tutor.
function pack(h: Heist, id: string) {
  return [id, ...presets(h).denial.slice(1)]
}

function raidBoard(h: Heist, safe: boolean) {
  const [wall, gate] = runnerFor(h).breakers
  // The job and Server 1 have different guards. For a quick exit bring
  // the job breaker. For theft bring the gate breaker to the Warehouse.
  if (h.job === 'warehouse') return pack(h, safe ? wall : gate)
  if (h.job === 'lab' && safe) return pack(h, gate)
  return startWith(presets(h).denial, 'overclock')
}

function personal(h: Heist) {
  const p = presets(h)
  return h.runner === 'anarch' ? p.faction :
    h.runner === 'shaper' ? startWith(p.denial, 'overclock') : p.denial
}

function finaleBoard(h: Heist) {
  const { plan } = h.dossier ?? {}
  const p = presets(h)
  // Use actual reports and public reinforcements. No private Corp profile.
  if (plan === 'paywall' || plan === 'fortress') {
    const classes = ['barrier', 'code gate', 'sentry']
    for (const central of ['rd', 'hq'] as const) {
      const ice = knownDefense(h, central)
      if (!ice) continue
      const idx = classes.findIndex(type => cards[ice].subtypes.includes(type))
      const extra = runnerFor(h).breakers[idx]
      if (extra && !h.gear?.includes(extra)) return pack(h, extra)
    }
    return p.denial
  }
  if (plan === 'damage' || plan === 'overwrite') return startWith(p.denial, 'overclock')
  if (plan === 'demolition' || plan === 'skunkworks' || plan === 'blackout') return p.faction
  if (plan === 'assets' || plan === 'rush') return p.denial
  return personal(h)
}

function run(mode: string, prefix: string, i: number) {
  const level: Security = (1 + Math.floor(i / 12) % 4) as Security
  const { h, seed } = plan(prefix, i, level, 2)
  const [a, b] = h.sites!
  const start = fit({ ...h, job: a.job, first: a.job })
  start.sideboard = presets(start).denial
  const one = play(start, seed)
  // Include early deaths so a success rate is over all attempts.
  const next = one.winCondition === 'flatline' ? undefined : fit(advance(one, b.job))
  const played = new Map<string, Played>()
  const match = (state: Heist) => {
    const key = JSON.stringify(state)
    if (!played.has(key)) played.set(key, play(state, seed))
    return played.get(key)!
  }
  const branch = (list: string[]) => next && match({ ...next, sideboard: list })
  const opts = boards(next ?? start)
  const base = branch(opts.denial)
  const last = (two?: Played) => two && two.winCondition !== 'flatline' ? equip(advance(two), false, false) : undefined
  const ready = last(base)
  const record = (name: string, two?: Played, final?: Heist) => {
    const end = final && match(final)
    console.log([seed,level,h.runner,h.corp,h.signature,a.job,b.job,b.audit?1:0,one.heist.dossier?.plan,
      one.heist.dossier?.ice,final?.dossier?.plan,final?.dossier?.ice,name,won(one),won(two),
      Number(two?.winner==='runner' && two.heist.bonus), +(two?.winCondition==='flatline'),two?.turns,
      Number(!!final),won(end),Number(end?.winCondition==='flatline'),end?.turns,
      two?.heist.sideboard?.[0],final?.sideboard?.[0],final?.gear?.[1]].join(','))
  }
  if (mode === 'outposts') {
    // Fully developed city, open route. Declare one lender at departure
    // but do not slot their card until HQ. This isolates the paid opener.
    record('locked', base, ready)
    for (const id of contactIds) {
      const finale = ready && { ...ready, lender: id, sideboard: [network[id].card, ...ready.sideboard!.slice(1)] }
      record(id, base, finale)
      // Keep the old pin or use the contact's purpose-built support package.
      const flex = finale && [finale.sideboard[1], network[id].card, ...finale.sideboard.slice(2)]
      record(id + '-flex', base, finale && { ...finale, sideboard: flex })
      record(id + '-preset', base, finale && { ...finale, sideboard: loanPreset(finale)!.cards })
    }
    return
  }
  if (mode === 'paired') {
    const refit = next && branch(raidBoard(next, false))
    const safe = next && branch(raidBoard(next, true))
    const change = (two: Played | undefined, deck: boolean, tool: boolean) => {
      const state = last(two)
      if (!state) return
      const gear = tool ? equip(state, true, false).gear : state.gear
      const target = { ...state, gear }
      return { ...target, sideboard: deck ? finaleBoard(target) : presets(target).denial }
    }
    record('locked', base, ready)
    record('personal', base, ready && { ...ready, sideboard: personal(ready) })
    record('safe-raid', safe, last(safe))
    record('theft-raid', refit, last(refit))
    record('hq-deck', base, change(base, true, false))
    record('hq-tool', base, change(base, false, true))
    record('deck-only', refit, change(refit, true, false))
    record('both', refit, change(refit, true, true))
    return
  }
  if (mode === 'scan') {
    for (const [k, list] of Object.entries(opts)) {
      const two = branch(list)
      record('raid-' + k, two, last(two))
    }
    for (const [k, list] of Object.entries(boards(ready ?? start)))
      record('hq-' + k, base, ready && { ...ready, sideboard: list })
    const adaptive = ready && equip(ready, true, false)
    record('hq-plan', base, ready && { ...ready, sideboard: adaptive!.sideboard })
    record('hq-gear', base, ready && { ...ready, gear: adaptive!.gear })
    record('hq-both', base, adaptive)
  }
}
const [mode, prefix, n, start = '0'] = process.argv.slice(2)
if (!['paired', 'scan', 'outposts'].includes(mode) || !prefix || !Number.isSafeInteger(+n) || +n < 1 ||
    !Number.isSafeInteger(+start) || +start < 0) throw Error('Usage: node heist/refitBench.ts paired|scan|outposts prefix n [offset]')
console.log('seed,level,runner,corp,signature,job1,job2,audit,plan1,ice1,plan2,ice2,arm,one,two,stolen,flat2,turns2,hq,win,flat3,turns3,pin2,pin3,tool')
for (let i = +start; i < +start + +n; i++) run(mode, prefix, i)
