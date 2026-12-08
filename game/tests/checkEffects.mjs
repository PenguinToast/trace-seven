import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join, sep } from 'node:path'
import ts from 'typescript'
import '../engine.ts'
import '../registry.ts'
import { cards } from '../catalog.ts'
import { catalog } from '../engine/effects.ts'
import { subroutineDefinitions } from '../engine/encounterSubs.ts'

// Keep these outside the capture tool. A rule fix can update reviewed
// outcomes without quietly replacing the old bytes under test.
const reviewed = {
  'recovery/coverage.json': 'ec4ea9da1a7392fdce11dad96c082d1bfc2b9cbc3fc89184eaee7e27a21a7892',
  'recovery/positions.br': 'd14a5b4b2b6cbdefd377e856b785f8824cd93b8746786abd97cf740989402882',
  'recovery/cases.json': 'c8b3f31a8e4e50b146108269636ba7a8768f40dc40002d0582ba8acd6311033a',
  'server/printIds.json': 'bafd13c3ea36c67e3609b51455dc7f96a216be4a1f52d155fb107484c13e54ca',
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
const config = ts.readConfigFile('tsconfig.json', ts.sys.readFile)
const { options } = ts.parseJsonConfigFileContent(config.config, ts.sys, '.')
const program = ts.createProgram(files, options)
const checker = program.getTypeChecker()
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
const arrows = subroutineDefinitions()
for (const [source, rule] of arrows.values()) {
  const printed = Object.hasOwn(cards, source)
  if (!printed && source !== 'granted' && source !== 'variable')
    errors.push('Unknown subroutine source ' + source)
  if (typeof rule === 'number' ? !printed || !Number.isInteger(rule) || rule < 1 : !ruleName(rule))
    errors.push('Invalid subroutine reference ' + JSON.stringify([source, rule]))
}

const effects = program.getSourceFile(join('engine', 'effects.ts'))
function effectCall(node) {
  // Resolve aliases and namespace imports as well as direct calls.
  const declaration = checker.getResolvedSignature(node)?.declaration
  if (!declaration) return
  const module = declaration.getSourceFile()
  const name = (ts.isVariableDeclaration(declaration.parent) ? declaration.parent : declaration).name?.getText()
  if (module === effects) return name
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

let count = 0, questions = 0
for (const file of files) {
  if (file === join('engine', 'effects.ts')) continue
  const printed = file.startsWith(join('engine', 'cards') + sep) && !file.startsWith(join('engine', 'cards', 'shared') + sep)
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
    if (ts.isYieldExpression(node)) {
      count++
      if (!tailDelegation(node)) reject(node, 'Only a domain resolution can own work across a decision.')
    }
    if (ts.isCallExpression(node)) {
      const callee = effectCall(node)
      let data
      if (printed && (callee === 'ask' || callee === 'domainQuestion')) {
        const intent = node.arguments[0]
        const fields = ts.isObjectLiteralExpression(intent) ? intent.properties : []
        const action = fields.find(p => p.name?.getText() === 'choose')
        if (!fields.some(p => p.name?.getText() === 'card' || p.name?.getText() === 'mechanic') ||
            !action || !ts.isPropertyAssignment(action) || !ts.isStringLiteralLike(action.initializer))
          reject(node, 'Declare the card or mechanic and the literal rule it owns.')
      }
      if (callee === 'ask' || callee === 'domainQuestion') {
        questions++
        const [signature] = checker.getTypeAtLocation(node).getCallSignatures()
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
// live answers after every restore against uninterrupted legacy recording.
for (const [seed, settings] of [[8, {}], [301, { BOT: 'hard', MANUAL: '1' }]]) {
  execFileSync(process.execPath, ['--experimental-strip-types', 'fuzz.ts', '1', String(seed)], {
    stdio: 'inherit',
    env: { ...process.env, CHECK_CONTINUATIONS: '1', ...settings },
  })
}
