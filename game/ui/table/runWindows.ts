import { msg, serverName } from '../../engine/messages.ts'
import type { Action, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { runEndingOnPass } from '../../decisionLabels.ts'
import { titleMessage } from '../cards/names.ts'
import type { board } from './board.ts'
import { breakerPairs } from './breakerPairs.ts'

// At jack out, position still counts the ice just passed. Servers list
// their ice from the inside out.
export function movementDestination(v: View, withShortcut: boolean) {
  const run = v.run
  const site = run && v.servers.find(s => s.id === run.server)
  if (!site) return
  if (run.position <= 1) {
    const server = serverName(site.label)
    return {
      server,
      heading: msg('Last chance to jack out before {0}', server),
      pass: msg('Pass once at {0}', server),
    }
  }
  const next = site.ice[run.position - 2]
  if (!next) return
  const name = next.rezzed && next.id ? titleMessage(next) : undefined
  // The shortcut already describes the next ice. Use the heading for
  // the ice just passed, unless a move or redirect invalidated its position.
  const past = site.ice[run.position - 1]
  const heading = !withShortcut ? msg('Next · {0}', name ?? msg('Unrezzed ice'))
    : run.phase !== 'movement' || run.traversal?.iceAhead !== run.position - 1 || !past || past.uid !== run.ice
    ? msg('Before jack out')
    : past.rezzed && past.id ? msg('Passed {0}', titleMessage(past)) : msg('Passed ice')
  return {
    heading,
    pass: name ? msg('Next · Encounter {0}', name) : msg('Pause if the Corp rezzes the next ice'),
  }
}

// The engine names the play that opened a Smart window. Other legal
// abilities (including ones the player usually skips) remain available.
export function runWindow(v: View, menu: ReturnType<typeof board>, fires: boolean) {
  if (!v.pause || !v.run || !v.window) return
  const { reason, key } = v.pause
  const plays = v.actions.filter(a => a.kind !== 'continue')
  const site = v.servers.find(s => s.id === v.run?.server)
  const rootRez = (a: Action) => a.kind === 'rez' && site?.root.some(f => f.uid === a.card)
  const source = key && plays.find(a => a.key === key)
  // A pump for the wrong ice, an install or a credit ability can all be
  // legal while there is no way to break a subroutine with one command.
  const noBreak = fires && v.side === 'runner' &&
    !plays.some(a => a.breakCount || a.breakQuote || a.dynamic === 'auto-pump-and-break')
  const heading = reason === 'held' ? 'Pause next' : reason === 'always' ? 'Always pause'
    : reason === 'able' ? 'If able' : noBreak ? 'No break right now' : undefined
  if (noBreak) {
    // Keep the consequence readable even when the rig is offscreen.
    // Review the other cards from the panel, once per physical copy.
    const tools = plays.filter(a => !a.secondary && menu.cards.has(a))
    return {
      heading, noBreak,
      source: tools.length === 1 ? tools[0] : undefined,
      tools: tools.length > 1 ? [...new Set(tools.map(a => menu.cards.get(a)!))] : undefined,
      cue: !plays.some(a => !a.secondary) ? msg('Unbroken subroutines fire in order.') : undefined,
    }
  }
  if (source && menu.cards.has(source)) return { heading, source }
  if (v.side === 'corp') {
    if (v.run.phase === 'approach-ice') {
      const ice = site?.ice.find(f => f.uid === v.run?.ice)
      if (ice && !ice.rezzed) {
        const rez = plays.find(a => a.kind === 'rez' && a.card === ice.uid)
        const cue = msg(rez ? 'Select the ice to rez it. Otherwise the Runner passes it.'
          : v.pickHint ? 'The Runner sees the usual pause. Passing keeps the ice facedown.'
          : 'No legal rez. The Runner sees the usual pause. Passing keeps the ice facedown.')
        return { heading, cue, attention: rez }
      }
    }
    if (v.run.phase === 'approach-server' && site?.root.some(f => f.facedown)) {
      const here = plays.filter(rootRez)
      const cue = here.length ? msg('You can rez in {0} before the Runner arrives.', serverName(site.label))
        : msg('Nothing to rez here. This pause keeps the card type secret.')
      return { heading, cue, attention: here[0] }
    }
  }
  if (!plays.length && heading) return { heading, cue: msg('No abilities available here.') }
  return { heading }
}

// Do not consult private prompts, legal actions, or unrevealed card names.
// A pass-only Corp stop must look just like a real rez opportunity.
export function waitingOnRun(v: View) {
  const r = v.run
  if (!r) return
  const ending = runEndingOnPass(v)
  if (ending) return ending
  if (v.phase === 'access') return 'Resolving access'
  if (v.phase === 'choice') {
    switch (r.phase) {
      case 'initiation': return 'Resolving a run-start effect'
      case 'approach-ice': return 'Resolving an effect before the encounter'
      case 'encounter-ice': return 'Resolving an encounter effect'
      case 'movement': return 'Resolving a movement effect'
      case 'approach-server': return 'Resolving a server approach effect'
      case 'success': return 'Resolving a successful-run effect'
      case 'access': return 'Resolving an access effect'
      case 'breach': return 'Resolving the breach'
      case 'run-end': return 'Resolving a run-end effect'
    }
  }
  switch (v.window) {
    case 'initiation': return 'Responding as the run begins'
    case 'movement': return 'Responding before the jack-out decision'
    case 'inward': return 'Responding before the next ice'
    case 'approach-server': return r.phase === 'approach-server' ? 'Responding before server effects' : undefined
    case 'approach-ice': {
      const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === r.ice)
      if (!ice || r.phase !== 'approach-ice') return
      return v.decision === 'corp' && !ice.rezzed ? 'Deciding whether to rez the ice'
        : ice.rezzed ? 'Responding before the encounter' : 'Responding before the rez decision'
    }
    case 'encounter-ice':
      if (r.phase === 'encounter-ice') {
        const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === r.ice)
        if (!ice?.subs?.some(s => !s.broken && !s.fired)) return 'Responding before the encounter ends'
        return v.decision === 'runner' ? 'Choosing how to face the ice' : 'Responding before subroutines fire'
      }
  }
}

// Printed subtype describes the tool, without promising a break (cost,
// strength, restrictions and changing ice types all still matter).
export function programRole(id: string) {
  const types = cards[id]?.subtypes
  if (!types?.includes('icebreaker')) return
  return types.filter(t => ['fracter', 'decoder', 'killer', 'ai'].includes(t)).join(' · ') || 'icebreaker'
}

export function matchingTypes(id: string, iceTypes?: string[]) {
  return breakerPairs
    .filter(pair => iceTypes?.includes(pair.ice) && cards[id]?.subtypes.includes(pair.type))
    .map(pair => pair.ice).join(' / ')
}
