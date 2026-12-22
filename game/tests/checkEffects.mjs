import { ruleIndex } from '../engine/ruleIndex.ts'
import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join, sep } from 'node:path'
import ts from 'typescript'
import '../engine.ts'
import { registry } from '../registry.ts'
import { checkRepeatedChoices } from './audit/repeatedChoices.mjs'
import { sharedStateCheck } from './audit/sharedState.mjs'
import { cards } from '../catalog.ts'
import { catalog } from '../engine/effects.ts'

checkRepeatedChoices(registry)

// Start with an empty module cache. Following the real import graph also
// catches a pack pulled in indirectly by a shared utility or re-export.
for (const layer of ['match', 'playback']) {
  execFileSync(process.execPath, ['--experimental-strip-types', '--input-type=module', '-e', `
    import { registerHooks } from 'node:module'
    registerHooks({ resolve(specifier, context, next) {
      const result = next(specifier, context)
      const { url } = result
      if (url.endsWith('/registry.ts') || ('${layer}' === 'match' ? url.includes('/engine/cards/') :
        ['api', 'effects', 'match', 'ruleIndex'].some(name => url.endsWith('/engine/' + name + '.ts'))))
        throw Error('${layer} must load independently: ' + context.parentURL + ' imports ' + specifier)
      return result
    } })
    await import('./engine/${layer}.ts')
  `], { stdio: 'inherit' })
}

// The two storage-first processes exchange real saved bytes. Each has a
// different implementation of the same compound arrow.
function fresh(first, role, input) {
  return execFileSync(process.execPath, ['--experimental-strip-types', 'tests/recovery/installation.mjs',
    first, String(ruleIndex().subroutines.size), ...(role ? [role] : [])], { input })
}
fresh('engine.ts')
fresh('server/recording.ts')
fresh('engine/restore/position.ts', 'read', fresh('engine/restore/positionLinks.ts', 'write'))

// Keep these outside the capture tool. A rule fix can update reviewed
// outcomes without quietly replacing the old bytes under test.
const reviewed = {
  'recovery/coverage.json': '16b86c5f08d0c789ee89dd11c3b9a9cdf8c0c731d2a752803c2f779a4cbf092d',
  'recovery/positions.br': '622ac95d77432b630cb4008d5f3dd8779621a15b009f5eb3469ad5ff64e183ff',
  'recovery/menuOrder.json': '43318e9a5be2fb39ae0ece021152a0dee4e9d2c2dd85af6d7c6992c641e46158',
  'recovery/cases.json': 'b720ede8b1e0e5f7959001bb5f61b9357d4a64e09ceb230018a4275ce2366226',
  'server/printIds.json': '0f05c60ae1f44c58848bb393adb9a41040b1dfe198c4f2f6c22d282ea9ef2edc',
}
for (const [path, digest] of Object.entries(reviewed)) {
  const bytes = readFileSync(new URL(path, import.meta.url))
  if (createHash('sha256').update(bytes).digest('hex') !== digest)
    throw Error('Review the compatibility change in tests/' + path + ' before updating its digest in checkEffects.mjs')
}

// We discard the iterator at a decision. A caller that still has work must
// own the interrupted transaction. Only tail delegation can discard the caller.
function tailDelegation(node) {
  if (!node.asteriskToken) return false
  let statement = node.parent
  let returns = ts.isReturnStatement(statement)
  if ((!returns && !ts.isExpressionStatement(statement)) || statement.expression !== node) return false
  while (!ts.isFunctionLike(statement.parent)) {
    const parent = statement.parent
    if (ts.isTryStatement(parent)) return false
    if (!returns) {
      if (ts.isBlock(parent)) {
        const rest = parent.statements.slice(parent.statements.indexOf(statement) + 1)
        if (rest.length === 1 && ts.isReturnStatement(rest[0]) && !rest[0].expression) returns = true
        else if (rest.length) return false
      } else if (!ts.isIfStatement(parent)) return false
    }
    statement = parent
  }
  return true
}

// Follow the actual parameter type through aliases, destructuring, nested
// records and arrays. Game objects and registered printed rules are links.
// Encoding checks their concrete state separately at the save boundary.
const files = ['engine', 'heist'].flatMap(dir =>
  readdirSync(dir, { recursive: true }).filter(name => name.endsWith('.ts')).map(name => join(dir, name)))
files.push('registry.ts')
const config = ts.readConfigFile('tsconfig.json', ts.sys.readFile)
const { options } = ts.parseJsonConfigFileContent(config.config, ts.sys, '.')
const program = ts.createProgram(files, options)
const checker = program.getTypeChecker()
const printedState = sharedStateCheck(cards, checker)
const links = new Set(['Match', 'Game', 'Piece', 'Site', 'Run', 'Card', 'Subroutine', 'CascadeRow'])
const presentation = new Set(['Decision', 'Option', 'Action', 'View', 'Message', 'PickDetails', 'RuleChoice', 'Offer'])
const forbidden = new Set([
  'menu', 'prompt', 'caption', 'options', 'choices', 'label', 'declineLabel', 'pickGroup', 'pickHint', 'question',
  'publicPurpose', 'menuIndex', 'optionIndex', 'choiceIndex', 'selectedIndex', 'handler', 'handlerId', 'callback',
  'continuation', 'resume', 'stage', 'programCounter', 'pc', 'exec', 'resolve', 'cleanup', 'functionName',
])
// A breach can have an access index, but a printed effect must identify
// its selected card, server, amount or other rule value independently.
const cardControl = /^(i|j|idx|index|step|phase|cursor|answer|mode|state)$/
function controlField(key, printed) {
  return forbidden.has(key) || key.endsWith('Message') || printed && cardControl.test(key)
}
function invalidField(type, printed, seen = new Set()) {
  if (!type || seen.has(type)) return
  seen.add(type)
  const name = type.aliasSymbol?.name ?? type.symbol?.name
  if (presentation.has(name)) return name
  if (links.has(name)) return
  if (type.isUnionOrIntersection()) {
    for (const variant of type.types) {
      const bad = invalidField(variant, printed, seen)
      if (bad) return bad
    }
  }
  if (!type.isClassOrInterface() && !(type.flags & ts.TypeFlags.Object)) return
  if (checker.isArrayType(type) || checker.isTupleType(type) || name === 'Map' || name === 'Set') {
    for (const item of checker.getTypeArguments(type)) {
      const bad = invalidField(item, printed, seen)
      if (bad) return bad
    }
    return
  }
  if (type.getCallSignatures().length) return 'callback'
  if (type.isClass()) return
  for (const index of checker.getIndexInfosOfType(type)) {
    const bad = invalidField(index.type, printed, seen)
    if (bad) return bad
  }
  for (const field of type.getProperties()) {
    if (controlField(field.name, printed)) return field.name
    const bad = invalidField(checker.getTypeOfSymbol(field), printed, seen)
    if (bad) return field.name + '.' + bad
  }
}

const errors = []
// A card can own one progress type regardless of how many times it can
// pause. Only actual printed cards and shared mechanics can own work.
const { choices, mechanics, cards: prints } = catalog()
const controlWord = /(^|-)(after|before|stage|exec|handler|step|resume|callback|menu|confirm|prompt|choice|question|then|done|finish|begin|continuation)(-|$)/
function ruleName(name) {
  return typeof name === 'string' && /^[a-z][a-z0-9]*(-[a-z0-9]+)*$/.test(name) && !controlWord.test(name)
}
for (const card of prints) if (!Object.hasOwn(cards, card)) errors.push('Unknown card owner ' + card)
for (const name of mechanics) if (!ruleName(name)) errors.push('Invalid mechanic ' + name)
for (const choice of choices) {
  if (choice.card && !Object.hasOwn(cards, choice.card)) errors.push('Unknown card print ' + choice.card)
  if (!ruleName(choice.choose) || choice.card && choice.mechanic) errors.push('Invalid choice ' + JSON.stringify(choice))
}

// Printed arrows have one-based positions. Extra arrows name the rule
// granting them, including generic variable and granted end-run arrows.
const arrows = ruleIndex().subroutines
for (const { ref: [source, rule] } of arrows.values()) {
  const printed = Object.hasOwn(cards, source)
  if (!printed && source !== 'granted' && source !== 'variable')
    errors.push('Unknown subroutine source ' + source)
  if (typeof rule === 'number' ? !printed || !Number.isInteger(rule) || rule < 1 : !ruleName(rule))
    errors.push('Invalid subroutine reference ' + JSON.stringify([source, rule]))
}

const effects = program.getSourceFile(join('engine', 'effects.ts'))
const publicQuestions = program.getSourceFile(join('engine', 'publicQuestion.ts'))
function effectCall(node) {
  // Resolve aliases and namespace imports as well as direct calls.
  const declaration = checker.getResolvedSignature(node)?.declaration
  if (!declaration) return
  const module = declaration.getSourceFile()
  const name = (ts.isVariableDeclaration(declaration.parent) ? declaration.parent : declaration).name?.getText()
  if (module === effects) return name
  if (module === publicQuestions && (name === 'publicQuestion' || name === 'optionalQuestion')) return 'publicQuestion'
  if (module === publicQuestions && name === 'repeatedQuestion') return 'ask'
}

// A helper may construct an installed Definition, but it cannot privately
// register how to finish a card. Inspect the value type, including aliases
// and arrays of effects. Ordinary per-game collections stay local.
function executable(type, seen = new Set()) {
  if (seen.has(type)) return false
  seen.add(type)
  if (type.isUnionOrIntersection()) return type.types.some(t => executable(t, seen))
  if (type.getCallSignatures().length) return true
  if (!(type.flags & ts.TypeFlags.Object)) return false
  if (checker.isArrayType(type) || checker.isTupleType(type))
    return checker.getTypeArguments(type).some(t => executable(t, seen))
  return type.getProperties().some(f => executable(checker.getTypeOfSymbol(f), seen))
}
function privateRegistry(node) {
  const type = checker.getTypeAtLocation(node.name)
  if (type.getCallSignatures().length) return false
  if (['Map', 'WeakMap'].includes(type.symbol?.name))
    return executable(checker.getTypeArguments(type)[1])
  const values = type.getStringIndexType()
  if (!values || values.symbol?.name === 'Definition' || values.aliasSymbol?.name === 'Definition') return false
  return executable(values)
}

// Check actual print IDs and names, including future packs. Historical
// caption conversion keeps its own frozen vocabulary. A choice or verb
// (e.g. the Heist action “extract”) can share a spelling with a card.
const cardNames = new Set(Object.values(cards).flatMap(card => [card.id, card.title]))
// Check whole titles inside prose, too. Matching on word boundaries keeps
// ordinary words like “credit” from accidentally matching a shorter name.
const titles = Object.values(cards).map(card => card.title).filter(name => name.length >= 4)
const embeddedTitle = new RegExp('(?<![\\p{L}\\d])(?:' + titles.map(name => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|') + ')(?![\\p{L}\\d])', 'u')
function printedBranch(node) {
  if (ts.isPropertyAccessExpression(node) && cardNames.has(node.name.text))
    return ['registry', 'cards', 'winLabels'].includes(node.expression.getText())
  if (!ts.isStringLiteralLike(node)) return false
  // The breach phase and its log message predate the identically named breaker.
  if (node.text === 'breach' || node.text === 'Breach {servers}') return false
  const parent = node.parent
  if (node.text === 'window' && ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.InKeyword) return false
  // The run's success phase and event predate the Success operation.
  if (node.text === 'success' && (
    ts.isCaseClause(parent) && parent.parent.parent.expression.getText() === 'edge.event' ||
    ts.isBinaryExpression(parent) && (
      parent.operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken && parent.left.getText() === 'event' ||
      parent.operatorToken.kind === ts.SyntaxKind.EqualsToken && parent.left.getText() === 'r.phase'
    ))) return false
  // These lowercase trace fields are event names, never card lookups.
  if (ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken &&
      (node.text === "expose" && parent.left.getText() === "event" ||
       node.text === "uninstall" && parent.left.getText() === "this.mechanic")) return false
  if (!cardNames.has(node.text)) return embeddedTitle.test(node.text)
  if (ts.isCaseClause(parent)) return parent.parent.parent.expression.getText() !== 'mode'
  if (ts.isCallExpression(parent)) return ['cardName', 'L.card', 'msg', 'L.msg'].includes(parent.expression.getText())
  return ts.isBinaryExpression(parent) || ts.isElementAccessExpression(parent) || ts.isArrayLiteralExpression(parent)
}

let count = 0, questions = 0
for (const file of files) {
  const core = file.startsWith('engine' + sep) && !file.startsWith(join('engine', 'cards') + sep) &&
    !/^(legacy|historicalActions|replayPhraseMap|replayLogPhrases)/.test(file.slice('engine/'.length))
  const engineInternals = file === join('engine', 'effects.ts')
  const printed = file.startsWith(join('engine', 'cards') + sep) && !file.startsWith(join('engine', 'cards', 'shared') + sep)
  const shared = core || file.startsWith(join('engine', 'cards', 'shared') + sep) ||
    file === 'registry.ts' || file === join('heist', 'rules.ts')
  const source = program.getSourceFile(file)
  function reject(node, message) {
    const { line } = source.getLineAndCharacterOfPosition(node.getStart())
    errors.push(file + ':' + (line + 1) + ' ' + message)
  }
  if (file.startsWith(join('engine', 'cards') + sep) ||
      file.startsWith('heist' + sep) && source.statements.some(statement => ts.isImportDeclaration(statement) &&
        /\/engine\/effects\.ts$/.test(statement.moduleSpecifier.text))) {
    for (const statement of source.statements) {
      if (!ts.isVariableStatement(statement)) continue
      for (const entry of statement.declarationList.declarations)
        if (privateRegistry(entry)) reject(entry, 'Put interruptible rules on the printed Definition or a shared domain mechanic.')
    }
  }
  function visit(node) {
    if (core && printedBranch(node)) reject(node, 'Move printed behavior and wording to the owning rule.')
    // Printed definitions can use private marks. Initial flags passed to
    // a shared run constructor must still describe a game mechanic.
    const initialFlags = printed && ts.isPropertyAssignment(node) && node.parent.parent.name?.text === 'flags'
    if (shared || initialFlags) {
      const key = printedState(node)
      if (key) reject(node, `Card-specific state "${key}" belongs on the owning rule. Share the mechanic instead.`)
    }
    if (engineInternals) return ts.forEachChild(node, visit)
    if (ts.isYieldExpression(node)) {
      count++
      if (!tailDelegation(node)) reject(node, 'Only a domain resolution can own work across a decision.')
    }
    if (ts.isCallExpression(node)) {
      const callee = effectCall(node)
      let data
      const question = callee === 'ask' || callee === 'domainQuestion' || callee === 'publicQuestion'
      if (printed && question) {
        const intent = node.arguments[0]
        const fields = ts.isObjectLiteralExpression(intent) ? intent.properties : []
        const action = fields.find(p => p.name?.getText() === 'choose')
        if (!fields.some(p => p.name?.getText() === 'card' || p.name?.getText() === 'mechanic') ||
            !action || !ts.isPropertyAssignment(action) || !ts.isStringLiteralLike(action.initializer))
          reject(node, 'Declare the card or mechanic and the literal rule it owns.')
      }
      if (question && source !== publicQuestions) {
        questions++
        const owner = callee === 'publicQuestion'
          ? checker.getTypeOfPropertyOfType(checker.getTypeOfSymbol(checker.getResolvedSignature(node).parameters[1]), 'resolve')
          : checker.getTypeAtLocation(node)
        const [signature] = owner.getCallSignatures()
        if (!signature) reject(node, 'Missing typed question definition')
        else data = checker.getTypeOfSymbol(signature.parameters[0])
      } else if (callee === 'cardRule' || callee === 'mechanic') {
        if (callee === 'mechanic' && printed) reject(node, 'Use the printed ability as the owner.')
        const boundary = node.arguments[2]
        const owns = boundary && ts.isObjectLiteralExpression(boundary)
          ? boundary.properties.find(field => field.name?.getText() === 'owns')?.initializer : boundary
        const [contract] = owns ? checker.getTypeAtLocation(owns).getCallSignatures() : []
        if (!contract?.parameters.length) reject(node, 'Missing interruption contract')
        const [signature] = checker.getTypeAtLocation(node.arguments[1]).getCallSignatures()
        if (!signature?.parameters.length) reject(node, 'Missing typed domain state')
        else data = checker.getTypeOfSymbol(signature.parameters[0])
      }
      const bad = invalidField(data, printed)
      if (bad) reject(node, 'Derive ' + bad + ' when opening the decision. Store rule facts only.')
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
}
if (!questions || !choices.length || !prints.length || !mechanics.length) throw Error('No decision declarations found')
if (errors.length) throw Error(errors.join('\n'))
console.log('Checked ' + prints.length + ' cards, ' + mechanics.length + ' mechanics, ' + choices.length + ' choices, ' + arrows.size + ' subroutines, ' +
  questions + ' decision definitions and ' + count + ' rule delegations.')

// Exercise actual saves too. Static checks cannot see a newly captured
// callback or a lost reference to the same installed copy. Compare normal
// live answers after every restore against uninterrupted play. Reverse
// only the restored menu on two seeds to catch positional answers.
for (const [seed, settings] of [
  [8, { REORDER_MENU: '1' }], [301, { BOT: 'hard', MANUAL: '1', REORDER_MENU: '1' }],
  [10109, {}], // A trash cost and damage both open reactions.
  [50217, { BOT: 'easy' }], // A rez discount pauses inside a forfeit trigger.
]) {
  execFileSync(process.execPath, ['--experimental-strip-types', 'fuzz.ts', '1', String(seed)], {
    stdio: 'inherit',
    env: { ...process.env, CHECK_CONTINUATIONS: '1', ...settings },
  })
}
