import { registerHooks } from 'node:module'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cases, after, cleanup } from './constructedCases.mjs'
import { currentTimingVersion } from '../../engine/timing.ts'
import { currentCardPool } from '../../engine/poolVersion.ts'
import { cards } from '../../catalog.ts'
import { answerCategory } from './answerCategories.mjs'

// With --check, only the live half of a save/reopen comparison counts.
const boards = process.argv[2] === '--boards'
  ? (await import('./matchBoards.mjs')).collector(process.argv[3])
  : undefined
const check = !!boards || process.argv[2] === '--check'
const prefix = boards ? undefined : process.argv[check ? 3 : 2]
if (!prefix && !check) throw Error('Use --check [report prefix] or a report prefix and optional suite pattern')
const suites = check ? /^tests\/matches\// : process.argv[3] && new RegExp(process.argv[3])
registerHooks({
  load(url, context, next) {
    if (!url.endsWith('/engine/encounter.ts')) return next(url, context)
    const source = readFileSync(new URL(url), 'utf8')
    const call = 'instruction.effect(g, ice)'
    if (source.split(call).length !== 2) throw Error('Subroutine entry changed')
    return {
      shortCircuit: true,
      format: 'module-typescript',
      source: source.replace(call, 'globalThis.observeArrow(ice, instruction, instruction.effect(g, ice))'),
    }
  },
  resolve(name, context, next) {
    if (name === 'node:test')
      return { shortCircuit: true, url: new URL('./constructedCases.mjs', import.meta.url).href }
    return next(name, context)
  },
})
const { Match } = await import('../../engine.ts')
const { ruleIndex } = await import('../../engine/ruleIndex.ts')
const { ruleAt, checkedSubmission } = await import('../matches/driver.ts')
const { instrument } = await import('./constructedRules.mjs')
const effects = new Set()
const executed = new Map()
const paused = new Set()
const opening = new WeakMap()
let submitting = false
let boardMove
function observe(k, flow, g) {
  // Ayla and Adam modify the stack before the first keep/mulligan.
  // Only credit that constructor if its own opening decision is tested.
  if (!submitting && k.endsWith('/on.openingStack') && g?.program) opening.set(g, k)
  if (submitting && !executed.has(k)) {
    executed.set(k, test)
    boardMove?.effects.push(k)
  }
  const advance = flow.next.bind(flow)
  flow.next = (...args) => {
    const step = advance(...args)
    if (!step.done) paused.add(k)
    return step
  }
  return flow
}
// Reading a declaration while drawing the board doesn't fire a subroutine.
const dynamicRows = new WeakMap()
globalThis.observeArrow = (ice, row, flow) => {
  const declaration = row.instruction ?? row
  const ref = ruleIndex().subroutines.get(declaration)?.ref
  if (!ref) return flow
  const [id, pos] = ref
  const name = String(pos).replace(/^copy-/, '')
  // Some designs generate the same granted End the run instruction.
  // Attribute it only if this ice's definition supplied that declaration.
  const k =
    dynamicRows.get(ice)?.get(declaration) ??
    [id + '/sub.' + name, id + '/dynamicSub.' + name, id + '/dynamicSub'].find(k => effects.has(k))
  return k ? observe(k, flow) : flow
}
const reads = new Map()
const scenarioReads = new Map()
const withinTest = new Set()
const all = instrument(
  k => {
    if (!effects.has(k)) {
      if (submitting && !reads.has(k)) reads.set(k, test)
      else withinTest.add(k)
    }
    return false
  },
  { effects, observe, dynamicRows },
)
for (const dir of ['engine', 'rulings', 'matches']) {
  for (const name of readdirSync('tests/' + dir)
    .filter(f => f.endsWith('.test.ts'))
    .sort()) {
    const file = 'tests/' + dir + '/' + name
    if (suites && !suites.test(file)) continue
    if (check && process.argv[4] && !new RegExp(process.argv[4]).test(file)) continue
    const first = cases.length
    await import(pathToFileURL(resolve(file)).href)
    for (const t of cases.slice(first)) t.file = file
  }
}

const rows = readFileSync('bench/required-answers.tsv', 'utf8')
  .trimEnd()
  .split('\n')
  .slice(1)
  .flatMap(line => {
    const [rule, categories] = line.split('\t')
    return categories.split(' | ').map(category => rule + '\t' + category)
  })
const required = new Set(rows.map(line => line.split('\t')[0]))
const reached = new Map()
const offered = new Set()
const candidates = new Map()
let start = 0
let test,
  failed = 0,
  moves = 0
const apply = Match.prototype.apply
Match.prototype.apply = function (side, key, plan) {
  const d = this.current
  let id
  const count =
    !this.winner &&
    this.cardPoolVersion === currentCardPool &&
    (!check || (this.timingVersion === currentTimingVersion && checkedSubmission(this)))
  if (count && d.side === side) {
    if (boards) boardMove = boards.start(this.project(side), key, plan, test)
    if (opening.has(this)) {
      if (!executed.has(opening.get(this))) boardMove?.effects.push(opening.get(this))
      executed.set(opening.get(this), test)
      opening.delete(this)
    }
    const rule = ruleAt(this)
    const { choice, selection } = this.decisionState()
    const shared = choice.mechanic === 'ice' || choice.choose === 'optional-reward' || choice.choose === 'card-mode'
    if (required.has(rule) || choice.card || (shared && cards[rule.split('/')[0]]?.formats.includes('unlimited'))) {
      const i = d.options.findIndex((_, i) => this.wireKey(i) === key)
      if (i >= 0) {
        const category = o => rule + '\t' + answerCategory(rule, o, selection, d, choice)
        id = category(d.options[i])
        const alternatives = new Set(d.options.map(category))
        for (const k of alternatives) offered.add(k)
        alternatives.delete(id)
        if (check && !boards && alternatives.size) {
          if (!candidates.has(id)) candidates.set(id, [])
          candidates.get(id).push({ test, move: moves - start, alternatives })
        }
      }
    }
  }
  let result
  submitting = count
  if (count) moves++
  try {
    result = apply.call(this, side, key, plan)
    if (boardMove)
      boards.finish(boardMove, id && this.current !== d && !reached.has(id) ? id : undefined)
  } finally {
    submitting = false
    boardMove = undefined
  }
  if (id && this.current !== d && !reached.has(id)) reached.set(id, test)
  return result
}
for (test of cases) {
  withinTest.clear()
  start = moves
  try {
    await test.fn({ after, diagnostic() {} })
    if (moves > start) for (const k of withinTest) if (!scenarioReads.has(k)) scenarioReads.set(k, test)
  } catch (e) {
    failed++
    console.error(test.file, test.name, e)
  } finally {
    for (const fn of cleanup.splice(0).reverse()) await fn()
  }
}
function report(label, suffix, keys) {
  const missing = keys.filter(([, , t]) => !t)
  console.log(`${label}: ${keys.length - missing.length}/${keys.length}`)
  if (prefix) {
    const values = keys.map(([rule, category, t]) =>
      [cards[rule.split('/')[0]]?.type, rule, category, t?.file ?? 'direct', t?.name ?? ''].join('\t'),
    )
    writeFileSync(prefix + suffix + '.tsv', values.join('\n') + '\n')
  }
  if (check && missing.length) {
    console.error('Missing match tests for', label)
    for (const [k, answer] of missing.slice(0, 40)) console.error(k, answer)
    if (missing.length > 40) console.error('Pass an output prefix for the full list.')
    process.exitCode = 1
  }
}
console.log(cases.length, 'tests,', failed, 'failed,', moves, check ? 'checked match submissions' : 'match submissions')
if (failed || !cases.length || !effects.size || !rows.length) process.exitCode = 1
report(
  'Reviewed answers',
  '',
  rows.map(line => {
    const [rule, answer] = line.split('\t')
    return [rule, answer, reached.get(rule + '\t' + answer)]
  }),
)
report(
  'Executable effects',
  '-effects',
  [...effects].sort().map(k => [k, paused.has(k) ? 'pause' : 'no observed pause', executed.get(k)]),
)
// A descriptor lookup is weaker evidence than entering an effect. Some
// properties only affect projection or can be observed between decisions.
const properties = [...all].filter(k => !effects.has(k) && !k.includes('/deck.')).sort()
const betweenMoves = new Set([
  'harishchandra_ent_where_youre_the_star/mod.openGrip', // Projection of a tagged grip.
  'transparency_initiative/mod.subtype:public', // No constructed rule targets this subtype.
])
report(
  'In-game properties consulted',
  '-consulted',
  properties.map(k => [
    k,
    reads.has(k) ? 'apply' : 'scenario',
    reads.get(k) ?? (!check || betweenMoves.has(k) ? scenarioReads.get(k) : undefined),
  ]),
)

// The unit scenarios may never offer a conditional alternative (e.g. pay
// full price instead of forfeiting). Don't silently ignore it in matches.
if (check) {
  // Keep these obligations even if a bug removes the button entirely.
  const additional = readFileSync('bench/match-answers.tsv', 'utf8').trimEnd().split('\n').slice(1)
  for (const key of additional) offered.add(key)
}
for (const key of rows) offered.delete(key)
const extra = [...offered].sort()
report(
  'Additional offered categories',
  '-additional',
  extra.map(key => {
    const [rule, answer] = key.split('\t')
    return [rule, answer, reached.get(key)]
  }),
)

if (prefix) {
  const descriptorRows = [...all]
    .filter(k => !effects.has(k))
    .sort()
    .map(k => [cards[k.split('/')[0]]?.type, k, reads.get(k)?.file ?? 'unseen', reads.get(k)?.name ?? ''].join('\t'))
  writeFileSync(prefix + '-reads.tsv', descriptorRows.join('\n') + '\n')
}

if (boards) {
  Match.prototype.apply = apply
  await boards.close(cards)
}
if (check && !boards && !failed) {
  const { checkSubstitutions } = await import('./matchAnswers.mjs')
  await checkSubstitutions(candidates)
}
