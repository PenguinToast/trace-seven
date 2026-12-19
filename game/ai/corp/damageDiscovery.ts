import { cardHints } from '../../registry.ts'
import type { DamageType, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { meatBonus, meatShield, operationHit } from '../historicalDamage.ts'
import { budget, quote, resources } from '../resources.ts'
import { type Budget, type Move, search } from '../search.ts'
import { counters, isAgenda, plan, printedScoreDamage, spec, threat, visitRig, type Pick } from '../shared.ts'
import { traceBoostNeeded } from '../trace.ts'
import { scoreSteps, type Progress } from './scoreSteps.ts'
import { damage } from './tactics.ts'

type Attack = Budget & Progress & { remaining: number; shield: number; traced: boolean }

export function damageDiscovery(x: Context, best: Pick, limit?: number): Pick {
  if (best.score >= 79) return best
  const { v } = x, { runner: r, corp: c } = v
  const eachScore = c.identity.suppressed ? 0 : cardHints[c.identity.id!]?.scoreDamage?.base ?? 0
  const canHit = (f: Face) => {
    const h = cardHints[f.id!]
    return h?.tagDamage?.type || h?.directDamage || h?.successDamage ||
      isAgenda(f) && (eachScore || printedScoreDamage(v, f.id!, 1))
  }
  if (!c.hand.some(canHit) && !c.scored.some(f => cardHints[f.id!]?.directDamage) && !x.roots.some(canHit)) return best

  let avoidsTags = false, unknownShield = false
  visitRig(v, f => {
    if (f.suppressed || f.facedown) return
    const h = cardHints[f.id!]
    if (h?.beforeTag) avoidsTags = true
    if (h?.beforeDamage && !h.preventRunNetWithPower && (!h.meatShield || h.meatShield.mixed)) unknownShield = true
  })
  if (unknownShield) return best
  const start: Attack = { ...budget(x), tags: r.tags ?? 0, remaining: r.hand.length, shield: meatShield(v), traced: false,
    need: 0, installed: false, next: false, locked: false, spent: 0 }
  const bonus = meatBonus(v)
  const moves: Move<Attack>[] = []
  let possible = 0, canTag = !!start.tags, needsTag = true

  function hit(s: Attack, n: number, type: DamageType): Attack {
    const meat = type === 'meat'
    const amount = n + (meat ? bonus : 0)
    const blocked = meat ? Math.min(s.shield, amount) : 0
    return { ...s, remaining: s.remaining - amount + blocked, shield: s.shield - blocked }
  }

  for (const f of c.hand) {
    const id = f.id!, h = cardHints[id]
    if (!h || spec(f).type !== 'operation' || spec(f).subtypes.includes('terminal')) continue
    const tagged = h.tagDamage, direct = h.directDamage, response = h.successDamage, give = h.giveTags
    const tags = give?.base ?? Number((h.avoidSuccessTag ?? 0) > r.credits)
    if (!(tagged?.type || direct || response || tags && !avoidsTags)) continue
    if (response && (r.credits >= response.preventCost || threat(v) < response.threat)) continue
    const minimum = tagged?.minimum ?? Number(!!tagged || !!give?.requiresTag || !!direct?.requiresTag)
    const { action, clicks, cost } = quote(x, f)
    // Tags can unlock plays. Other restrictions (such as a run last
    // turn) require a live offer. Don't invent an unavailable target.
    if (!action && (!minimum || start.tags >= minimum && start.clicks >= clicks && start.credits >= cost)) continue
    const trace = give?.trace
    const price = cost + (trace === undefined ? 0 : traceBoostNeeded(v, trace))
    const base = direct?.base ?? response?.damage ?? 0
    const type = direct?.type ?? tagged?.type ?? 'meat'
    if (tags && !minimum) canTag = true
    if (base && !minimum) needsTag = false
    if (base || tagged) possible += (tagged?.max ?? base) + (type === 'meat' ? bonus : 0)
    moves.push({ label: id, source: f.uid, action, step(s) {
      if (s.tags < minimum || s.clicks < clicks || s.credits < price || trace !== undefined && s.traced) return
      const next = { ...s, clicks: s.clicks - clicks, credits: s.credits - price, grip: s.grip - 1,
        tags: s.tags + tags - Number(!!tagged?.spendsTag), traced: s.traced || trace !== undefined }
      const n = tagged ? operationHit(id, s.tags) : base
      return n ? hit(next, n, type) : next
    } })
  }

  for (const f of [...c.scored, ...x.roots]) {
    const h = cardHints[f.id!]?.directDamage
    if (!h || f.suppressed || !c.scored.includes(f) && !f.rezzed) continue
    const action = v.actions.find(a => a.card === f.uid && a.kind === 'ability')
    if (!action && !(h.requiresTag && !start.tags)) continue
    possible += h.repeatable ? Infinity : h.base + (h.type === 'meat' ? bonus : 0)
    if (!h.requiresTag) needsTag = false
    moves.push({ label: f.id!, source: h.repeatable ? undefined : f.uid, action, step(s) {
      if (h.requiresTag && !s.tags) return
      return hit({ ...s, clicks: s.clicks - 1 }, h.base, h.type)
    } })
  }
  if (!avoidsTags) for (const action of v.actions) {
    const h = cardHints[action.id!]?.giveTags
    if (!h?.power || action.kind !== 'ability') continue
    canTag = true
    for (let i = 0; i < Math.min(8, counters(x.face(action.card), 'power')); i++)
      moves.push({ source: action.card + '/' + i, label: action.id!, action, step: s => ({ ...s, tags: s.tags + h.base }) })
  }

  let income: Move<Attack>[] | undefined
  function finish(initial: Attack, extra: Move<Attack>[] = []): Pick | undefined {
    income ??= resources<Attack>(x, s => s.remaining)
    const line = search(initial, moves.concat(extra, income), s => s.remaining < 0 ? 79 : undefined, limit)
    if (line) return { ...plan(line.value, damage), action: line.action, sequence: line.action === best.action ? undefined : line.path }
  }
  if (possible > start.remaining && (!needsTag || canTag)) {
    const finishNow = finish(start)
    if (finishNow) return finishNow
  }

  // Track one scoring target at a time. An operation or stored counter
  // consumed to finish the agenda cannot be used again to fund a hit.
  const accelerates = c.hand.some(f => cardHints[f.id!]?.gainClicks || cardHints[f.id!]?.placeCounters) ||
    c.scored.some(f => counters(f, 'agenda') && cardHints[f.id!]?.agendaAction)
  for (const f of [...x.roots, ...c.hand]) {
    const id = f.id!, h = cardHints[id]
    if (!isAgenda(f) || h?.scoreTrashInstalled || h?.psi || h?.advancement) continue
    const max = printedScoreDamage(v, id, 1), tags = avoidsTags ? 0 : h?.giveTags?.base ?? 0
    if (!max && !tags && !eachScore) continue
    const type = h?.scoreDamage?.type ?? h?.tagDamage?.type ?? 'net'
    const onScore = eachScore + max + (max && type === 'meat' ? bonus : 0)
    if (possible + onScore <= start.remaining || (!canTag && needsTag && !tags && onScore <= start.remaining)) continue
    const steps = scoreSteps<Attack>(x, f)
    if (!steps) continue
    const { need, installed } = steps.progress
    if (!accelerates && Math.max(0, need) + Number(!installed) + Number(onScore <= start.remaining) > c.clicks) continue
    const action = v.actions.find(a => a.card === f.uid && a.kind === 'score')
    if (installed && need <= 0 && !action) continue
    steps.moves.push({ label: 'score ' + id, source: 'score/' + f.uid, action, step(s) {
      if (!s.installed || s.need > 0) return
      const next = { ...s, remaining: s.remaining - eachScore,
        tags: s.tags + (s.tags && h?.giveTags?.ifUntagged ? 0 : tags) }
      const amount = printedScoreDamage(v, id, s.tags)
      return amount ? hit(next, amount, type) : next
    } })
    const win = finish({ ...start, ...steps.progress }, steps.moves)
    if (win) return win
  }
  return best
}
