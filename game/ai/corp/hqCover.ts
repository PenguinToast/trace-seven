import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { isAgenda, type Pick, spec, stealValue } from '../shared.ts'
import { centralExposure } from './centralAccess.ts'

// Paying for a layer can strand ice elsewhere. Move the copy out of
// HQ and onto the table so both central counts stay accurate.
export function withIce(x: Context, s: Server, f: Face) {
  const { v } = x, c = v.corp
  const covered = { ...s, ice: s.ice.concat(f) }
  const corp = { ...c, clicks: c.clicks - 1, hand: c.hand.filter(t => t !== f), credits: c.credits - s.ice.length }
  const servers = v.servers.filter(t => t.id !== s.id).concat(covered)
  return { covered, next: { ...x, v: { ...v, servers, corp } } }
}

// Price the next draw from the Corp's list and observations. A new
// agenda may carry a steal cost or combine with another for the win.
function drawnRisk(x: Context) {
  const { v } = x, c = v.corp
  const risk = (id?: string) => {
    const corp = { ...c, hand: c.hand.concat({ uid: 'drawn', id }) }
    return centralExposure({ ...x, v: { ...v, corp } }, 'hq').win
  }
  if (x.rd?.[0]) return risk(x.rd[0])
  const pool = remainingDeck(v)
  if (!pool) return 1
  let unknown = c.deck
  for (const id of x.rd ?? []) if (id && pool[id]) {
    pool[id]--
    unknown--
  }
  const blank = risk()
  let expected = blank
  for (const [id, n] of Object.entries(pool))
    if (n && isAgenda({ uid: '', id })) expected += n / unknown * (risk(id) - blank)
  return expected
}

// Compare only spare credits and optional layers elsewhere. Preserve
// a live score, useful HQ defense and the ordinary vetoes on drawing.
export function keepCover(x: Context, best: Pick, options: Pick[]) {
  const { v } = x, { corp: c, runner: r } = v
  const a = best.action
  if (!x.opponent?.list || c.clicks !== 1 || c.credits < 5 || best.score >= 7.5 ||
      c.hand.length > c.handSize || x.roots.some(isAgenda) ||
      !c.hand.some(t => isAgenda(t) && r.points + stealValue(t.id!) >= r.goal)) return
  const ice = a.kind === 'play' && a.server && a.server !== 'hq' && a.server !== 'archives'
    ? c.hand.find(t => t.uid === a.card && spec(t).type === 'ice') : undefined
  if (!ice && a.kind !== 'credit') return
  const credit = options.find(t => t.action.kind === 'credit')
  const draw = c.hand.length < c.handSize && c.deck > 3 && options.find(t => t.action.kind === 'draw')
  if (!credit || (!ice && !draw) || centralExposure(x, 'hq').win < 0.15) return
  const bank = { ...x, v: { ...v, corp: { ...c, credits: c.credits + 1 } } }
  const funded = centralExposure(bank, 'hq').win
  const current = ice ? centralExposure(x, 'hq', ice).win : funded
  const expected = draw && funded ? drawnRisk(x) : 1
  const takeDraw = draw && funded - expected >= 0.02
  const relief = current - (takeDraw ? expected : funded)
  if (relief < (ice ? 0.04 : 0.02)) return
  if (ice && a.server === 'rd') {
    const placed = withIce(x, x.server('rd')!, ice)
    if (centralExposure(x, 'rd').win - centralExposure(placed.next, 'rd').win >= relief) return
  }
  return { ...(takeDraw ? draw : credit), score: best.score, reason: 'Keep cover in HQ to make the winning agenda harder to steal.' }
}

// Mirrormorph can take a credit instead of an extra install. If HQ
// is flooded, check whether any available ice can improve its defense.
export function exposesHQ(x: Context) {
  const { corp } = x.v
  if (!x.opponent?.list || corp.hand.filter(isAgenda).length < 2 || x.roots.some(isAgenda)) return false
  const hq = x.server('hq')!
  const risk = centralExposure(x, 'hq').win
  return risk >= 0.75 && !corp.hand.some(f => spec(f).type === 'ice' &&
    centralExposure(withIce(x, hq, f).next, 'hq').win < risk)
}
