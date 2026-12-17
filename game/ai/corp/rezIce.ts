import { cardHints, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceClicks, iceEffects, iceFee, planBreak } from '../encounters.ts'
import { encounterBudget } from '../runner/targets.ts'
import { isAgenda, plan, remote, skip, spec } from '../shared.ts'
import { bioroidClicks, rezPrice } from './defense.ts'

// A plain wall can wait for the next install. Events can reach other
// servers, and a rez trigger or damaging subroutine has value on its own.
export function holdWall(x: Context, s: Server, ice: Face, fee: number) {
  const { v } = x
  if (!remote(s) || !fee || v.runSource || icePreview[ice.id!]?.onRez ||
      s.root.length > 1 || !v.actions.some(a => a.kind === 'continue')) return false
  const rows = iceEffects(ice, s, v)
  if (!rows.length || !rows.every(e => e?.end === 'run' && Object.keys(e).length === 1)) return false
  const gate = s.root[0]
  if (!gate) return true
  // When the cheaper gate is the only prize, let it defend itself
  // unless the ice would genuinely stop or cost more to pass.
  const toll = cardHints[gate.id!]?.approachToll
  if (!toll || gate.rezzed) return false
  const rez = v.actions.find(a => a.kind === 'rez' && a.card === gate.uid)
  const reserve = rez && rezPrice(rez, gate)
  if (!reserve || reserve >= fee || v.corp.credits - fee >= reserve) return false
  return planBreak(x, ice, s).cost <= Math.min(encounterBudget(v), toll.credits)
}

// Hákarl locks bioroid click breaks for the rest of the turn. Price
// the card we turn off and leave a paid defense up against a funded rig.
export function bioroidLock(x: Context, target?: Face) {
  const { v } = x, s = x.server(v.run?.server)
  if (!target) return plan(0, 'Keep the rezzed card when locking click breaks offers little protection.')
  if (!v.run || !s || !v.runner.clicks || v.choices?.some(t => t.id === 'hakarl_1_0')) return skip
  const site = v.servers.find(t => t.ice.includes(target) || t.root.includes(target))
  const fee = spec(target).type === 'ice' ? iceFee(x, target, site) : spec(target).cost ?? 0
  const cash = encounterBudget(v)
  const layers = s.ice.slice(0, v.run.position)
  const blocks = layers.some(ice => {
    if (ice === target || !ice.rezzed || !iceClicks(ice) || !spec(ice).subtypes.includes('bioroid')) return false
    const clicks = bioroidClicks(x, s, ice, cash)?.single
    if (clicks && clicks <= v.runner.clicks) return true
    const paid = planBreak(x, ice, s, v.runSource?.id).cost
    return Number.isFinite(paid) && paid > cash
  })
  // The Runner can change targets with a second run. Keep the lock
  // when another bioroid is the only thing guarding an agenda.
  const protects = v.runner.clicks > 1 && v.servers.some(room =>
    room !== s && room.root.some(isAgenda) && room.ice.some(ice => {
      if (ice === target || !ice.rezzed || !spec(ice).subtypes.includes('bioroid')) return false
      const clicks = bioroidClicks(x, room, ice)?.single
      return clicks && clicks < v.runner.clicks
    }))
  if (!blocks && !protects && fee) return skip
  const exposed = fee > v.corp.credits && site?.root.some(isAgenda)
  if (exposed && site !== s && !x.strategy.breach(s)?.win) return skip
  return plan(10 / (1 + fee + (exposed ? 5 : 0)),
    'Lock the bioroid click breaks using the least costly defense to restore.')
}
