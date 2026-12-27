import { validMessageData } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import { controls, sides } from './projection.mjs'

const invalid = Symbol('malformed live control')
const record = v => v !== null && typeof v === 'object' && !Array.isArray(v)
const text = v => typeof v === 'string' && v.length > 0
const digest = /^[A-Za-z0-9_-]{43}$/ // unpadded SHA-256
const credential = /^(respond|prepare|next)\/\d+\.[A-Za-z0-9_-]{43}$/
const when = ['continue', 'pass', 'rez', 'act', 'resolve']

// Strip only the credential. Keep public card handles, presentation order,
// nested translation keys, targets and prices, including an explicit null.
function offer(action, domain) {
  if (!record(action) || !text(action.kind) || !text(action.key) ||
      !text(action.labelMessage?.key) || !validMessageData(action.labelMessage)) return invalid
  return credential.exec(action.key)?.[1] === domain ? action : invalid
}

function menu(actions, domain) {
  // An empty response is still an offer to bluff.
  if (!Array.isArray(actions) || (!actions.length && domain !== 'respond')) return invalid
  const keys = new Set()
  const out = []
  for (const action of actions) {
    const row = offer(action, domain)
    if (row === invalid || keys.has(action.key)) return invalid
    keys.add(action.key)
    out.push(row)
  }
  return out
}

function control(view, field) {
  const value = view[field]
  if (value === undefined) return undefined
  switch (field) {
    case 'unavailable':
    case 'nextUnavailable':
      return record(value) && Object.entries(value).every(([uid, rows]) =>
        uid && Array.isArray(rows) && rows.length && rows.every(row => record(row) &&
          !Object.hasOwn(row, 'key') && text(row.terms?.effect?.key) && text(row.reason?.key))) ? value : invalid
    case 'responding':
      return sides.includes(value) ? value : invalid
    case 'responses':
      return menu(value, 'respond')
    case 'nextActions':
      return menu(value, 'next')
    case 'nextAction':
      return offer(value, 'next')
    case 'prepare': {
      if (!record(value) || !when.includes(value.when) || !text(value.window) ||
          (value.ice !== undefined && !text(value.ice))) return invalid
      const actions = menu(value.actions, 'prepare')
      return actions === invalid ? invalid : { ...value, actions }
    }
    case 'prepared': {
      // A valid MAC on a different action still changes the selected plan.
      const actions = view.prepare?.actions
      if (!text(value) || !Array.isArray(actions)) return invalid
      const index = actions.findIndex(action => action?.key === value)
      return index < 0 ? invalid : index
    }
    case 'archivesQuote':
      return text(value) && digest.test(value) ? true : invalid
    case 'decklist':
      return record(value) && Object.entries(value).every(([id, n]) =>
        id && Number.isSafeInteger(n) && n >= 0) ? value : invalid
    default:
      throw new Error('Missing live control check for ' + field)
  }
}

export function checkControls(view, label) {
  for (const field of controls) assert.notEqual(control(view, field), invalid, label + ' malformed ' + field)
}
