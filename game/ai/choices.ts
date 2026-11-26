import { cards } from '../catalog.ts'
import type { Action, Face } from '../types.ts'
import type { Context } from './context.ts'
import { corpChoice } from './corp/choices.ts'
import { classes } from './encounters.ts'
import { missionChoice } from './runner/mission.ts'
import { runnerChoice } from './runner/choices.ts'
import { breakerValue } from './runner/cards.ts'
import { run } from './runner/runs.ts'
import { counters, has, isAgenda, plan, type Plan, skip } from './shared.ts'

function retain(x: Context, id: string) {
  if (cards[id]?.type === 'agenda') return 18
  if (has(x.v.rig, id)) return 0
  if (x.hard && (id === 'retribution' || id === 'public_trail')) return 6
  if (classes[id]) return Math.max(1, breakerValue(x, id))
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
  if (x.v.side === 'corp') {
    const result = corpChoice(x, a, f)
    if (result) return result
  }
  const { v, m } = x
  const r = v.runner
  const source = v.focus?.id
  const label = a.label.toLowerCase(),
    prompt = (v.prompt ?? '').toLowerCase()
  const id = f?.id ?? a.id ?? ''
  const s = x.server(a.server ?? a.label)
  if (s && v.side === 'runner' && !v.run) return run(x, s, source ?? m.runCard)
  if (/trash an existing/.test(prompt) && label === 'decline')
    return plan(15, 'Keep your existing defenses in place.')
  if (f?.selected) return skip
  if (v.side === 'runner') {
    const value = (v.mission && missionChoice(x, a, f)) ?? runnerChoice(x, a, f)
    if (value) return value
  }
  if (/steal/i.test(label)) return plan(25, 'Stealing this agenda adds its points to your score.')
  if (/jack out/i.test(prompt) || source === 'karuna') {
    const jack = /jack out|^yes/.test(label)
    return plan(
      jack === (r.hand.length < (x.hard ? 2 : 3)) ? 12 : 1,
      jack ? 'Leave before suffering more damage.' : 'You have cards to spare for another subroutine.',
    )
  }
  if (v.side === 'runner' && v.run && /trash/.test(label) && !/do not|don.t/.test(label)) {
    const valuable =
      source === 'manegarm_skunkworks' || source === 'nico_campaign' || source === 'regolith_mining_license'
    const afford = m.runCard === 'overclock' || r.credits >= (valuable ? 3 : 6)
    return plan(afford ? 8 : -1, 'Trashing an accessed asset or upgrade denies the Corp its future use.')
  }
  if (/no action|leave|decline/.test(label)) return plan(0.7, 'Save the credits for another run.')
  if (/end the run/.test(label)) {
    const breakIt = /break/.test(prompt) || source === 'bran_1_0'
    return plan(breakIt ? 12 : -2, 'Prioritize end-the-run subroutines when you cannot break them all.')
  }
  if (v.side === 'runner' && /spend .*click|pay 5/.test(label))
    return plan(
      /click/.test(label) && r.credits <= 8 ? 9 : 7,
      'Pay this upgrade’s cost to reach the cards behind it.',
    )
  if (v.side === 'runner' && /take.*tag|pay 8|pay 4/.test(label)) {
    const accept = r.clicks > 0 || (r.credits < 10 && !has(v.rig, 'telework_contract'))
    return plan(/tag/.test(label) === accept ? 8 : 4, 'A tag costs one click and two credits to remove later.')
  }
  const starter = starterChoice(x, label, id, f)
  if (starter) return starter
  if (v.side === 'corp' && cards[id]?.side === 'runner')
    return plan(
      id === 'conduit' || classes[id] ? 9 : 5,
      'Remove a tool the Runner would otherwise use every turn.',
    )
  if (
    id &&
    (a.kind === 'discard' ||
      /discard|trash.*(grip|hq|hand|program)|memory/.test(prompt) ||
      source === 'hansei_review')
  ) {
    const duplicates = v[v.side].hand.filter((g) => g.id === id).length > 1
    return plan(
      21 - retain(x, id) + (duplicates ? 2 : 0),
      'Keep agendas, income and tools you have no other copy of.',
    )
  }
  if (id === 'overclock' || /overclock/.test(label))
    return plan(8, 'Use temporary hosted credits before your own pool.')
  if (/^cancel|^no$|^skip|^done/.test(label)) return plan(-0.5, 'Finish the selection.')
  if (/^yes/.test(label)) return plan(5, 'Use the optional effect this card offers.')
  return plan(1, 'Resolve this effect to continue play.')
}

// Fallbacks shared by starter decks. Keep these below access and
// subroutine priorities but ahead of general discard and yes/no choices.
function starterChoice(x: Context, label: string, id: string, f?: Face): Plan | undefined {
  const { v } = x
  const { runner: r, corp: c } = v
  const source = v.focus?.id
  if (source === 'wildcat_strike') return plan(/draw/.test(label) ? 3 : 1, 'Deny the Runner immediate income.')
  if (source === 'superconducting_hub' && c.deck < 3 && /^yes|draw/.test(label)) return skip
  if (source === 'seamless_launch' && f)
    return isAgenda(f) ? plan(16, 'Advance the agenda you want to score this turn.') : skip
  if (source === 'mutual_favor' && classes[id])
    return plan(
      14 + breakerValue(x, id) - (!x.easy && has(r.hand, id) ? 10 : 0),
      'Find a breaker for the ice you have seen.',
    )
  if (source === 'tree_line' && id === 'pharos' && counters(f) < 3)
    return plan(18, 'Pharos gains five strength at three advancement counters.')
  if (source === 'send_a_message' && cards[id]?.type === 'ice')
    return plan(5 + (cards[id].cost ?? 0), 'Take the most expensive rez for free.')
  if (source === 'bran_1_0' && v.side === 'corp' && cards[id]?.type === 'ice')
    return plan(
      8 + Math.min(0, c.credits - (cards[id].cost ?? 0)),
      'Install another layer of defense without a click.',
    )
}
