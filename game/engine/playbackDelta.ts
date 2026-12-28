import type { View } from '../types.ts'

// Deliberately opt in to board facts. Adding an action, preparation,
// timing preference or new field to a live projection cannot publish it.
export const playbackFields = [
  'side', 'turn', 'active', 'decision', 'phase', 'corp', 'runner', 'rig', 'servers',
  'mission', 'puzzleCount', 'heist', 'decklist', 'centralRuns', 'choices', 'receipts', 'breakActivations', 'boardReceipts', 'resources', 'clickChanges',
  'statChanges', 'archivesRevealed', 'advancements', 'cascades', 'events', 'eventCount', 'logMessages', 'logCount', 'incomingDamage',
  'focus', 'accessing', 'priorAccess', 'runSource', 'run', 'traceBid', 'psiBid',
  'agendaWin', 'failedDraw', 'winner', 'winCondition', 'reason', 'flatline', 'resultAction', 'resultCause',
] as const satisfies readonly (keyof View)[]
const boardFields = new Set<string>(playbackFields)

// Known live controls remain invalid in recordings. Require a decision about
// each new View field at build time, but ignore additions from later builds.
const liveFields = {
  archivesQuote: true,
  puzzleApproach: true, unavailable: true, nextUnavailable: true, prohibitedRuns: true,
  successfulRun: true, lastSuccessfulRun: true, actions: true, interchangeable: true, responses: true, responding: true, nextActions: true,
  nextAction: true, movementChoice: true, earlyChoice: true, turnPasses: true, prepare: true, prepared: true, log: true,
  prompt: true, promptMessage: true, reaction: true, effectChoices: true, splitEffects: true, splitGroupA: true, funding: true,
  pickGroup: true, pickHint: true, pickHintMessage: true, naming: true, pickSteps: true, pickProgress: true,
  programInstall: true, reviewPrograms: true, pause: true, holding: true, manualFunding: true, manualWindows: true, stops: true, window: true,
} satisfies Record<Exclude<keyof View, typeof playbackFields[number]>, true>

// A closed, shallow patch language. No arbitrary paths, references or
// operations. Replace changed zones and advance rolling windows.
export type Board = Record<string, unknown>
const record = (value: unknown): value is Board => !!value && typeof value === 'object' && !Array.isArray(value)
const player = (key: string) => key === 'corp' || key === 'runner'

// Restoring a field through a delta can change its property order. An
// unchanged event must remain eligible for window reuse across migrations.
// Packed live views may still contain undefined fields, omitted on disk.
export function sameJSON(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (Array.isArray(a)) return Array.isArray(b) && a.length === b.length && a.every((v, i) => sameJSON(v, b[i]))
  if (!record(a) || !record(b)) return false
  for (const key of Object.keys(a)) if (!sameJSON(a[key], Object.hasOwn(b, key) ? b[key] : undefined)) return false
  for (const key of Object.keys(b)) if (b[key] !== undefined && !Object.hasOwn(a, key)) return false
  return true
}

// A server can change without invalidating the other servers. If one
// appears, disappears or changes order, replace the entire array instead.
function sites(old: unknown[], next: unknown[]): Board | undefined {
  if (old.length !== next.length) return
  const patch: Board = {}
  for (const [i, site] of next.entries()) {
    const before = old[i]
    if (!record(before) || !record(site) || before.id !== site.id) return
    const fields = changes(before, site, false)
    if (Object.keys(fields).length) patch[i] = fields
  }
  return patch
}

// Counts distinguish repeated events even when their entire payload is
// identical. Across the format boundary write a new, self-contained tail.
function eventOverlap(old: unknown[], next: unknown[], before: unknown, after: unknown) {
  if (!next.length) return 0
  const keep = typeof before === 'number' && typeof after === 'number' ? next.length - (after - before)
    : before === after ? old.length - old.findIndex(e => sameJSON(e, next[0])) : 0
  return keep > 0 && keep <= old.length && keep <= next.length && sameJSON(old.slice(-keep), next.slice(0, keep)) ? keep : 0
}

function changes(before: Board, now: Board, root: boolean): Board {
  const patch: Board = Object.create(null)
  for (const key of new Set([...Object.keys(before), ...Object.keys(now)])) {
    const old = before[key], value = now[key]
    if (old === value) continue
    if (root && player(key) && record(old) && record(value)) {
      const fields = changes(old, value, false)
      if (Object.keys(fields).length) patch[key] = fields
    } else if (root && key === 'servers' && Array.isArray(old) && Array.isArray(value)) {
      const changed = sites(old, value)
      if (!changed) patch.servers = value
      else if (Object.keys(changed).length) patch.serverChanges = changed
    } else if (root && key === 'events' && Array.isArray(old) && Array.isArray(value)) {
      const keep = eventOverlap(old, value, before.eventCount, now.eventCount)
      if (!keep) patch.events = value
      else if (keep !== old.length || keep !== value.length) {
        patch.eventDrop = old.length - keep
        if (value.length > keep) patch.events = value.slice(keep)
      }
    } else if (root && key === 'logMessages' && Array.isArray(old) && Array.isArray(value)) {
      // Counts also distinguish adjacent identical lines. Some old files
      // have no count, so only reuse the prefix we can verify.
      const added = typeof now.logCount === 'number' && typeof before.logCount === 'number'
        ? now.logCount - before.logCount : value.length - old.length
      let keep = value.length - added
      if (added < 0 || keep < 0 || keep > old.length ||
          !sameJSON(old.slice(old.length - keep), value.slice(0, keep))) keep = 0
      if (old.length > keep) patch.logDrop = old.length - keep
      if (value.length > keep) patch.logMessages = value.slice(keep)
    } else if (!sameJSON(old, value)) patch[key] = value ?? null
  }
  return patch
}

export function boardDelta(previous: Board | undefined, current: Board) {
  return previous ? changes(previous, current, true) : current
}

function merge(previous: Board, patch: Board, root: boolean) {
  const result: Board = { ...previous }
  for (const [key, value] of Object.entries(patch)) {
    if (key in Object.prototype) throw Error('Invalid field')
    if (root && (key === 'logMessages' || derived.has(key))) continue
    if (root && player(key)) {
      const old = previous[key]
      if (!record(old) || !record(value)) throw Error('Invalid player')
      result[key] = merge(old, value, false)
    } else if (value === null) delete result[key]
    else result[key] = value
  }
  return result
}

const derived = new Set(['logDrop', 'eventDrop', 'serverChanges'])

function roll(old: unknown, drop: unknown, append: unknown, limit: number) {
  if (!Array.isArray(old) || !Array.isArray(append) || typeof drop !== 'number' ||
      !Number.isSafeInteger(drop) || drop < 0 || drop > old.length || old.length - drop + append.length > limit)
    throw Error('Invalid replay window')
  return old.slice(drop).concat(append)
}

// Keep the original facts intact for verifying and applying later storage
// deltas. Only fields understood by this build reach a viewer or re-export.
export function readBoard(value: unknown, patch = false): Board {
  if (!record(value)) throw Error('Invalid board')
  let filtered: Board | undefined
  for (const key of Object.keys(value)) {
    if (boardFields.has(key) || (patch && derived.has(key))) continue
    if (key in liveFields || key === '$v' || derived.has(key)) throw Error('Invalid board')
    filtered ??= { ...value }
    delete filtered[key]
  }
  return filtered ?? value
}

export function applyBoard(previous: Board | undefined, input: unknown): Board {
  const patch = readBoard(input, !!previous)
  if (!previous) return patch
  const { logDrop = 0, logMessages = [], eventDrop, events = [], serverChanges } = patch
  const result = merge(previous, patch, true)
  result.logMessages = roll(previous.logMessages, logDrop, logMessages, 1024)
  if (eventDrop !== undefined) result.events = roll(previous.events, eventDrop, events, 2048)
  if (typeof previous.eventCount === 'number') {
    if (typeof result.eventCount !== 'number') throw Error('Missing replay event count')
    const added = result.eventCount - previous.eventCount
    if (added < 0 || (eventDrop !== undefined && Array.isArray(events) && events.length !== added))
      throw Error('Invalid replay event count')
  }
  if (serverChanges !== undefined) {
    if (!record(serverChanges) || patch.servers !== undefined || !Array.isArray(previous.servers)) throw Error('Invalid servers')
    const servers = previous.servers.slice()
    for (const [index, fields] of Object.entries(serverChanges)) {
      const i = Number(index)
      if (!Number.isSafeInteger(i) || String(i) !== index || !record(servers[i]) || !record(fields) || 'id' in fields)
        throw Error('Invalid server patch')
      servers[i] = merge(servers[i], fields, false)
    }
    result.servers = servers
  }
  return result
}
