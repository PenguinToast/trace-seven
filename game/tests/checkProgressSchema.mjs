import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import ts from 'typescript'
import '../engine.ts'
import '../registry.ts'
import { catalog } from '../engine/effects.ts'
import { selectionKey } from '../engine/decisionIdentity.ts'

// Data only. No generated rules, callbacks, helper names or source locations.
// The runtime checks the same discriminated shapes the rules authors use.
// A schema change requires reviewing the saved data and regenerating with
// node --experimental-strip-types tests/checkProgressSchema.mjs --write.
const files = ['engine', 'heist'].flatMap(dir =>
  readdirSync(dir, { recursive: true }).filter(name => name.endsWith('.ts')).map(name => join(dir, name))).sort()
const config = ts.readConfigFile('tsconfig.json', ts.sys.readFile)
const { options } = ts.parseJsonConfigFileContent(config.config, ts.sys, '.')
const program = ts.createProgram(files, options)
const checker = program.getTypeChecker()
const effects = program.getSourceFile(join('engine', 'effects.ts'))
const publicQuestions = program.getSourceFile(join('engine', 'publicQuestion.ts'))
const shared = file => program.getSourceFile(join('engine', 'cards', 'shared', file + '.ts'))
const events = shared('events'), selection = shared('selection')
const links = new Set(['Match', 'Game', 'Piece', 'Site', 'Run', 'Card', 'Subroutine', 'CascadeRow',
  'EncounterSub', 'Resolution', 'TurnOrder', 'HeistRules', 'Effects'])
const { TypeFlags: F } = ts
const compare = (a, b) => JSON.stringify(a) < JSON.stringify(b) ? -1 : JSON.stringify(a) > JSON.stringify(b) ? 1 : 0
const sort = pairs => Object.fromEntries(pairs.sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
const cache = new Map()

function contract(type) {
  if (cache.has(type)) {
    const shape = cache.get(type)
    if (!shape) throw Error('Cyclic progress data ' + checker.typeToString(type))
    return shape
  }
  cache.set(type, null)
  const shape = describe(type)
  cache.set(type, shape)
  return shape
}
function describe(type, expand = false) {
  const name = type.aliasSymbol?.name ?? type.symbol?.name
  if (!expand && links.has(name)) return name === 'Match' ? 'Game' : name
  if (type.flags & F.String) return 'string'
  if (type.flags & F.Number) return 'number'
  if (type.flags & F.Boolean) return 'boolean'
  if (type.flags & F.Null) return 'null'
  if (type.flags & F.Undefined) return 'undefined'
  if (type.flags & F.BooleanLiteral) return type.intrinsicName
  if (type.isLiteral()) return { $values: [type.value] }
  if (type.isUnion()) {
    const alternatives = type.types.map(contract)
    if (alternatives.every(v => v.$values)) return { $values: alternatives.flatMap(v => v.$values).sort() }
    return { $oneOf: alternatives.sort(compare) }
  }
  if (type.flags & F.TypeParameter) return contract(checker.getBaseConstraintOfType(type))
  if (checker.isTupleType(type)) return { $tuple: checker.getTypeArguments(type).map(contract) }
  if (checker.isArrayType(type)) return { $list: contract(checker.getIndexTypeOfType(type, ts.IndexKind.Number)) }
  const symbol = type.getSymbol()?.name
  if (symbol === 'Map' || symbol === 'ReadonlyMap') return { $map: checker.getTypeArguments(type).map(contract) }
  if (symbol === 'Set' || symbol === 'ReadonlySet') return { $set: contract(checker.getTypeArguments(type)[0]) }
  const keys = checker.getIndexInfosOfType(type)
  if (keys.length === 1 && !type.getProperties().length) return { $dictionary: contract(keys[0].type) }
  if (type.getCallSignatures().length || type.isClass() || keys.length || type.flags & (F.Unknown | F.Any | F.Never))
    throw Error('Unsupported saved value ' + checker.typeToString(type))
  const fields = type.getProperties().map(key => {
    const raw = checker.getTypeOfSymbol(key)
    // The wire omits undefined values. A nullable field may still carry
    // a real null (for example a known empty central ice position).
    const optional = key.flags & ts.SymbolFlags.Optional || raw.isUnion() && raw.types.some(t => t.flags & F.Undefined)
    const present = optional ? checker.getNonOptionalType(raw) : raw
    const schema = contract(present)
    if (optional && schema.$oneOf?.includes('undefined')) {
      const cases = schema.$oneOf.filter(s => s !== 'undefined')
      return [key.name + '?', cases.length === 1 ? cases[0] : { $oneOf: cases }]
    }
    return [key.name + (optional ? '?' : ''), schema]
  })
  if (!fields.length) throw Error('Untyped saved value ' + checker.typeToString(type))
  return sort(fields)
}

function literal(node) {
  if (node && ts.isStringLiteralLike(node)) return node.text
  if (node && ts.isNumericLiteral(node)) return Number(node.text)
  const t = node && checker.getTypeAtLocation(node)
  return t?.isLiteral() ? t.value : undefined
}
function descriptor(node) {
  const fields = {}
  if (!ts.isObjectLiteralExpression(node)) return { card: literal(node) }
  for (const prop of node.properties) {
    if (!prop.name) continue
    const key = prop.name.getText()
    fields[key] = literal(prop.initializer ?? prop.name)
  }
  return fields
}

const questions = [], mechanics = new Map(), cards = new Map()
const helpers = {
  defineInstall: 'install-card', searchAndInstall: 'install-card', defineSearch: 'search-deck',
  selectCards: 'select-cards', trashFromHand: 'trash-from-hand', shuffleIntoRD: 'recycle',
}
const problems = []
function inspect(call) {
  const signature = checker.getResolvedSignature(call)
  const decl = signature?.declaration
  if (!decl) return
  const module = decl.getSourceFile()
  const name = decl.name?.getText()
  const direct = module === effects && ['ask', 'domainQuestion', 'mechanic', 'cardRule'].includes(name)
  const helper = (module === selection || module === events) && Object.hasOwn(helpers, name)
  const question = module === publicQuestions && (name === 'publicQuestion' || name === 'optionalQuestion')
  const repeated = module === publicQuestions && name === 'repeatedQuestion'
  if (call.getSourceFile() === publicQuestions || !(direct || helper || question || repeated)) return
  const [id] = call.arguments
  const first = checker.getReturnTypeOfSignature(signature)
  if (name === 'mechanic' || name === 'cardRule') {
    const resolve = checker.getTypeOfPropertyOfType(first, 'resolve')
    const schema = contract(checker.getTypeOfSymbol(resolve.getCallSignatures()[0].parameters[0]))
    const key = literal(id)
    if (!key) throw Error('Unidentified rule owner ' + id.getText())
    const bucket = name === 'cardRule' ? cards : mechanics
    if (bucket.has(key)) throw Error('Duplicate rule owner ' + key)
    bucket.set(key, schema)
    return
  }
  const source = call.getSourceFile()
  const pattern = descriptor(id)
  if (helper) {
    // Generic selection builders have one concrete state per caller.
    if (ts.isIdentifier(id) && !pattern.card) return
    pattern.choose = literal(call.arguments[3]) ?? helpers[name]
  } else if ((source === events && ['install-card', 'search-deck'].includes(pattern.choose)) ||
    (source === selection && !pattern.choose)) return
  if (!pattern.choose) throw Error('Unidentified game decision')
  // A trigger question returns an Effect. Its ordinary answer is saved
  // with the same typed facts that the resolver accepts.
  const owner = question
    ? checker.getTypeOfPropertyOfType(checker.getTypeOfSymbol(signature.parameters[1]), 'resolve')
    : first
  const data = owner.getCallSignatures()[0].parameters[0]
  let schema = contract(checker.getTypeOfSymbol(data))
  if (helper && module === selection) schema = { ...schema, picked: { $list: 'Piece' } }
  questions.push({ pattern, schema })
}

for (const file of files) {
  const source = program.getSourceFile(file)
  if (source === effects) continue
  function visit(node) {
    if (ts.isCallExpression(node)) {
      try { inspect(node) } catch (e) {
        problems.push(file + ':' + (source.getLineAndCharacterOfPosition(node.getStart()).line + 1) + ' ' + e.message)
      }
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
}

if (problems.length) throw Error(problems.join('\n'))
const live = catalog()
for (const [name, rules] of Object.entries({ cards, mechanics })) {
  for (const id of live[name]) if (!rules.has(id)) problems.push('Missing ' + name + ' contract for ' + id)
  for (const id of rules.keys()) if (!live[name].includes(id)) problems.push('Orphan ' + name + ' contract for ' + id)
}
const selections = new Map()
for (const choice of live.choices) {
  const key = selectionKey(choice)
  const candidates = questions.filter(({ pattern }) =>
    ['choose', 'card', 'mechanic', 'route', 'contest', 'ordinal', 'cardType'].every(field => {
      if (pattern.choose === 'run-server' && !pattern.card && (field === 'route' || field === 'card')) return true
      if (Object.hasOwn(pattern, field) && pattern[field] === undefined) return choice[field] !== undefined
      return pattern[field] === choice[field]
    }))
  // Shared factories such as runner-card-type also have card-specific
  // variants. Exact print declarations always take precedence.
  const exact = candidates.filter(({ pattern }) => pattern.card === choice.card)
  const matching = exact.length ? exact : candidates
  if (matching.length !== 1 || selections.has(key)) {
    problems.push('Expected a single schema for ' + key + ', found ' + matching.length)
    continue
  }
  selections.set(key, matching[0].schema)
}

// The active run normally uses the named board reference. A displaced run
// (for example, a nested breach) owns its full position until reinstated.
const api = program.getSourceFile(join('engine', 'api.ts'))
const run = api.statements.find(node => ts.isTypeAliasDeclaration(node) && node.name.text === 'Run')
const records = new Map([['Run', describe(checker.getTypeAtLocation(run), true)]])
const sections = { records, cards, mechanics, selections }
const rendered = '{\n' + Object.entries(sections).map(([name, section]) =>
  '  "' + name + '": {\n' + Object.entries(sort([...section])).map(([key, value]) =>
    '    ' + JSON.stringify(key) + ': ' + JSON.stringify(value)).join(',\n') + '\n  }').join(',\n') + '\n}\n'
if (problems.length) throw Error(problems.join('\n'))
const path = 'engine/restore/progressContracts.json'
if (process.argv.includes('--write')) writeFileSync(path, rendered)
else if (readFileSync(path, 'utf8') !== rendered)
  throw Error('Saved position types changed. Review the diff after node --experimental-strip-types tests/checkProgressSchema.mjs --write')
console.log('Checked ' + cards.size + ' card progress, ' + mechanics.size + ' mechanic and ' +
  selections.size + ' decision schemas.')
