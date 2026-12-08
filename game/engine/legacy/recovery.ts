// Temporary v2 digest compatibility for conversion, overlap writers and
// differential tests. None of these projections are used to load v3 state.
import { createHash } from 'node:crypto'
import { cards } from '../../catalog.ts'
import { Effects as HeistEffects } from '../../heist/effects.ts'
import type { Decision, Run, Site, Subroutine } from '../api.ts'
import { describeChoice } from '../persistentChoices.ts'
import { EncounterRow } from '../encounterSubs.ts'
import { joinMessages, msg } from '../messages.ts'
import { TurnOrder } from '../turnOrder.ts'
import { resolvingTrigger, type Resolving } from '../reactions.ts'

// Most decision fields are instructions for drawing a prompt. Keep the
// actual selections and costs, independent of their captions. New scalar
// state travels automatically. New structured prompts need a decision here.
export function pendingState(decision: Decision) {
  const {
    options, prompt, promptMessage, pickHint, pickHintMessage, pickSteps, priorAccess, pause, priority, pickGroup, effectChoices,
    focus, turnOrder, funding, traceBid, psiBid, pickProgress, ...state
  } = decision
  state satisfies Record<string, string | number | boolean | undefined>
  const { reason, reasonMessage, ...payment } = funding ?? {}
  const { consequence, consequenceMessage, ...trace } = traceBid ?? {}
  const { match, differ, matchMessage, differMessage, ...psi } = psiBid ?? {}
  // Validate the selected semantic input on replay and the complete
  // published menu at the head. Unchosen historical options may change.
  return { ...state, focus: focus?.uid, turnOrder, pickProgress, payment, trace, psi }
}

function instruction(sub: Subroutine & { settled?: unknown }) {
  // V2 expanded each instruction into the active encounter row.
  if (sub instanceof EncounterRow) {
    const { instruction, native, broken, fired, by } = sub
    const { label, during, ...rule } = instruction
    return { ...rule, native, broken, fired, by }
  }
  const { label, during, settled, ...rule } = sub
  return rule
}

function pendingEnd({ row, ...state }: NonNullable<Run['wouldEnd']>) { return state }

// V2 stored the position of the selected Runner type in the encounter
// menu. Keep its original order here even if the live card menu changes.
function legacyBoosts({ boosts, ice }: Run, resolving?: Resolving) {
  const types = ['event', 'program', 'hardware', 'resource']
  // V2 temporarily cleared the granted-subroutine flag during bonus damage.
  let snapshot = ice?.id === 'saisentan' && boosts.addedSub && resolvingTrigger(resolving, ice, 'trash')
    ? { ...boosts, addedSub: 0 } : boosts
  for (const key of Object.keys(boosts)) {
    const match = /^cardType:(.+):(event|program|hardware|resource)$/.exec(key)
    if (!match) continue
    if (snapshot === boosts) snapshot = { ...boosts }
    delete snapshot[key]
    snapshot['choice:' + match[1]] = types.indexOf(match[2])
  }
  return snapshot
}

export function runState(run: Run, resolving?: Resolving) {
  const { publicSource, wouldEnd, declarations, subs, beforeSubs, gainedSubs, encounterInstruction: declared, ...state } = run
  return {
    ...state,
    boosts: legacyBoosts(run, resolving),
    choices: declarations,
    accessLock: run.accessLock && cards[run.accessLock].title,
    protectedAccess: run.protectedAccess && { ...run.protectedAccess, source: cards[run.protectedAccess.source].title },
    protectedTitles: run.protectedTitles && new Map([...run.protectedTitles].map(([id, source]) => [id, cards[source].title])),
    wouldEnd: wouldEnd && pendingEnd(wouldEnd),
    // The old digest included this exact message, independent of today's wording.
    encounterInstruction: declared && joinMessages([
      msg('ZATO City Grid lets the Corp trash this ice to fire #{0}', declared.index + 1), msg(declared.sub.label),
    ]),
    subs: subs.map(instruction),
    beforeSubs: beforeSubs?.map(instruction),
    gainedSubs: gainedSubs && Object.fromEntries(Object.entries(gainedSubs).map(([id, rows]) => [id, rows.map(instruction)])),
  }
}

export function siteState({ label, ...site }: Site) { return site }

// A matched reaction used to carry its callback. Reconstruct only the v2
// digest marker, preserving the original card, marks and target references.
const legacyCallback = Symbol('v2 callback')
function legacyReaction(data: Record<string, unknown>) {
  if ('activeCard' in data && 'owner' in data && 'event' in data) {
    const { activeCard, ...facts } = data
    return facts
  }
  if (typeof data.trigger === 'string' && 'requiresActive' in data && 'card' in data) {
    const { trigger, intrinsic, ...facts } = data
    return { ...facts, rule: intrinsic ? trigger : 'on/' + trigger, effect: legacyCallback }
  }
  if (data.intrinsic === true && typeof data.event === 'string') {
    const { intrinsic, ...facts } = data
    return { ...facts, extra: legacyCallback }
  }
  return data
}

// Only the digest crosses the storage boundary. Order object keys before
// assigning references so a card, its host and marks shared with an active
// effect have a deterministic identity. Equal but detached marks mean a
// different installation. Callbacks come from the running rules. Only
// their presence is data. Bind the private input stream as well.
export function stateDigest(state: object, answers: string, captions: 'localized' | 'original' = 'localized') {
  const refs = new Map<object, number>()
  function encode(value: unknown): unknown {
    if (value === undefined) return ['absent']
    if (typeof value === 'function' || value === legacyCallback) return ['code']
    if (typeof value === 'number' && !Number.isFinite(value)) return ['number', String(value)]
    if (typeof value === 'symbol' || typeof value === 'bigint') throw Error('Unsupported recovery value')
    if (value === null || typeof value !== 'object') return value
    if ('id' in value && typeof value.id === 'string' && cards[value.id] === value) return ['print', value.id]
    if (value instanceof TurnOrder) return ['order', ...value.queued]
    const ref = refs.get(value)
    if (ref !== undefined) return ['ref', ref]
    refs.set(value, refs.size)
    if (Array.isArray(value)) return ['list', ...value.map(encode)]
    if (value instanceof Set) {
      const items = [...value]
      if (items.every(item => typeof item === 'string')) items.sort()
      return ['set', ...items.map(encode)]
    }
    if (value instanceof Map) {
      const keys = [...value.keys()]
      if (!keys.every(k => typeof k === 'string')) throw Error('Unsupported recovery map key')
      return ['map', ...keys.sort().map(k => [k, encode(value.get(k))])]
    }
    if (Object.prototype.toString.call(value) !== '[object Object]' || Object.getOwnPropertySymbols(value).length)
      throw Error('Unsupported recovery object')
    const data: Record<string, unknown> = legacyReaction(value as Record<string, unknown>)
    const entries: unknown[] = ['record']
    for (const key of Object.keys(data).sort()) {
      if (data[key] === undefined) continue
      // The v2 verifier knew only that these predicates existed. Preserve
      // its digest without visiting the board or adding a reference for a
      // newly explicit duration. V3 carries the actual condition instead.
      if (key === 'board' && value instanceof HeistEffects) entries.push('corpActive', ['code'])
      else if (key === 'applies' && 'choice' in data) entries.push(key, ['code'])
      else if (key === 'choice' && typeof data.choice === 'object' && data.choice && 'rule' in data.choice) {
        // The first schema-4 digests bound the English effect and value
        // before these two derived message objects were added to the view.
        const choice = describeChoice(data.choice as Parameters<typeof describeChoice>[0])
        if (captions === 'original') {
          delete choice.effectMessage
          delete choice.valueMessage
        }
        entries.push(key, encode(choice))
      } else entries.push(key, encode(data[key]))
    }
    return entries
  }
  return '2:' + createHash('sha256').update(answers).update(JSON.stringify(encode(state))).digest('hex')
}
