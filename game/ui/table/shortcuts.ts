// New defaults yield to an existing player's bindings, including swaps.
const additional = {
  prepare: 'Q',
  cancelPrepare: 'X',
  respond: 'Shift+Q',
  approachPass: 'Shift+W',
  rez: 'Z',
  rezPass: 'Shift+Z',
  subs: 'S',
  break: 'F',
  fire: 'Shift+S',
  removeTag: 'U',
  purge: 'P',
}

export const shortcutDefaults = {
  ...additional,
  hints: '?',
  credit: 'C',
  draw: 'D',
  end: 'Shift+E',
  pass: 'W',
  jack: 'Shift+X',
  servers: 'R',
  board: 'B',
  actions: 'A',
  hold: 'E',
  log: 'L',
  more: 'M',
  timing: 'T',
  hq: 'H',
  rd: 'D',
  archives: 'A',
  new: 'N',
  slot1: '1',
  slot2: '2',
  slot3: '3',
  slot4: '4',
  slot5: '5',
  slot6: '6',
  slot7: '7',
  slot8: '8',
  slot9: '9',
  slot10: '0',
}

export type Shortcut = keyof typeof shortcutDefaults
export type Bindings = Record<Shortcut, string>
export const shortcutIds = Object.keys(shortcutDefaults) as Shortcut[]
export const slots = shortcutIds.filter(id => id.startsWith('slot'))
export const destinations: Shortcut[] = ['hq', 'rd', 'archives', 'new']
const tableKeys = shortcutIds.filter(id => !destinations.includes(id))
const serverKeys: Shortcut[] = ['hints', ...destinations, ...slots]

export const shortcutNames = {
  hints: 'Show or hide shortcuts',
  credit: 'Gain a credit',
  draw: 'Draw',
  removeTag: 'Remove a tag',
  purge: 'Purge virus counters',
  end: 'End turn or confirm selection',
  pass: 'Pass or continue',
  prepare: 'Prepare or plan next action',
  cancelPrepare: 'Cancel prepared play',
  respond: 'Respond between clicks',
  approachPass: 'Approach & pass or keep my pass',
  rez: 'Rez approached or selected card',
  rezPass: 'Rez & pass',
  subs: 'Select subroutines',
  break: 'Break all or selected',
  fire: 'Let subroutines fire',
  jack: 'Jack out',
  servers: 'Choose a server',
  board: 'Choose a board card',
  actions: 'Choose an action',
  hold: 'Pause next',
  log: 'Match log',
  more: 'More options',
  timing: 'Timing',
  hq: 'HQ',
  rd: 'R&D',
  archives: 'Archives',
  new: 'New remote',
  slot1: 'Position 1',
  slot2: 'Position 2',
  slot3: 'Position 3',
  slot4: 'Position 4',
  slot5: 'Position 5',
  slot6: 'Position 6',
  slot7: 'Position 7',
  slot8: 'Position 8',
  slot9: 'Position 9',
  slot10: 'Position 10',
} as const satisfies Record<Shortcut, string>

type Key = Pick<KeyboardEvent, 'key' | 'shiftKey' | 'metaKey' | 'altKey' | 'ctrlKey'>

// Use the character produced by the player's layout. Some keyboards
// require Shift for digits or the question mark.
export function shortcutKey(e: Key) {
  if (e.metaKey || e.ctrlKey || e.altKey) return
  if (/^[a-zA-Z]$/.test(e.key)) return (e.shiftKey ? 'Shift+' : '') + e.key.toUpperCase()
  if (/^[0-9?]$/.test(e.key)) return e.key
}

// A remote keeps its number when another server disappears or is ineligible.
export function serverShortcut(site: string): Shortcut | undefined {
  const remote = /^remote([1-9]\d*)$/.exec(site)
  return remote ? slots[Number(remote[1]) - 1] : destinations.find(id => id === site)
}

export function shortcutForKey(keys: Bindings, key: string, server: boolean) {
  if (!key) return
  return (server ? serverKeys : tableKeys).find(id => keys[id] === key)
}

function conflictFor(keys: Bindings, id: Shortcut) {
  if (!keys[id]) return
  for (const scope of [tableKeys, serverKeys]) {
    if (!scope.includes(id)) continue
    const other = scope.find(other => other !== id && keys[other] === keys[id])
    if (other) return other
  }
}

export function rebind(keys: Bindings, id: Shortcut, key: string): {
  bindings?: Bindings; conflict?: Shortcut; swap?: Bindings
} {
  const bindings = { ...keys, [id]: key }
  const conflict = conflictFor(bindings, id)
  if (!conflict) return { bindings }
  // Moving a shared position key can collide in the other scope too.
  const swap = { ...bindings, [conflict]: keys[id] }
  if (conflictFor(swap, id) || conflictFor(swap, conflict)) return { conflict }
  return { conflict, swap }
}

export function readBindings(value: unknown): Bindings {
  const bindings = { ...shortcutDefaults }
  if (!value || typeof value !== 'object') return bindings
  const saved = value as Record<string, unknown>
  for (const id of shortcutIds) {
    const key = saved[id]
    if (typeof key === 'string' && (!key || /^(?:[0-9?]|(?:Shift\+)?[A-Z])$/.test(key))) bindings[id] = key
  }
  for (const id of Object.keys(additional) as Shortcut[]) {
    if (!(id in saved) && conflictFor(bindings, id)) bindings[id] = ''
  }
  // Check final assignments so two actions can swap keys.
  return shortcutIds.some(id => conflictFor(bindings, id)) ? { ...shortcutDefaults } : bindings
}
