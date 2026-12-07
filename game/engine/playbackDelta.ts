// A closed, shallow patch language. No arbitrary paths, references or
// operations. Replace changed zones and advance rolling windows.
export type Board = Record<string, unknown>
const record = (value: unknown): value is Board => !!value && typeof value === 'object' && !Array.isArray(value)
const player = (key: string) => key === 'corp' || key === 'runner'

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

// Events have a unique (log index, offset) pair within a window. Verify
// the overlap as old recordings can predate offsets or change shape.
function eventOverlap(old: unknown[], next: unknown[]) {
  if (!next.length) return 0
  const first = JSON.stringify(next[0])
  const start = old.findIndex(e => JSON.stringify(e) === first)
  const keep = old.length - start
  return start >= 0 && keep <= next.length && JSON.stringify(old.slice(start)) === JSON.stringify(next.slice(0, keep)) ? keep : 0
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
      const keep = eventOverlap(old, value)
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
          JSON.stringify(old.slice(old.length - keep)) !== JSON.stringify(value.slice(0, keep))) keep = 0
      if (old.length > keep) patch.logDrop = old.length - keep
      if (value.length > keep) patch.logMessages = value.slice(keep)
    } else if (JSON.stringify(old) !== JSON.stringify(value)) patch[key] = value ?? null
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

export function applyBoard(previous: Board | undefined, patch: unknown, allowed: Set<string>): Board {
  if (!record(patch) || Object.keys(patch).some(k => !allowed.has(k) && !(previous && derived.has(k))))
    throw Error('Invalid board')
  if (!previous) return patch
  const { logDrop = 0, logMessages = [], eventDrop, events = [], serverChanges } = patch
  const result = merge(previous, patch, true)
  result.logMessages = roll(previous.logMessages, logDrop, logMessages, 1024)
  if (eventDrop !== undefined) result.events = roll(previous.events, eventDrop, events, 2048)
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
