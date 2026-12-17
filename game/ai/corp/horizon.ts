import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, type Pick, remote, spec } from '../shared.ts'
import { centralDanger, centralExposure } from './centralAccess.ts'
import { installDanger } from './contest.ts'
import { scoringDefense, serverDefense } from './defense.ts'
import { withIce } from './hqCover.ts'
import { revealRisk } from './revealRisk.ts'
import { defaultServer } from './scoring.ts'
import { regularAgenda, scoreSchedule, type ScoreWindow } from './scoreSchedule.ts'

type Start = { pick: Pick; state: Context; room: Server; first?: Face }
type ScoringLine = {
  action: string
  room: string
  windows: ScoreWindow[]
  rez: number
  steal: number[]
  centralWin: number
  centralHit: number
  replyWin: number
}
export type ScoringForecast = ScoringLine & ReturnType<typeof scoreValue>

// Work from legal, favorably evaluated actions. Keep tactical vetoes
// (including a winning steal and a previously breached room) intact.
function starts(x: Context, options: Pick[]): Start[] {
  const c = x.v.corp
  const rooms = x.v.servers.filter(s => remote(s) && s.ice.length && s.root.every(f => spec(f).type === 'upgrade'))
  const result: Start[] = []
  const seen = new Set<string>()
  for (const pick of options) {
    const a = pick.action, f = x.face(a.card)
    const key = [a.kind, f?.id, a.server].join('/')
    if (seen.has(key)) continue
    seen.add(key)
    const room = a.server === 'new' ? defaultServer : rooms.find(s => s.id === a.server)
    if (room && f && a.kind === 'play') {
      if (regularAgenda(f) && room.ice.length) result.push({ pick, room, state: x, first: f })
      if (spec(f).type === 'ice') {
        const { covered, next } = withIce(x, room, f)
        result.push({ pick, room: covered, state: next })
      }
    }
    const spend = a.kind === 'play' && f?.id === 'hedge_fund' ? f : undefined
    const cash = spend ? 4 : a.kind === 'credit' ? 1 :
      a.kind === 'ability' && f?.id === 'regolith_mining_license' ? Math.min(3, counters(f, 'credit')) : 0
    if (!cash) continue
    const corp = { ...c, credits: c.credits + cash, clicks: c.clicks - 1,
      hand: spend ? c.hand.filter(t => t !== spend) : c.hand, discard: spend ? [...c.discard, spend] : c.discard }
    const state = { ...x, v: { ...x.v, corp } }
    for (const room of rooms) result.push({ pick, room, state })
  }
  return result
}

// Stress each later window with setup clicks before the attack turn.
// Use unknown grip slots. A real install, successful run or spent tool
// replaces this scenario on the next menu.
function preparedRunner(x: Context, turns: number) {
  if (!turns) return x
  const r = x.v.runner
  const draws = Math.min(2 * turns, r.deck, Math.max(0, r.handSize - r.hand.length))
  const runner = { ...r, credits: r.credits + 2 * turns, deck: r.deck - draws,
    hand: r.hand.concat(Array.from({ length: draws }, () => ({ uid: '' }))) }
  return { ...x, v: { ...x.v, runner } }
}

// Keep the measurements separate from the preference. These are
// conditional scoring windows, not independent steal probabilities.
function forecast(start: Start, agendas: Face[], review?: ScoringForecast[]) {
  const { pick, room, state: x } = start, c = x.v.corp
  const guard = scoringDefense(x, room, Infinity)
  if (!guard.stop && guard.tax < 1.3) return
  const rez = serverDefense(x, room, Infinity).paid
  const answers = new Map<string, number>()
  function steal(w: ScoreWindow) {
    const key = w.agenda.id + '/' + w.install
    let risk = answers.get(key)
    if (risk === undefined) {
      const after = preparedRunner(x, w.install)
      risk = revealRisk(after, room, w.agenda, scoringDefense(after, room, rez), rez, w.exposedCounters)
      answers.set(key, risk)
    }
    return risk
  }
  let best: ScoringForecast | undefined
  const firsts = start.first ? [start.first] : agendas
  for (const first of firsts) {
    const w = scoreSchedule(x, [first], rez)[0]
    if (!w || (start.first && w.install) || (!start.first && w.install > 2)) continue
    const risk = steal(w)
    // An affordable run is useful evidence against investing another
    // layer. Leave bluffs and intentional trades to the tactical policy.
    if (risk >= 0.99) continue
    const waiting = w.install > 0
    const credits = waiting ? c.credits + c.clicks : w.bankAtInstall - rez
    const bank = { ...x, v: { ...x.v, corp: { ...c, credits } } }
    const centralWin = waiting ? centralDanger(bank) :
      installDanger(x, room, first, w.bankAtInstall, w.exposedCounters)
    const centralHit = Math.max(centralExposure(bank, 'hq', waiting ? undefined : first).hit,
      centralExposure(bank, 'rd').hit)
    // Price the reply after a successful score, when the bank may
    // be empty. Carry known draws into HQ. Preserve the unknown
    // remainder as a sampling pool instead of inventing deck order.
    const drawn = (x.rd ?? []).slice(0, w.score + (first.id === 'midnight_3_arcology' ? 3 : 0))
    const known = drawn.filter(Boolean).map((id, i) => ({ id, uid: 'draw-' + i }))
    const after = preparedRunner(x, w.score)
    const corp = { ...c, hand: c.hand.filter(t => t !== first).concat(known), deck: c.deck - known.length,
      scored: c.scored.concat(first), points: w.points, credits: w.bankAfterScore }
    const replyWin = w.points >= c.goal ? 0 :
      centralDanger({ ...after, rd: x.rd?.slice(drawn.length), v: { ...after.v, corp } })
    for (const second of agendas) {
      if (second === first) continue
      const windows = scoreSchedule(x, [first, second], rez)
      const risks = windows.map(steal)
      const line = { action: pick.action.key, room: room.id, windows, rez, steal: risks, centralHit, centralWin, replyWin }
      const result = { ...line, ...scoreValue(x, line) }
      if (!best || result.value > best.value) best = result
    }
  }
  if (best) review?.push(best)
  return best
}

// Discount a later prize if either window is contestable. Waiting
// invites more HQ samples and fresh R&D cards. Charge the worst attack
// each turn, never two complete Runner click budgets for one turn.
function scoreValue(x: Context, line: ScoringLine) {
  const c = x.v.corp
  let reward = 0, points = c.points, risk = 0
  for (const [i, w] of line.windows.entries()) {
    risk = Math.max(risk, line.steal[i])
    const gain = Math.min(w.points, c.goal) - points
    const finish = w.points >= c.goal ? c.goal / w.score : 0
    reward += (1 - risk) * (gain / Math.sqrt(w.score) + finish)
    points = w.points
  }
  const loss = c.goal * Math.max(line.centralWin, line.replyWin / (1 + line.windows[0].score))
  const delay = line.centralHit * line.windows[0].score / 2
  return { reward, loss, delay, value: reward - loss - delay }
}

// An early warning, not an instruction to force an agenda onto the
// table. Replan from the current hand when a previous setup falls apart.
export function planScores(x: Context, best: Pick, options: Pick[], review?: ScoringForecast[]): Pick {
  if (!x.opponent?.list || (x.m.hqFlood?.count ?? 0) < 2 || best.install || best.score >= 15 ||
      x.roots.some(isAgenda) || !x.v.corp.clicks || x.m.cannotScore) return best
  const agendas = x.v.corp.hand.filter(regularAgenda)
  if (agendas.length < 2) return best
  const a = best.action, f = x.face(a.card)
  const routine = a.kind === 'credit' || (a.kind === 'draw' && best.score < 6)
  if (!routine && !(a.kind === 'play' && f && (regularAgenda(f) ||
      (spec(f).type === 'ice' && (a.server === 'new' || a.server?.startsWith('remote')))))) return best
  const candidates = starts(x, [best, ...options.filter(o => o.action !== a)])
  // Retain the incumbent and bound the costly risk checks on wide boards.
  candidates.sort((l, r) => Number(r.pick === best) - Number(l.pick === best) || r.pick.score - l.pick.score)
  let current: ScoringForecast | undefined, choice: { line: ScoringForecast; pick: Pick } | undefined
  for (const s of candidates.slice(0, 8)) {
    const line = forecast(s, agendas, review)
    if (!line) continue
    // Cash is a means to a score. If the same pair is already
    // funded, don't spend another click banking for it.
    if (s.pick !== best && s.pick.action.kind === 'credit' &&
        x.v.corp.credits >= line.rez + line.windows.reduce((n, w) => n + 3 + w.exposedCounters, 0)) continue
    if (s.pick === best && (!current || line.value > current.value)) current = line
    if (!choice || choice.line.value < line.value) choice = { line, pick: s.pick }
  }
  if (!choice || choice.pick === best || choice.line.value <= (current?.value ?? 0) + 0.15 ||
      choice.line.centralWin > (current?.centralWin ?? centralDanger(x)) + 0.05) return best
  return { ...choice.pick, score: best.score, reason: 'Prepare a funded scoring window while protecting the other agendas in HQ.' }
}

// An optional shuffle cannot improve an already closed HQ by burying
// the only pair that finishes in time. Re-evaluate the *remaining* hand
// after each pick so duplicates can still go back.
export function breaksFundedFinish(x: Context, hand: Face[], remove: Face) {
  const c = x.v.corp
  if (!x.opponent?.list || x.v.active !== 'corp' || x.v.run || x.roots.some(isAgenda) ||
      !regularAgenda(remove) || centralExposure(x, 'hq').hit) return false
  const agendas = hand.filter(regularAgenda)
  if (agendas.length < 2) return false
  const turns = preparedRunner(x, 2)
  let needed = false
  for (const room of x.v.servers) {
    if (!remote(room) || !room.ice.length || room.root.some(f => spec(f).type !== 'upgrade')) continue
    const guard = scoringDefense(turns, room, Infinity)
    if (!guard.stop) continue
    const rez = serverDefense(x, room, Infinity).paid
    for (const first of agendas) for (const second of agendas) {
      if (first === second) continue
      const windows = scoreSchedule(x, [first, second], rez)
      if (!windows.length || windows.at(-1)!.points < c.goal) continue
      if (windows.some(w => revealRisk(turns, room, w.agenda, guard, rez, w.exposedCounters) >= 0.5)) continue
      if (!windows.some(w => w.agenda === remove)) return false
      needed ||= windows.length === 2
    }
  }
  return needed
}
