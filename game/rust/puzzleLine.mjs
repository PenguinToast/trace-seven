// Offline audit bridge only. The native editor resolves every authored
// command, including aliases and private options. On a new socket only the
// live seat can supply the key and the handles for the same public action.
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import { native } from './rules/driver.mjs'
import { positionCopies } from '../puzzles/locations.ts'
import { bundlePlan } from '../puzzles/bundle.ts'
import { orderedFundingPlan } from '../engine/fundingPlan.ts'
import { pauseSettings, timingMode, toggleFunding } from '../engine/timing.ts'

const traces = new Map()
const request = (puzzle, branch) => JSON.stringify([puzzle, branch])

// Run the fixed books together before socket deadlines start. Cache only
// the offline response, never the live board or any of its signed handles.
export function prepareLines(puzzles) {
  const requests = puzzles.flatMap(p => [p, ...p.alternatives ?? []].map((_, i) => request(p, i)))
  const lines = native(['--puzzle-line'], requests).split('\n')
  assert.equal(lines.length, requests.length)
  requests.forEach((key, i) => traces.set(key, lines[i]))
}

export function puzzleLine(puzzle, branch = 0) {
  const key = request(puzzle, branch)
  if (!traces.has(key)) traces.set(key, native(['--puzzle-line'], [key]))
  return JSON.parse(traces.get(key))
}

// A projection comparison is intentionally narrower than the engine's
// selector. If two offers look alike to the solver, refuse to guess. Keys,
// localized captions and the order of buttons may all differ across boards.
const terms = [
  'kind', 'id', 'server', 'mode', 'answer', 'dynamic', 'trigger', 'triggerPart',
  'abilityIndex', 'abilityMode', 'breakMode', 'fullBreakActivation', 'breakCount',
  'clickCost', 'creditCost', 'breakCounter', 'counterBoost', 'pickPurpose', 'deckPosition',
  'access', 'accessSource', 'subIndex', 'splitMask', 'fixedServer',
]
const copies = ['card', 'target', 'triggerSubject', 'accessUid']
function publicOffer(view) {
  const slots = new Map(Array.from(positionCopies(view, c => c.hosted), ([slot, c]) => [c.uid, { slot, id: c.id }]))
  const funding = view.funding?.sources.map(({ kind, total, uid, assigned }) => ({
    kind, total, copy: slots.get(uid), assigned,
  }))
  return a => {
    const result = {
      funding,
      price: a.terms?.boardPrice,
      amount: a.amountOffer?.value,
      site: a.serverInstall?.server,
      types: a.message?.kind === 'iceTypes' ? a.message.types : a.message?.kind === 'iceType' ? [a.message.type] : undefined,
    }
    for (const field of terms) if (a[field] !== undefined) result[field] = a[field]
    for (const field of copies) if (a[field]) result[field] = slots.get(a[field])
    if (a.breakQuote) {
      const { price, per, fixedBatch, trashSelf } = a.breakQuote
      result.breakQuote = { price, per, fixedBatch, trashSelf }
    }
    return result
  }
}

export function puzzleChoice(view, frame, where) {
  const { step, parts } = frame
  assert.equal(view.side, step.actor, where)
  if (step.kind === 'pause' || step.kind === 'timing' || step.kind === 'cancel-order') {
    if (step.kind === 'pause') {
      const { field, key } = pauseSettings[step.when]
      const enabled = step.when === 'funding' ? toggleFunding(view).manualFunding : !view[field]
      assert.equal(enabled, step.enabled, where + ' pause setting')
      return { action: { key } }
    }
    if (step.kind === 'timing') {
      assert.notEqual(timingMode(view, step.window), step.policy, where + ' timing setting')
      return { action: { key: 'stop/' + step.window + '/' + step.policy } }
    }
    assert.ok(view.reaction?.queued?.length, where + ' queued order')
    return { action: { key: 'cancel-order' } }
  }
  const reference = publicOffer(frame.view), live = publicOffer(view)
  function bind(key) {
    const originals = frame.view.actions.filter(a => a.key === key)
    assert.equal(originals.length, 1, where + ' editor choice')
    const expected = reference(originals[0])
    const matches = view.actions.filter(a => isDeepStrictEqual(live(a), expected))
    assert.equal(matches.length, 1, where + ' public offer ' + JSON.stringify(expected))
    return matches[0]
  }
  const action = bind(frame.key)
  let plan
  if (step.bundle) {
    plan = bundlePlan(view, action, step.bundle, parts.map(bind))
    assert.ok(plan, where + ' grouped selection')
  } else if (frame.selective) {
    plan = { breakPlan: { ice: action.breakQuote.ice, subs: step.subroutines } }
  } else if (step.kind === 'pay' && step.remaining) {
    const accounts = view.funding.sources.filter(s => s.assigned === undefined)
    const shares = [step, ...step.remaining]
    assert.equal(accounts.length, shares.length, where)
    const fundingPlan = orderedFundingPlan(view.funding, shares.map((s, i) => ({
      source: accounts[i].uid ?? accounts[i].kind, amount: s.credits,
    })))
    assert.ok(fundingPlan, where + ' funding')
    plan = { fundingPlan }
  } else if (view.programInstall && step.kind === 'select' && step.purpose === 'trash') {
    const board = positionCopies(view, c => c.hosted)
    const trashInstalled = step.targets.map(target => {
      const matches = view.actions.filter(a => a.pickPurpose === 'replace' && a.id === target.id &&
        (!target.uid || board.get(target.uid)?.uid === a.card))
      assert.equal(matches.length, 1, where + ' replacement')
      return matches[0].card
    })
    plan = { trashInstalled }
  }
  return { action, plan }
}
