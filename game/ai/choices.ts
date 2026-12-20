import { currentIntent, installAnswer } from './intent.ts'
import { baseDesign } from '../reboot.ts'
import { cardHints } from '../registry.ts'
import { isDeclineRestMode } from '../engine/gameplayMessages.ts'
import { optionalRun, runnerOptional } from './runner/optional.ts'
import { corpOptional } from './corp/optional.ts'
import { cards, historicalIds } from '../catalog.ts'
import { cashEvents, corpTraits, engineCards, runnerTraits } from './traits.ts'
import { nexus } from './trace.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { corpChoice } from './corp/choices.ts'
import { printedChoice } from './printedChoice.ts'
import { classes, iceEffects, price } from './encounters.ts'
import { missionChoice } from './runner/mission.ts'
import { runnerChoice } from './runner/choices.ts'
import { breakerValue } from './runner/cards.ts'
import { run } from './runner/runs.ts'
import { accessDamage, ambushBuffer } from './runner/targets.ts'
import { counters, has, isAgenda, left, plan, type Plan, remote, runServer, skip } from './shared.ts'

function retain(x: Context, id: string) {
  if (cards[id]?.type === 'agenda') return 18
  if (x.v.heist?.job === 'hq' && id === 'jeitinho') return 8
  if (has(x.v.rig, id)) return 0
  if (x.hard && (id === 'retribution' || id === 'public_trail')) return 6
  if (classes[id]) return Math.max(1, breakerValue(x, id))
  if (historicalIds.has(baseDesign(id)) || cards[id]?.designer === 'reboot') {
    const hint = cardHints[id]
    if (engineCards.has(baseDesign(id)) || cashEvents.has(baseDesign(id)) || hint?.findBreaker || hint?.access ||
        corpTraits.fastAdvance.has(id) || corpTraits.tagPayoff.has(id)) return 7
    if (hint?.refill || runnerTraits.income.has(id) || corpTraits.income.has(id)) return 5
  }
  if (
    [
      'sure_gamble',
      'hedge_fund',
      'seamless_launch',
      'telework_contract',
      'mutual_favor',
      'conduit',
      'hansei_review',
    ].includes(id)
  )
    return 7
  return cards[id]?.type === 'ice' ? 3 : 2
}
export function choice(x: Context, a: Action, f?: Face): Plan {
  if (!f?.selected && installAnswer(x, a))
    return plan(200, 'Stop the dangerous subroutines using the available counters or credits.')
  if (isDeclineRestMode(a.mode)) {
    // Prefer individual decisions in order pickers, Archives and older
    // confirmations. Rate a sole joint decline like the answer it replaces.
    const { actions, focus, reaction } = x.v
    if (!a.id || a.id !== focus?.id || reaction?.ordering ||
        actions.some(o => o.answer === false || o.mode === 'decline')) return skip
    const use = actions.find(o => o.answer || o.pickPurpose === 'mode')
    if (!use) return skip
    return choice(x, { ...a, id: undefined, pickPurpose: use.pickPurpose,
      mode: use.answer ? undefined : 'decline', answer: use.answer ? false : undefined })
  }
  const suggested = x.v.funding?.sources.find(s => s.assigned == null)?.suggested
  if (suggested !== undefined && typeof a.mode === 'number')
    return plan(a.mode === suggested ? 10 : 0, 'Choose credit sources')
  if (!a.trigger && !f?.selected && x.v.focus?.id) {
    const result = printedChoice(x, a, f)
    if (result) return result
  }
  // Other prompts can focus a target instead of the source, including
  // a reveal or a toll on a run initiated by the same card.
  if (a.answer !== undefined && a.pickPurpose === 'accessLimit')
    return plan(a.answer ? -1 : 10, 'Decline an extra access that can’t lead to a steal or a trash.')
  if (x.v.accessing?.id === 'toshiyuki_sakai') {
    const site = x.server(x.v.accessing.from)
    if (x.v.side === 'corp' && x.v.focus?.id === 'toshiyuki_sakai' && a.kind === 'select' && f?.id) {
      // The new card inherits the counters and can be accessed immediately.
      if (isAgenda(f) || f.id === 'toshiyuki_sakai') return skip
      const hit = accessDamage(x, f.id, x.face(x.v.focus.uid) ?? x.v.focus)
      if (hit || cards[f.id]?.subtypes.includes('ambush'))
        return plan(10 + Math.min(12, hit), 'Set an ambush on a plausible scoring server.')
      return plan(4, 'Keep agendas out of vulnerable servers and Archives.')
    }
    if (x.v.side === 'runner' && site && !x.v.focus && a.answer !== undefined) {
      const repeated = x.m.sakaiAccess === site.id && !site.root.some(isAgenda)
      if (repeated || ambushBuffer(x, site) > x.v.runner.hand.length)
        return plan(a.answer ? -1 : 10, 'Decline this optional effect.')
      return plan(a.answer ? 10 : 0, 'Several accesses in one breach improve your chance of finding an agenda.')
    }
  }
  if (x.v.side === 'runner' && a.answer !== undefined && !a.pickPurpose && !x.v.accessing &&
      x.v.corp.other.some(t => t.id === 'hangeki' && t.otherZone === 'resolving')) {
    // The Corp chose this card. Only its counters may be public.
    const target = x.face(x.v.focus?.uid)
    const site = x.v.servers.find(s => target && s.root.includes(target))
    const hit = target?.id ? accessDamage(x, target.id, target) : ambushBuffer(x, site)
    if (hit > x.v.runner.hand.length)
      return plan(a.answer ? -1 : 10, 'Decline this optional effect.')
  }
  if (a.answer !== undefined && x.v.focus?.id) {
    const id = x.v.focus.id, hint = cardHints[id]
    if (id === 'security_nexus' && x.v.side === 'runner')
      return plan(a.answer === nexus(x) ? 8 : 0, 'Compare the cost of the trace with breaking this ice.')
    let value: Plan | undefined
    if (a.pickPurpose === 'run' && hint?.optionalRun && x.v.side === 'runner')
      value = optionalRun(x, id, hint.optionalRun)
    if (a.pickPurpose === 'optional' && hint?.optional)
      value = x.v.side === 'corp' ? corpOptional(x, hint.optional) : runnerOptional(x, hint.optional)
    if (value) return a.answer ? value : plan(0, value.reason)
  }
  if (x.v.side === 'corp') {
    if (a.cardPick && a.id) {
      const name = nameCard(x, a.id)
      if (name) return name
    }
    const result = corpChoice(x, a, f)
    if (result) return result
  }
  const { v, m } = x
  const source = v.focus?.id
  const id = f?.id ?? a.id ?? ''
  if (x.hard && v.side === 'runner' && source === 'trick_shot' && v.run?.server === 'rd') {
    // The R&D run still exists while Trick Shot offers another run.
    // Compare real remote targets, including the option to skip all of them.
    const next = { ...x, v: { ...v, run: undefined } }
    if (a.answer !== undefined) {
      const useful = v.servers.some(s => remote(s) && run(next, s, source).score > 0)
      return plan(a.answer === useful ? 10 : 0, useful
        ? 'Spend the remaining Trick Shot credits on a worthwhile remote.'
        : 'Skip the second run. No remote is worth the risk.')
    }
    const server = x.server(runServer(a))
    if (server) return run(next, server, source)
  }
  if (v.side === 'runner' && !v.run) {
    const target = a.pickPurpose === 'targetServer' && typeof a.mode === 'string' ? a.mode : runServer(a)
    const s = x.server(target)
    if (x.hard && s && source === 'tsakhia_bankhar_gantulga') {
      const outer = s.ice.at(-1)
      if (!outer) return skip
      // A blind assignment can turn even harmless subroutines into lethal
      // damage. Only opt in when the grip can take the hit. Evaluate the
      // resulting route, including ice we normally cannot pass.
      const hits = outer.rezzed ? iceEffects(outer, s).length : 3
      if (v.runner.hand.length < hits || (outer.rezzed && price(x, outer, s) <= 1)) return skip
      return run({ ...x, m: { ...m, bankhar: s.id } }, s)
    }
    if (s) {
      const line = run(x, s, source ?? m.runCard)
      // The bank or board may have changed during payment. Only
      // prefer the original target when the live forecasts agree.
      if (line.score > 0 && currentIntent(x)?.server === s.id)
        return { ...line, score: line.score + 0.001 }
      return line
    }
  }
  if (a.pickPurpose === 'replace' && a.mode === 'decline')
    return plan(30, 'Keep the cards already installed.')
  if (f?.selected) return skip
  if (v.side === 'runner') {
    const value = (v.mission && missionChoice(x, a, f)) ?? runnerChoice(x, a, f)
    if (value) return value
  }
  if (a.mode === 'decline') return plan(0.7, 'Decline this optional effect.')
  const starter = starterChoice(x, a, id, f)
  if (starter) return starter
  if (v.side === 'corp' && cards[id]?.side === 'runner')
    return plan(
      id === 'conduit' || classes[id] ? 9 : 5,
      'Remove a tool the Runner would otherwise use every turn.',
    )
  if (
    id &&
    (a.kind === 'discard' ||
      a.pickPurpose === 'discard' || a.pickPurpose === 'trash' ||
      source === 'hansei_review')
  ) {
    const duplicates = v[v.side].hand.filter((g) => g.id === id).length > 1
    return plan(
      21 - retain(x, id) + (duplicates ? 2 : 0),
      'Keep agendas, income and tools you have no other copy of.',
    )
  }
  if (id === 'overclock')
    return plan(8, 'Use temporary hosted credits before your own pool.')
  if (a.answer === false || a.mode === 'done') return plan(-0.5, 'Finish the selection.')
  if (a.answer) return { ...plan(5, 'Use the optional effect this card offers.'), genericYes: true }
  return plan(1, 'Resolve this effect to continue play.')
}

// These prompts offer the entire card pool, including cards absent
// from the match. Only fixed Hard knows the registered opposing list.
function nameCard(x: Context, id: string) {
  const { v, opponent } = x, source = baseDesign(v.focus?.id ?? '')
  const hint = cardHints[v.focus?.id ?? '']
  if (hint?.boardEffect === 'recoverCopies') {
    const copies = v.corp.discard.filter(f => f.id === id).length
    return plan(copies ? copies * retain(x, id) : 0, 'Keep agendas, income and tools you have no other copy of.')
  }
  const tax = hint?.namePlayTax || hint?.namePlayReward
  if (!tax && source !== 'ark_lockdown' && source !== 'salems_hospitality' &&
    source !== 'complete_image') return
  if (cards[id]?.side !== 'runner' || cards[id].type === 'identity')
    return plan(-20, 'Name a card the Runner is likely to hold or play.')
  const tool = classes[id] || cardHints[id]?.access || cashEvents.has(id) || engineCards.has(id)
  if (source === 'ark_lockdown') {
    const copies = v.runner.discard.filter(f => f.id === id).length
    return plan(copies ? copies + (tool ? 3 : 0) : 0, 'Remove a useful card from the heap.')
  }
  const held = opponent?.held?.includes(id) || has(v.runner.hand, id)
  const copies = opponent?.list ? opponent.possible(id)
    : id === 'sure_gamble' ? 3 : opponent?.seen[id] ? 2 : 0
  const redundant = tax && has(v.rig, id)
  return plan((held ? 10 : 0) + copies + (tool ? 0.5 : 0) - (redundant ? 2 : 0),
    'Name a card the Runner is likely to hold or play.')
}

// Fallbacks shared by starter decks. Keep these below access and
// subroutine priorities but ahead of general discard and yes/no choices.
function starterChoice(x: Context, a: Action, id: string, f?: Face): Plan | undefined {
  const { v } = x
  const r = v.runner
  const source = v.focus?.id
  if (source === 'wildcat_strike') return plan(a.mode === 'draw' ? 3 : 1, 'Deny the Runner immediate income.')
  if (source === 'seamless_launch' && f)
    return isAgenda(f) && left(f) > 0
      ? plan(left(f) >= 2 ? 16 : 15, 'Advance the agenda you want to score this turn.')
      : skip
  if (source === 'mutual_favor' && classes[id])
    return plan(
      14 + breakerValue(x, id) - (!x.easy && has(r.hand, id) ? 10 : 0),
      'Find a breaker for the ice you have seen.',
    )
  if (source === 'tree_line' && id === 'pharos' && counters(f) < 3)
    return plan(18, 'Pharos gains five strength at three advancement counters.')
  if (source === 'send_a_message' && cards[id]?.type === 'ice')
    return plan(5 + (cards[id].cost ?? 0), 'Take the most expensive rez for free.')
}
