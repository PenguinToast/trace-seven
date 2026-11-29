import { cards } from '../../catalog.ts'
import { privateBoard } from '../../server/model.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

// Synthetic positions, ordinary engine continuations. Put each card beside
// real alternatives so a stale handle or a click on the wrong slot fails.
export function deal(id) {
  const card = cards[id]
  const { side } = card
  const g = fixture()
  g.turn = 3
  g.serial = side === 'corp' ? 5 : 6
  g.active = side
  g.corp.clicks = 3
  for (const k of ['scoredOlder', 'lastSuccess', 'lastSteal', 'steal', 'success:hq', 'success:rd', 'success:archives'])
    g.flags[k] = 1
  g.flags.scoredPoints = 2
  g.runner.points = g.runner.extraPoints = 4
  if (side === 'corp') g.runner.tags = 2
  put(g, 'palisade', 'archives')
  rez(g, 'whitespace', 'hq')
  put(g, 'nico_campaign', 'new').installed--
  put(g, 'cleaver')
  put(g, 'smartware_distributor')
  put(g, 'dzmz_optimizer')
  add(g, 'offworld_office')
  add(g, 'hedge_fund')
  add(g, 'carmen', 'discard')
  add(g, 'sure_gamble')
  add(g, 'unity')
  add(g, 'jailbreak')
  const identity = card.type === 'identity'
  const target = identity ? Object.assign(g[side].identity, { id, card }) : add(g, id)
  if (!identity) add(g, side === 'corp' ? 'tithe' : 'creative_commission')
  // Terminal operations close the phase even if the player has clicks left.
  g.program = (function* () {
    yield* g.actionPhase(side, g[side])
    yield* g.endTurn(side, g[side])
    yield* g.beginTurn(g.active, g[g.active])
    yield* g.actionPhase(g.active, g[g.active])
  })()
  g.next()
  const view = privateBoard(g.project(side), side)
  const choices = view.actions.filter(a => a.card === target.uid && (identity || a.kind === 'play'))
  return { target, g, choices, view }
}

function project(g) {
  const side = g.project('runner').decision
  return privateBoard(g.project(side), side)
}

// Set up the next relevant window after a play. All hands, restrictions,
// costs and options still come from the engine, including score vs advance.
export function follow(g, target) {
  const { type, side, subtypes } = target.card
  let view = project(g)
  if (view.phase === 'choice') return { view, path: 'choice' }
  if (target.zone !== 'installed') return
  let kind
  if (type === 'agenda') {
    target.installed--
    target.counters.advancement = g.advancement(target)
    g.program = g.actionPhase('corp', g.corp)
    g.next()
    kind = 'score'
  } else if (type === 'ice' || subtypes.includes('icebreaker')) {
    g.active = 'runner'
    g.flags.actionPhase = 0
    if (target.id === 'bloop') rez(g, 'wave', 'rd')
    const defender = subtypes.includes('killer') ? 'tithe' :
      subtypes.includes('decoder') ? 'whitespace' :
      ['corsair', 'propeller', 'audrey_v2', 'tunnel_vision', 'matryoshka'].includes(target.id) ? 'echo' : 'palisade'
    const ice = type === 'ice' ? target : target.id === 'slap_vandal' ? target.host :
      rez(g, defender, target.host?.server ?? 'rd')
    // Supply the ability's prerequisites, including a virus, hosted copy
    // or mark. Both trojan breakers were installed by choosing a host.
    if (target.id === 'audrey_v2') target.counters.virus = 1
    if (target.id === 'matryoshka') g.host(target, add(g, target.id))
    if (target.id === 'tunnel_vision') g.flags['mark:' + ice.server] = 1
    if (target.id === 'umbrella') put(g, 'botulus', undefined, d =>
      Math.max(0, d.options.findIndex(o => o.card === ice.uid)))
    g.program = g.makeRun(ice.server)
    g.next()
    kind = type === 'ice' ? 'rez' : 'dynamic-ability'
    // Advance to the relevant window without spending on unrelated abilities.
    for (let i = 0; i < 12; i++) {
      view = project(g)
      if (view.actions.some(a => a.card === target.uid && a.kind === kind) ||
          view.phase === 'encounter-ice') break
      const pass = view.actions.find(a => a.kind === 'continue')
      if (!pass) break
      g.apply(view.side, pass.key)
    }
  } else kind = side === 'corp' ? 'rez' : 'ability'
  view = project(g)
  const breaker = subtypes.includes('icebreaker')
  const actions = view.actions.filter(a => a.card === target.uid && (a.kind === kind || breaker && a.kind === 'ability'))
  const action = actions.find(a => a.dynamic === 'auto-pump-and-break') ??
    actions.find(a => a.breakCount) ?? actions[0]
  if (action) return { view, action, path: breaker ? 'breaker' : kind }
}
