import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { dig } from '../dig.ts'
import { quote } from '../resources.ts'
import { search, type Move } from '../search.ts'
import { plan, type Pick } from '../shared.ts'
import { availableDraws, resetPriority, resetStack } from './grinder.ts'
import { opening, setup, type State } from './setup.ts'

type Recovery = State & { retrieved?: string; shuffled?: string; replay?: boolean }

// A play from the heap pays the event fee during activation. A return
// to grip needs another click to play it. Neither can recover an event
// that hasn't actually reached the heap.
function recoveryLine(x: Context, cap?: number) {
  const { v } = x, r = v.runner
  const tools = [...r.hand, ...v.rig].filter(t => !t.facedown && !t.suppressed && cardHints[t.id!]?.heapEvent)
  const targets = (tools.length ? [...r.hand, ...r.discard] : r.hand).filter(t => resetStack(t.id!))
  if (!targets.length) return

  const moves: Move<Recovery>[] = []
  const limit = availableDraws(x)
  for (const target of targets) {
    const id = target.id!, reset = cardHints[id]!.resetStack!
    const held = r.hand.includes(target)
    const { action, clicks, cost } = quote(x, target)
    if (held && !action && r.credits >= cost && r.clicks >= clicks) continue
    function shuffle(s: Recovery, pay: number, replay = false) {
      if (s.clicks < pay || s.credits < cost) return
      // The played event leaves the game. Income draws and the shuffle
      // share the turn's draw cap. Do not empty a grip for a blocked draw.
      const stack = r.deck + r.discard.length + r.hand.length - 1 - (reset.remove ?? 0)
      const grip = Math.min(reset.draw, stack, limit - s.drawn)
      if (grip < Math.min(reset.draw, Math.max(1, r.hand.length, s.grip))) return
      return { ...s, clicks: s.clicks - pay, credits: s.credits - cost, grip, shuffled: id, replay }
    }
    moves.push({ action, label: id, source: target.uid, step(s) {
      if (held || s.retrieved === target.uid) return shuffle(s, clicks)
    } })
    if (held) continue
    for (const f of tools) {
      const effect = cardHints[f.id!]!.heapEvent!
      const installed = v.rig.includes(f)
      if (!installed) {
        const play = quote(x, f)
        if (!play.action && r.credits >= play.cost && r.clicks >= play.clicks) continue
        moves.push({ source: f.uid, label: 'toGrip' in effect ? f.id! : 'install ' + f.id, action: play.action, step(s) {
          if (s.retrieved || s.credits < play.cost || s.clicks < play.clicks) return
          const next = { ...s, credits: s.credits - play.cost, clicks: s.clicks - play.clicks }
          return 'toGrip' in effect ? { ...next, retrieved: target.uid } :
            { ...next, grip: s.grip - 1, installed: [...s.installed, f.uid] }
        } })
      }
      if (!('replayClicks' in effect)) continue
      const replay = v.actions.find(a => a.kind === 'ability' && a.card === f.uid && !a.secondary)
      if (installed && !replay) continue
      moves.push({ label: f.id!, action: replay, source: 'replay/' + f.uid, step(s) {
        if (!s.retrieved && !s.spent.includes(f.uid) && (installed || s.installed.includes(f.uid)))
          return shuffle(s, (replay?.clickCost ?? effect.replayClicks) + clicks - 1, true)
      } })
    }
  }
  if (!moves.length) return
  for (const move of setup(x)) moves.push({ ...move, step(s) {
    const next = move.step(s)
    if (next && (next.credits > s.credits || next.clicks > s.clicks)) return next
  } })
  const line = search<Recovery>(opening(x), moves, s => {
    if (s.shuffled) return 16.1 - (cardHints[s.shuffled]!.resetStack!.remove ?? 0) / 100
  }, cap)
  if (!line) return
  if (line.state.replay) line.path.push(line.state.shuffled!)
  return line
}

export function recoverStack(x: Context, best: Pick): Pick {
  const { v } = x, r = v.runner
  if (r.deck > 8 || best.score > 16 || !resetPriority(x)) return best
  const line = recoveryLine(x)
  if (line) return { ...plan(line.value, 'Recycle the heap before running out of cards.'), action: line.action,
    sequence: line.action === best.action ? undefined : line.path,
    objective: line.action === best.action ? undefined : 'reset' }

  if (!r.deck || r.clicks < 2 || !v.decklist || !Object.keys(v.decklist).some(resetStack)) return best
  const heap = r.discard.some(f => resetStack(f.id!))
  const tool = (id: string) => heap && !!cardHints[id]?.heapEvent
  const ready = r.hand.some(f => resetStack(f.id!) || tool(f.id!)) ||
    v.rig.some(f => !f.facedown && !f.suppressed && tool(f.id!))
  const found = dig(x, best, {
    drawLimit: availableDraws(x),
    candidate(id, joint) {
      const h = cardHints[id]
      return resetStack(id) || tool(id) || !!((ready || joint) && (h?.gainClicks || h?.refill?.credits))
    },
    feasible(needs) {
      const targets = needs.filter(id => resetStack(id) || tool(id)).length
      return targets === 1 || !targets && ready
    },
    evaluate(after) {
      if (after.v.runner.clicks && resetPriority(after)) return recoveryLine(after, 64)
    },
  })
  return found === best ? best : { ...found, objective: 'reset' }
}
