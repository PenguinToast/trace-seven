import { validateFiredParents } from '../encounter.ts'
import { Interruption } from '../interruption.ts'
import { bidFunding } from '../cards/shared/events.ts'
import { validatePrintedRules } from '../cards/shared/printed.ts'
import { validateAllocation, type Allocation } from '../payments.ts'
import { checkInterruption, projectDecision, type Ability, type Activity, type Owner, type Position } from '../effects.ts'
import { decisionKind, type Choice } from '../decisionIdentity.ts'
import { abilitySource } from '../resources.ts'
import { restoreReaction } from '../reactions.ts'
import type { Match } from '../../engine.ts'
import { validateSelection, validateProgress } from './progressSchema.ts'
import { expect, record, shape, literal, string, cardAction, type Data } from './positionSchema.ts'

// The outermost entity is first. The leaf is always a real player
// selection. There is no address of the code to run after it.
type Active = Owner & { progress?: Data; control?: Data }
export type ResolutionState = {
  choice: Choice
  selection?: Data
  active?: Active[]
}

// A local parameter name is never a card role in the public schema.
const roles = { p: 'subject', q: 'chosenCard', t: 'affected', n: 'quantity', r: 'currentRun' }
function names(row: Data, saving: boolean) {
  for (const [local, role] of Object.entries(roles)) {
    const [from, to] = saving ? [local, role] : [role, local]
    if (Object.hasOwn(row, from)) {
      expect(!Object.hasOwn(row, to), 'duplicate card role')
      row[to] = row[from]
      delete row[from]
    }
  }
  return row
}

function validateEdges(game: Match, position: Position, loading: boolean) {
  const implied: string[][] = []
  for (let i = position.active.length - 1; i >= 0; i--)
    implied[i] = checkInterruption(new Interruption(game, position, i), loading)
  return implied
}

// Partial rules fixtures can check the same ownership and interruption
// contracts without claiming that their synthetic boards are saved matches.
export function validateInterruption(game: Match, position: Position, restored?: string[][]) {
  const { choice, selection, active } = position
  let plannedBreak = false
  for (const { owner, state, control } of active) {
    if ('mechanic' in owner) {
      const facts = state as Data
      if (owner.mechanic === 'priority' && facts.interrupt === 'planned-break') plannedBreak = true
      if (owner.mechanic === 'agenda' && facts.claiming === 'cost' ||
          owner.mechanic === 'play' && ['additional-cost', 'ability'].includes(facts.playing))
        expect(typeof control?.source === 'object' && control.source.card === facts.p, 'card attribution')
      if (control?.subroutine)
        expect(owner.mechanic === 'subroutine' && control.side === 'corp' &&
          control.subroutine.row === facts.row, 'firing subroutine')
    }
  }
  expect(game.hasBreakPlan === plannedBreak, 'break plan')
  validatePrintedRules(game, position)
  if (choice.choose === 'funding-source') validateAllocation(selection as Allocation, active.at(-1)?.owner)
  const implied = restored ?? validateEdges(game, position, false)
  validateFiredParents(game, position)
  return implied
}

export function validateBoundary(game: Match, position: Position, loading = false) {
  validateSelection(position.choice, position.selection)
  // Recover derived fields inside out, before checking the complete types.
  const restored = loading ? validateEdges(game, position, true) : undefined
  for (const { owner, state } of position.active) validateProgress(owner, state)
  return validateInterruption(game, position, restored)
}

export function saveResolution(game: Match, encode: (value: object) => Data): ResolutionState {
  const position = game.decisionState()
  const implied = validateBoundary(game, position)
  const { choice, selection, active } = position
  const result: ResolutionState = { choice, selection: names(encode(selection), true) }
  if (active.length) result.active = active.map(({ owner, state, control }, i) => {
    if ('mechanic' in owner) expect(owner.mechanic !== 'phase-analysis', 'analysis position')
    const progress = encode(state)
    for (const key of implied[i]) delete progress[key]
    return { ...owner, progress: names(progress, true), ...(control && { control: encode(control) }) }
  })
  if (choice.choose === 'funding-source' && bidFunding(active.at(-1))) delete result.selection!.payment
  // A later owner can reference a previously empty record.
  if (!Object.keys(result.selection!).length) delete result.selection
  for (const entry of result.active ?? []) if (!Object.keys(entry.progress!).length) delete entry.progress
  return result
}

const attribution = shape({}, {
  audience: literal('corp', 'runner', 'omni'), slot: string, action: cardAction,
  cost: literal('access', 'install', 'score', 'rez', 'expend', 'play', 'bank'),
})

function controlOf(row: Data, game: Match): Ability {
  record(row)
  expect(Object.keys(row).every(k => ['side', 'source', 'subroutine'].includes(k)), 'control')
  expect(row.side === undefined || row.side === 'corp' || row.side === 'runner', 'controller')
  if (typeof row.source === 'string') expect(abilitySource(row.source), 'source name')
  else if (row.source !== undefined) {
    record(row.source)
    const { card, ...visibility } = row.source
    expect(card?.uid && card.card && card.marks, 'source')
    attribution.read(visibility)
  }
  if (row.subroutine !== undefined) {
    record(row.subroutine)
    expect(Object.keys(row.subroutine).every(k => ['row','boosts','outerAdded','blocksSpend'].includes(k)), 'subroutine')
    expect([row.subroutine.outerAdded, row.subroutine.blocksSpend].every(v => v === true || v === undefined), 'subroutine scope')
  }
  return { ...row, g: game }
}

export function loadResolution(game: Match, state: ResolutionState, read: (row: Data) => any) {
  record(state)
  expect(Object.keys(state).every(k => ['choice','selection','active'].includes(k)), 'resolution')
  record(state.choice)
  const choice = decisionKind(state.choice)
  expect(Object.keys(state.choice).length === Object.keys(choice).length && typeof choice.choose === 'string', 'choice')
  if (state.active !== undefined) expect(Array.isArray(state.active) && state.active.length, 'active transactions')
  function decode(row?: Data) {
    if (row === undefined) return { g: game }
    record(row)
    expect(Object.keys(row).every(key => !key.startsWith('$') || key === '$id' || key === '$ref'), 'domain record')
    const value = read(row)
    record(value)
    if (row.$ref === undefined) {
      names(value, false)
      value.g = game
    }
    return value
  }
  const selection = decode(state.selection)
  const active = (state.active ?? []).map((entry): Activity => {
    record(entry)
    const { progress, control, ...owner } = entry
    expect(Object.keys(owner).length === 1 && ('card' in owner ? typeof owner.card === 'string' :
      typeof owner.mechanic === 'string' && owner.mechanic !== 'phase-analysis'), 'ability owner')
    const data = decode(progress)
    return { owner, state: data, control: control === undefined ? undefined : controlOf(read(control), game) }
  })
  const position: Position = { choice, selection, active }
  const terms = choice.choose === 'funding-source' && bidFunding(active.at(-1))
  if (terms) {
    expect(!Object.hasOwn(selection, 'payment'), 'duplicate bid funding')
    selection.payment = terms
  }
  validateBoundary(game, position, true)
  game.restoreActivities(position)
  for (const entity of active) restoreReaction(entity)
  return projectDecision(position)
}
