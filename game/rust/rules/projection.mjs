import assert from 'node:assert/strict'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { cascadeRows } from './cascades.mjs'
import { structured } from './structured.mjs'

export const sides = ['corp', 'runner']
const fields = [
  'choices', 'archivesRevealed', 'interchangeable', 'pause', 'cascades',
  'side', 'turn', 'active', 'decision', 'phase', 'window', 'winner', 'winCondition',
  'corp', 'runner', 'servers', 'rig', 'actions', 'focus', 'prompt', 'promptMessage',
  'earlyChoice', 'effectChoices', 'traceBid', 'reaction', 'run', 'runSource', 'accessing', 'centralRuns', 'successfulRun', 'lastSuccessfulRun',
  'manualWindows', 'manualFunding', 'holding', 'stops', 'reviewPrograms', 'programInstall',
  'psiBid', 'incomingDamage', 'movementChoice', 'prohibitedRuns', 'pickProgress',
  'pickGroup', 'pickSteps', 'splitEffects', 'splitGroupA', 'turnPasses', 'priorAccess',
  'agendaWin', 'failedDraw', 'flatline', 'resultAction', 'resultCause', 'reason',
  'puzzleApproach', 'mission', 'pickHint', 'pickHintMessage', 'funding', 'naming', 'puzzleCount', 'heist',
]

// A server snapshot has two additional sources, the authenticated controls
// and the historical record. Require an explicit test lane for new fields.
export const controls = [
  'unavailable', 'responses', 'responding', 'nextActions', 'nextUnavailable',
  'nextAction', 'prepare', 'prepared', 'archivesQuote', 'decklist',
]
export const history = [
  'receipts', 'resources', 'boardReceipts', 'breakActivations', 'statChanges', 'clickChanges',
  'advancements', 'log', 'logMessages', 'logCount', 'eventCount', 'events',
]

// Resolve the exported shape in types.ts without loading the engine or UI.
// A union exposes only its common properties, so inspect every alternative.
function viewFields() {
  const file = fileURLToPath(new URL('../../types.ts', import.meta.url))
  const program = ts.createProgram([file], { noResolve: true, noLib: true, types: [] })
  const checker = program.getTypeChecker()
  const source = checker.getSymbolAtLocation(program.getSourceFile(file))
  const symbol = checker.getExportsOfModule(source).find(s => s.name === 'View')
  assert.ok(symbol, 'Missing exported View')
  const view = checker.getDeclaredTypeOfSymbol(symbol)
  const names = new Set()
  for (const variant of view.isUnion() ? view.types : [view]) {
    assert.equal(checker.getIndexInfosOfType(variant).length, 0, 'View keys must be explicit')
    for (const field of variant.getProperties()) {
      assert.equal(field.declarations?.length, 1, `Multiple owners for View.${field.name}`)
      names.add(field.name)
    }
  }
  return [...names]
}

const declared = viewFields()
assert.deepEqual([...fields, ...controls, ...history].sort(), declared.sort(), 'Classify new View fields')

export function coverage() {
  const counts = Object.fromEntries(declared.map(k => [k, { absent:0, empty:0, populated:0 }]))
  return {
    observe(view) {
      for (const key of declared) {
        const v = view[key]
        if (v === undefined) counts[key].absent++
        else if (v == null || v === '' || typeof v === 'object' && !Object.keys(v).length) counts[key].empty++
        else counts[key].populated++
      }
    },
    report(label) {
      const seen = keys => keys.filter(k => counts[k].populated).length
      console.log(label, 'populated board fields', seen(fields)+'/'+fields.length,
        'controls', seen(controls)+'/'+controls.length, 'history', seen(history)+'/'+history.length)
      if (process.env.TRACE7_FIELD_COVERAGE) console.log(JSON.stringify({ label, counts }))
    },
  }
}

// The server attaches signatures, transcripts and history after projection.
// Compare the complete actor offer including localization, except its MAC.
export function projection(view, { journal = false, native = false } = {}) {
  const values = Object.fromEntries(fields.filter(k => view[k] !== undefined).map(k => [k, view[k]]))
  // Receipt keys are domain-separated opaque tokens. Preserve the physical
  // source, action kind, and whether an identity was actually supplied.
  if (values.resultAction) values.resultAction = { ...values.resultAction, key:Boolean(values.resultAction.key) }
  if (values.cascades) values.cascades = cascadeRows(values.cascades, journal)
  if (values.pause?.key) {
    const target = values.actions.findIndex(a => a.key === values.pause.key)
    assert.notEqual(target, -1, 'A pause must refer to a legal action')
    values.pause = { ...values.pause, key: target }
  }
  values.actions = values.actions.map(({ key, ...action }) => action)
  const result = structured(values)
  normalizeEncounter(result, native)
  return result
}

// TS exposes anonymous rows. Validate native identity within each active
// encounter before removing only those opaque handles on the wire copy.
// Focus and temporary ice can show the same physical card more than once.
function normalizeEncounter(view, native) {
  const { run } = view
  if (!run?.ice) return
  let seen
  function face(card) {
    if (card?.uid !== run.ice || !card.subs?.length) return
    const ids = card.subs.map(row => row.rowId)
    const issued = ids.filter(id => id !== undefined)
    if (native && run.phase === 'encounter-ice')
      assert.equal(issued.length, ids.length, 'Missing encounter row ID on ' + run.ice)
    assert.ok(issued.every(id => typeof id === 'string' && /^[a-zA-Z0-9_-]{14,64}$/.test(id)), 'Invalid encounter row ID')
    assert.equal(new Set(issued).size, issued.length, 'Repeated row ID on ' + run.ice)
    if (seen) assert.deepEqual(ids, seen, 'Inconsistent copies of ' + run.ice)
    seen = ids
    for (const row of card.subs) delete row.rowId
  }
  face(view.focus)
  face(run.temporaryIce)
  for (const site of view.servers ?? []) site.ice.forEach(face)
}
