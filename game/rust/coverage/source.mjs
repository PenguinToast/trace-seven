// Inventory is a read-only parse. No project modules or test fixtures are imported.
import { createHash } from 'node:crypto'
import { posix } from 'node:path'
import ts from 'typescript'

export const digest = text => createHash('sha256').update(text).digest('hex').slice(0, 24)
const syntax = ts.SyntaxKind

// Intentionally small literal evaluator. Unknown expressions remain open for
// observation. In particular, never execute a function to learn its return value.
function literal(n, env) {
  if (!n) return
  if (ts.isParenthesizedExpression(n) || ts.isAsExpression(n) || ts.isSatisfiesExpression(n))
    return literal(n.expression, env)
  if (ts.isIdentifier(n)) return env.get(n.text)
  if (ts.isStringLiteralLike(n)) return n.text
  if (ts.isNumericLiteral(n)) return Number(n.text)
  if (n.kind === syntax.TrueKeyword) return true
  if (n.kind === syntax.FalseKeyword) return false
  if (n.kind === syntax.NullKeyword) return null
  if (ts.isPrefixUnaryExpression(n)) {
    const value = literal(n.operand, env)
    if (typeof value === 'number' && n.operator === syntax.MinusToken) return -value
    if (value !== undefined && n.operator === syntax.ExclamationToken) return !value
  }
  if (ts.isArrayLiteralExpression(n)) {
    const array = []
    for (const item of n.elements) {
      const spread = ts.isSpreadElement(item)
      const value = literal(spread ? item.expression : item, env)
      if (value === undefined || (spread && !Array.isArray(value))) return
      if (spread) array.push(...value)
      else array.push(value)
      if (array.length > 2048) return
    }
    return array
  }
  if (ts.isObjectLiteralExpression(n)) {
    const record = new Map()
    for (const prop of n.properties) {
      const value = ts.isShorthandPropertyAssignment(prop) ? env.get(prop.name.text)
        : ts.isPropertyAssignment(prop) ? literal(prop.initializer, env) : undefined
      if (value === undefined || prop.name.text === undefined) return
      record.set(prop.name.text, value)
    }
    return Object.fromEntries(record)
  }
  if (ts.isCallExpression(n) && n.expression.getText() === 'Object.entries' && n.arguments.length === 1) {
    const object = literal(n.arguments[0], env)
    if (object && typeof object === 'object') return Object.entries(object)
  }
  if (ts.isPropertyAccessExpression(n) || ts.isElementAccessExpression(n)) {
    const o = literal(n.expression, env)
    const key = n.name?.text ?? literal(n.argumentExpression, env)
    if (o != null && key !== undefined && Object.hasOwn(o, key)) return o[key]
  }
  if (ts.isBinaryExpression(n)) {
    const a = literal(n.left, env)
    const b = literal(n.right, env)
    if (a === undefined || b === undefined) return
    if (n.operatorToken.kind === syntax.EqualsEqualsEqualsToken) return a === b
    if (n.operatorToken.kind === syntax.ExclamationEqualsEqualsToken) return a !== b
    if (n.operatorToken.kind === syntax.InKeyword && b && typeof b === 'object') return Object.hasOwn(b, a)
    if (n.operatorToken.kind === syntax.PlusToken && typeof a !== 'object' && typeof b !== 'object') return a + b
  }
  if (ts.isTemplateExpression(n)) {
    let value = n.head.text
    for (const span of n.templateSpans) {
      const part = literal(span.expression, env)
      if (part === undefined || typeof part === 'object') return
      value += String(part) + span.literal.text
    }
    return value
  }
  if (ts.isConditionalExpression(n)) {
    const test = literal(n.condition, env)
    if (test !== undefined) return literal(test ? n.whenTrue : n.whenFalse, env)
  }
}

function bind(name, value, target) {
  if (!name) return
  if (ts.isIdentifier(name)) target.set(name.text, value)
  else name.elements.forEach((item, i) => {
    if (ts.isOmittedExpression(item)) return
    const key = ts.isArrayBindingPattern(name) ? i : (item.propertyName ?? item.name).text
    bind(item.name, value?.[key], target)
  })
}

export function source(file, code, imports = new Map()) {
  const ast = ts.createSourceFile(file, code, ts.ScriptTarget.Latest, true)
  if (ast.parseDiagnostics.length) throw Error('Could not parse ' + file)
  const positions = new Map()
  const location = n => {
    const start = n.getStart(ast)
    if (!positions.has(start)) {
      const { line, character } = ast.getLineAndCharacterOfPosition(start)
      positions.set(start, file + ':' + (line + 1) + ':' + (character + 1))
    }
    return positions.get(start)
  }
  const probes = []
  const probe = (n, before, after) => probes.push([n.getStart(ast), n.end, before, after])
  const loop = (n, kind, values, name) => ({ at: location(n), kind, values, name })
  const sites = []
  const checks = new Map()
  const exports = new Map()
  const dispatchers = []
  let hasCounters = false
  const testFile = file.endsWith('.test.ts')
  function visit(n, env, loops, parent) {
    if (ts.isImportDeclaration(n)) {
      const module = imports.get(posix.join(posix.dirname(file), n.moduleSpecifier.text))
      const names = n.importClause?.namedBindings
      if (module && names && ts.isNamedImports(names)) for (const item of names.elements)
        env.set(item.name.text, module.get((item.propertyName ?? item.name).text))
      return
    }
    if (ts.isBlock(n) || ts.isFunctionLike(n)) env = new Map(env)
    if (ts.isVariableStatement(n)) {
      for (const d of n.declarationList.declarations) {
        const v = n.declarationList.flags & ts.NodeFlags.Const ? literal(d.initializer, env) : undefined
        bind(d.name, v, env)
        if (n.modifiers?.some(m => m.kind === syntax.ExportKeyword)) bind(d.name, v, exports)
      }
    }
    if (ts.isForStatement(n) && n.initializer && ts.isVariableDeclarationList(n.initializer) &&
      n.initializer.declarations.length === 1 && /\bassert[.(]/.test(n.statement.getText(ast))) {
      const { name, initializer } = n.initializer.declarations[0]
      if (ts.isIdentifier(name) && initializer && ts.isNumericLiteral(initializer)) {
        const counter = loop(n, 'counter', n.condition, name)
        // A generator driver iterates until completion. Its step number
        // belongs to the current case, not to a parameter in the caller.
        const c = n.condition
        if (!testFile && c && ts.isPrefixUnaryExpression(c) && c.operator === syntax.ExclamationToken &&
          ts.isPropertyAccessExpression(c.operand) && c.operand.name.text === 'done')
          dispatchers.push(counter.at)
        hasCounters = true
        probe(n.statement, '{globalThis.__t7Inventory.enter("' + counter.at + '",' + name.text + ');try{',
          '}finally{globalThis.__t7Inventory.leave()}}')
        if (n.condition && ts.isBinaryExpression(n.condition) && n.condition.left.getText(ast) === name.text &&
          [syntax.LessThanToken, syntax.LessThanEqualsToken].includes(n.condition.operatorToken.kind) &&
          n.incrementor?.getText(ast) === name.text + '++') {
          const start = Number(initializer.text)
          const end = literal(n.condition.right, env)
          const count = end - start + Number(n.condition.operatorToken.kind === syntax.LessThanEqualsToken)
          if (Number.isInteger(count) && count > 0 && count <= 2048)
            counter.series = Array.from({ length: count }, (_, i) => start + i)
        }
        visit(n.statement, env, [...loops, counter], parent)
        return
      }
    }
    if (ts.isForOfStatement(n) && !n.awaitModifier) {
      const name = n.initializer.declarations?.[0]?.name
      const body = loop(n, 'of', n.expression, name)
      probe(n.expression, 'globalThis.__t7Inventory.loop("' + body.at + '",(', '))')
      visit(n.expression, env, loops, parent)
      visit(n.statement, env, [...loops, body], parent)
      return
    }
    if (ts.isCallExpression(n)) {
      const callee = n.expression.getText(ast)
      if (callee.endsWith('.forEach') && n.arguments.length) {
        const fn = n.arguments[0]
        const body = loop(n, 'each', n.expression.expression, fn.parameters?.[0]?.name)
        probe(fn, 'globalThis.__t7Inventory.each("' + body.at + '",(', '))')
        visit(n.expression, env, loops, parent)
        visit(fn, env, [...loops, body], parent)
        return
      }
      if (testFile && /^test(?:\.(?:only|skip|todo))?$/.test(callee) && !parent &&
        !ts.findAncestor(n, a => ts.isFunctionLike(a) && a.parameters.some(p => p.name.getText(ast) === 'test'))) {
        const registration = location(n)
        probe(n.expression, 'globalThis.__t7Inventory.register("' + registration + '",', ')')
        const site = { ts: registration.slice(0, registration.lastIndexOf(':')), registration,
          digest: digest(n.getText(ast)), title: n.arguments[0]?.getText(ast), scenarios: [], assertions: [] }
        sites.push(site)
        for (const frame of expand(loops, env)) {
          const title = literal(n.arguments[0], frame.env)
          const test = { title: typeof title === 'string' ? title : null, assertions: [], ...frame.data }
          site.scenarios.push(test)
          visit(n.arguments.at(-1), frame.env, [], test)
        }
        site.assertions = [...new Set(site.scenarios.flatMap(s => s.assertions.map(a => a.at)))]
        return
      }
      if (/^(?:assert(?:\.strict)?|t\.assert)(?:\.\w+)?$/.test(callee)) {
        const at = location(n)
        if (!checks.has(at)) {
          checks.set(at, { at, kind: callee, digest: digest(n.getText(ast)) })
          let object = n.expression
          while (ts.isPropertyAccessExpression(object)) object = object.expression
          probe(object, 'globalThis.__t7Inventory.hit("' + at + '",', ')')
        }
        if (parent) for (const frame of expand(loops, env)) parent.assertions.push({ at, ...frame.data })
      }
    }
    ts.forEachChild(n, child => visit(child, env, loops, parent))
  }
  visit(ast, new Map(), [], null)
  // An outer loop can register several titles. Apply source insertions once.
  const edits = Array.from(new Map(probes.map(p => [p.join('\0'), p])).values())
  return { sites, checks, exports, dispatchers, plan: { hash: digest(code), edits, hasCounters } }
}

function expand(loops, env) {
  let frames = [{ env, data: { params: {}, path: [] } }]
  for (const { at, values, name, kind, series } of loops) {
    const next = []
    for (const frame of frames) {
      let array = kind === 'counter' ? series : literal(values, frame.env)
      // For "for (const g of [live, restored])", the variable name identifies
      // the case without requiring access to either match object. This also
      // covers assert.fail sentinels which correctly never run.
      const symbolic = !array && values && ts.isArrayLiteralExpression(values) &&
        values.elements.every(item => ts.isIdentifier(item) || ts.isCallExpression(item))
      if (symbolic) array = values.elements.map(item => ({ expression: item.getText() }))
      if (!Array.isArray(array) || !array.length || next.length + array.length > 4096) {
        next.push({ ...frame, data: { ...frame.data, unresolved: at } })
        continue
      }
      array.forEach((value, i) => {
        const names = new Map()
        bind(name, value, names)
        const params = Object.fromEntries(names)
        if (!names.size || names.has('undefined') || array.indexOf(value) !== array.lastIndexOf(value)) params['@' + at] = i
        const keys = { ...frame.data.params, ...params }
        // Keep the addressed key/value pair, not the entire parent table
        // repeated under every nested Object.entries expansion.
        if (values && ts.isCallExpression(values) && values.expression.getText() === 'Object.entries' &&
          values.arguments[0] && ts.isIdentifier(values.arguments[0])) delete keys[values.arguments[0].text]
        next.push({ env: symbolic ? frame.env : new Map([...frame.env, ...names]), data: { ...frame.data,
          params: keys, path: [...frame.data.path, [at, series ? value : i]] } })
      })
    }
    frames = next
  }
  return frames
}
