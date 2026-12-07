import { execFileSync } from 'node:child_process'
import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import ts from 'typescript'

// We discard the iterator at a decision. A caller that still has work must
// name it with follow(), including loop iterations and cleanup on unwinding.
function tailDelegation(node) {
  if (!node.asteriskToken) return false
  let statement = node.parent
  const returns = ts.isReturnStatement(statement)
  if ((!returns && !ts.isExpressionStatement(statement)) || statement.expression !== node) return false
  while (!ts.isFunctionLike(statement.parent)) {
    const parent = statement.parent
    if (ts.isTryStatement(parent)) return false
    if (!returns) {
      if (ts.isBlock(parent)) {
        const rest = parent.statements.slice(parent.statements.indexOf(statement) + 1)
        if (rest.length && !(rest.length === 1 && ts.isReturnStatement(rest[0]) && !rest[0].expression)) return false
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
const links = new Set(['Match', 'Game', 'Piece', 'Site', 'Run', 'Effect', 'Card', 'Definition', 'Subroutine', 'CascadeRow'])
const presentation = new Set(['Decision', 'Option', 'Action', 'View', 'Message', 'PickDetails', 'RuleChoice', 'Offer'])
const forbidden = /^(menu|prompt|caption|options|choices|label|declineLabel|pickGroup|pickHint|question|publicPurpose|handler|continuation)$|Message$/
function invalidField(type, seen = new Set()) {
  if (!type || seen.has(type)) return
  seen.add(type)
  const name = type.aliasSymbol?.name ?? type.symbol?.name
  if (presentation.has(name)) return name
  if (links.has(name)) return
  if (type.isUnionOrIntersection()) {
    for (const variant of type.types) {
      const bad = invalidField(variant, seen)
      if (bad) return bad
    }
  }
  if (!type.isClassOrInterface() && !(type.flags & ts.TypeFlags.Object)) return
  if (checker.isArrayType(type) || checker.isTupleType(type) || name === 'Map' || name === 'Set') {
    for (const item of checker.getTypeArguments(type)) {
      const bad = invalidField(item, seen)
      if (bad) return bad
    }
    return
  }
  if (type.isClass() || type.getCallSignatures().length) return
  for (const field of type.getProperties()) {
    if (forbidden.test(field.name)) return field.name
    const bad = invalidField(checker.getTypeOfSymbol(field), seen)
    if (bad) return field.name + '.' + bad
  }
}

const errors = []
let count = 0, questions = 0
for (const file of files) {
  if (file === join('engine', 'effects.ts')) continue
  const source = program.getSourceFile(file)
  function reject(node, message) {
    const { line } = source.getLineAndCharacterOfPosition(node.getStart())
    errors.push(file + ':' + (line + 1) + ' ' + message)
  }
  function visit(node) {
    if (ts.isYieldExpression(node)) {
      count++
      if (!tailDelegation(node)) reject(node, 'Use ask() for a decision or follow() for remaining work.')
    }
    if (ts.isCallExpression(node)) {
      const callee = node.expression.getText()
      let data
      if (callee === 'ask' || callee === 'domainQuestion') {
        questions++
        const [signature] = checker.getTypeAtLocation(node).getCallSignatures()
        if (!signature) reject(node, 'Missing typed question definition')
        else data = checker.getTypeOfSymbol(signature.parameters[0])
      } else if (callee === 'follow') data = checker.getTypeAtLocation(node.arguments[2])
      const bad = invalidField(data)
      if (bad) reject(node, 'Derive ' + bad + ' when opening the decision. Store rule facts only.')
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
}
if (errors.length) throw Error(errors.join('\n'))
console.log('Checked ' + questions + ' decision definitions and ' + count + ' rule delegations.')

// Exercise actual saves too. Static checks cannot see a newly captured
// callback or a lost reference to the same installed copy. Compare normal
// live answers after every restore against uninterrupted legacy recording.
for (const [seed, settings] of [[8, {}], [301, { BOT: 'hard', MANUAL: '1' }]]) {
  execFileSync(process.execPath, ['--experimental-strip-types', 'fuzz.ts', '1', String(seed)], {
    stdio: 'inherit',
    env: { ...process.env, CHECK_CONTINUATIONS: '1', ...settings },
  })
}
