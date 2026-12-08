import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, price } from '../encounters.ts'
import { lethalCore } from './core.ts'
import { missionRun } from './mission.ts'
import { run } from './runs.ts'
import { installedProgram } from './targets.ts'
import { counters, has, isAgenda, plan, type Plan, remote, spec } from '../shared.ts'

function swapPriority(x: Context, server: Server) {
  if (server.id === 'rd') return has(x.v.rig, 'conduit') ? 4 : 2
  if (server.id === 'hq') return has(x.v.rig, 'docklands_pass') ? 3 : 1.8
  if (remote(server)) return server.root.some((f) => counters(f) > 0) ? 3 : 1
  return 0
}

// Evaluate Tāo's two picks together. On the second pick the first ice is
// absent from the options, so hints and resumed games need no extra memory.
export function taoSwap(x: Context) {
  const { v } = x
  const options = new Map(v.actions.filter((a) => a.kind === 'select' && a.card).map((a) => [a.card, a]))
  if (!options.size) return
  const decline = v.actions.find((a) => a.kind === 'choice' && !a.card)
  const pieces = v.servers.flatMap((server) => {
    const priority = swapPriority(x, server)
    return server.ice.map((ice) => ({
      action: options.get(ice.uid),
      server,
      priority,
      cost: !ice.id ? 4 : Math.min(9, price(x, ice, server)),
    }))
  })
  const pinned = pieces.filter((p) => !p.action)
  let best = decline && { action: decline, ...plan(0, 'Keep the current routes open.') }
  const fixed = !decline || v.focus?.id === 'sipa'
  if (fixed && pinned.length !== 1) return
  for (const a of pieces) {
    if (!a.action) continue
    for (const b of fixed ? pinned : pieces) {
      if (a.server === b.server || (!fixed && !b.action)) continue
      const score = (a.cost - b.cost) * (a.priority - b.priority)
      const target = a.priority > b.priority ? a.server : b.server
      if (!best || score > best.score)
        best = { action: a.action, ...plan(score, 'Move costly ice away from ' + target.label + '.') }
    }
  }
  return best
}

function preparationSteps(x: Context, needProgram: boolean) {
  const { v } = x
  type Step = { a: Action; income: number; draw?: boolean; use?: Face; install?: Face }
  const steps: Step[] = []
  for (const a of v.actions) {
    const f = x.face(a.card)
    if (a.kind === 'credit') steps.push({ a, income: 1 })
    if (a.kind === 'draw') steps.push({ a, income: 0, draw: true })
    if (!f?.id) continue
    if (a.kind === 'ability' && f.id === 'pennyshaver') steps.push({ a, income: 1 + counters(f, 'credit') })
    if (a.kind === 'ability' && f.id === 'telework_contract') steps.push({ a, income: 3 })
    if (a.kind !== 'play' || lethalCore(v.runner, f.id, true)) continue
    // This plan keeps the entire rig. It cannot assume both a new program
    // and every existing program if installing it forces a memory trash.
    if (cards[f.id].type === 'program' &&
        (v.runner.memory ?? 0) + (cards[f.id].memory ?? 0) > (v.runner.maxMemory ?? 4)) continue
    if (f.id === 'sure_gamble' || f.id === 'strike_fund')
      steps.push({ a, use: f, income: f.id === 'sure_gamble' ? 4 : 3 })
    if ((classes[f.id] && !has(v.rig, f.id)) || (needProgram && spec(f).type === 'program') ||
        (f.id === 'gourmand' && !has(v.rig, f.id) && x.roots.some(t => t.id === 'clearinghouse' || t.id === 'magistrate_revontulet')))
      steps.push({ a, use: f, install: f, income: -(a.creditCost ?? spec(f).cost ?? 0) })
  }
  return steps
}

// Look ahead at short, affordable lines on the public board. Unknown draws
// count toward surviving damage but are never assumed to be a specific card.
// The next decision always re-plans from the actual observation.
export function prepareRemote(x: Context, best: Plan & { action: Action }) {
  const { v } = x
  if (v.runner.clicks < 2 || v.phase !== 'action') return best
  const targets = v.servers.filter(
    (s) =>
      (remote(s) && s.root.some((c) => isAgenda(c) || (!c.id && !x.m.checked?.includes(c.uid)) ||
        (x.hard && (c.id === 'clearinghouse' || c.id === 'magistrate_revontulet')))) ||
      ((v.mission || v.heist) && missionRun(x, s)),
  )
  if (!targets.length) return best
  // Compare running now with a run after installing a breaker, funding the
  // run, or drawing against an ambush. Second steps model only basic actions.
  const events = ['', ...['overclock', 'tread_lightly', 'bravado'].filter((id) => has(v.runner.hand, id))]
  const more = x.hard && v.runner.clicks > 2 ? ['', 'credit', 'draw'] : ['']
  const needsProgram = (s: Server) => s.root.some(f => cardHints[f.id!]?.stealCost?.trashProgram)
  const needProgram = targets.some(needsProgram) && !installedProgram(v)
  for (const step of preparationSteps(x, needProgram)) {
    const h = v.runner.hand.filter((f) => f !== step.use)
    if (step.draw) h.push({ uid: '' })
    const rig = step.install ? [...v.rig, step.install] : v.rig
    const breakers = step.install && classes[step.install.id!] ? [...x.breakers, step.install] : x.breakers
    for (const extra of more) {
      if (extra === 'draw' && v.runner.deck < 1 + Number(!!step.draw)) continue
      const runner = {
        ...v.runner,
        credits: v.runner.credits + step.income + Number(extra === 'credit'),
        hand: extra === 'draw' ? [...h, { uid: '' }] : h,
        clicks: v.runner.clicks - 1 - Number(!!extra),
      }
      const next = { ...x, breakers, v: { ...v, rig, runner } }
      for (const s of targets) {
        for (const event of events) {
          if (event && ((cards[event].cost ?? 0) > runner.credits || (event === 'bravado' && !s.ice.length)))
            continue
          const line = run(next, s, event)
          const score = line.score - (step.income > 1 ? 0.55 : 0.95) - (extra ? 1 : 0)
          if (score > best.score)
            best = {
              action: step.a,
              score,
              reason:
                (v.mission && !remote(s)) || v.heist?.targets.includes(s.id)
                  ? 'Prepare to breach ' + s.label + ' for this objective.'
                  : step.draw
                    ? 'Draw before the run to survive damage from a possible ambush.'
                    : step.install && needProgram && needsProgram(s)
                      ? 'Install a program to pay the agenda’s steal cost.'
                      : step.install?.id === 'gourmand'
                        ? 'Install Gourmand to trash the threat without spending credits.'
                        : step.install
                          ? 'Install a matching breaker before contesting the scoring remote.'
                          : 'Fund an attack on this remote before the Corp gets another turn.',
            }
        }
      }
    }
  }
  return best
}
