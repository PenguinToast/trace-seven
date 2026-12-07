// Lower the existing typed card programs into resumable server frames. The
// first pass uses TypeScript's generator lowering (including try/finally,
// loops and yield*). The second gives closures explicit shared scope objects
// and registers static factories. No code or source text travels with saves.
import ts from 'typescript'
import { readFileSync, mkdirSync, writeFileSync, renameSync } from 'node:fs'
import { dirname, relative, resolve, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createHash } from 'node:crypto'

const root = fileURLToPath(new URL('../', import.meta.url))
const out = resolve(root, '.rules')
const output = file => resolve(out, file.replace(/\.ts$/, '.mjs'))
const imports = (dir, file) => './' + relative(dir, file).replaceAll('\\', '/')
const compile = file => file === 'registry.ts' || ['heist/rules.ts', 'heist/effects.ts'].includes(file) ||
  (file.startsWith('engine/') && !['engine/ask.ts', 'engine/continuation.ts', 'engine/errors.ts'].includes(file))
const hash = s => createHash('sha256').update(s).digest('base64url').slice(0, 12)

function lower(file, source) {
  const parsed = ts.createSourceFile(file, source, ts.ScriptTarget.Latest)
  function check(node) {
    if (ts.isYieldExpression(node) && !node.asteriskToken)
      throw Error(file + ': only ask/offer may suspend for input. Delegate with yield*.')
    ts.forEachChild(node, check)
  }
  check(parsed)
  const text = ts.transpileModule(source, {
    fileName: file, compilerOptions: {
      target: ts.ScriptTarget.ES5, module: ts.ModuleKind.ESNext, downlevelIteration: true,
      removeComments: true, newLine: ts.NewLineKind.LineFeed,
    },
  }).outputText
  return text
}

// Bind the lowered JavaScript, including synthetic iterator and loop locals.
// Never rewrite tokens by name alone. Two nested effects can both bind "p".
function emit(file, source, checker, visit) {
  const dir = dirname(output(file))
  let prelude = 'import { bind as $bind, register as $register, registerType as $type, generator as __generator, values as __values } from ' +
    JSON.stringify(imports(dir, resolve(root, 'engine/continuation.ts'))) + '\n'
  let postlude = ''
  const closures = new Map(), locals = new Map(), refs = new Map(), skip = new Set()
  const names = new Map()
  const isFn = n => ts.isFunctionExpression(n) || ts.isFunctionDeclaration(n)
  function functionName(n) {
    const path = []
    if (n.name) path.push(n.name.text)
    for (let a = n.parent; a && !isFn(a); a = a.parent) {
      if (ts.isVariableDeclaration(a) || ts.isPropertyAssignment(a)) path.unshift(a.name.getText())
      else if (ts.isBinaryExpression(a) && a.operatorToken.kind === ts.SyntaxKind.EqualsToken) {
        path.unshift(a.left.getText().replace('.prototype.', '.'))
        break
      } else if (ts.isCallExpression(a) && a.expression.getText() === '__generator') path.unshift('resume')
    }
    return path.join('.') || 'callback'
  }
  function discover(n, parent) {
    let owner = parent
    if (isFn(n)) {
      const base = (parent?.name ?? file.slice(0,-3)) + '/' + functionName(n)
      const index = names.get(base) || 0
      names.set(base, index+1)
      owner = { node:n, name:base + (index ? '#' + index : ''), parent, depth:(parent?.depth ?? -1)+1,
        captured:new Map(), needs:new Map(), hoisted:[] }
      closures.set(n, owner)
      if (parent && ts.isFunctionDeclaration(n)) parent.hoisted.push(owner)
    }
    if (owner && (ts.isVariableDeclaration(n) || ts.isParameter(n) || (parent && ts.isFunctionDeclaration(n)))) {
      const symbol = checker.getSymbolAtLocation(n.name)
      if (symbol) locals.set(symbol, { owner:ts.isFunctionDeclaration(n) ? parent : owner, declaration:n })
    }
    ts.forEachChild(n, child => discover(child, owner))
  }
  for (const n of source.statements) {
    if (ts.isVariableStatement(n)) {
      const name = n.declarationList.declarations[0].name.getText()
      if (name.startsWith('__')) { skip.add(n); continue }
    }
    discover(n)
  }
  function analyze(n, owner) {
    if (skip.has(n)) return
    owner = closures.get(n) || owner
    if (ts.isIdentifier(n) && owner) {
      const local = locals.get(checker.getSymbolAtLocation(n))
      if (local && n.parent.name !== n && !(ts.isPropertyAccessExpression(n.parent) && n.parent.name === n)) {
        refs.set(n,local)
        if (local.owner !== owner) {
          local.owner.captured.set(n.text,local)
          for (let p = owner; p !== local.owner; p = p.parent) {
            if (!p) throw Error('Invalid capture ' + file + ' ' + n.text)
            if (!p.needs.has(local.owner)) p.needs.set(local.owner,new Set())
            p.needs.get(local.owner).add(n.text)
          }
        }
      }
    }
    ts.forEachChild(n, child => analyze(child,owner))
  }
  analyze(source)
  const scope = f => '$s' + f.depth
  const slot = (f,n) => scope(f) + '.' + n
  function programId(f, shape) {
    const tokens = []
    function scan(node) {
      if (isFn(node)) {
        tokens.push('closure', functionName(node))
        return
      }
      if (node.getChildCount() === 0) tokens.push(node.getText())
      else for (const child of node.getChildren()) scan(child)
    }
    scan(f.node.body)
    return hash(JSON.stringify([f.name, shape, tokens]))
  }
  function factory(f) {
    if (f.code) return f.code
    const deps = [...f.needs.keys()].sort((a,b)=>a.depth-b.depth)
    const args = deps.map(scope).join(',')
    const shape = deps.map(d=>[d.depth,[...f.needs.get(d)].sort()])
    // Two switches with the same number of cases can resume at different
    // effects. Bind the instruction stream, including jumps, handlers and
    // suspended calls. A helper's implementation is versioned separately.
    const id = JSON.stringify(programId(f, shape))
    f.code = '$bind(' + id + (args ? ',' + args : '') + ')'
    const body = renderFunction(f)
    prelude += '$register(' + id + ',(' + args + ') => ' + body + ',' + JSON.stringify(shape.map(([,keys]) => keys)) + ')\n'
    return f.code
  }
  function renderFunction(f) {
    let init = ''
    if (f.captured.size) {
      const params = f.node.parameters.filter(p=>f.captured.has(p.name.text)).map(p=>p.name.text)
      init = 'var ' + scope(f) + ' = {' + params.join(',') + '};'
    }
    for (const h of f.hoisted) {
      const n = h.node.name.text
      init += (f.captured.has(n) ? slot(f,n) : 'var '+n) + ' = ' + factory(h) + ';'
    }
    const block = children(f.node.body)
    return 'function' + (f.node.name ? ' '+f.node.name.text : '') + '(' +
      f.node.parameters.map(p=>p.getText()).join(',') + '){' + init + block.slice(1)
  }
  function children(n) {
    let result = '', pos = n.getStart()
    ts.forEachChild(n, child => {
      result += source.text.slice(pos,child.getStart()) + render(child)
      pos = child.end
    })
    return result + source.text.slice(pos,n.end)
  }
  function render(n) {
    if (ts.isImportDeclaration(n) || (ts.isExportDeclaration(n) && n.moduleSpecifier)) {
      const spec = n.moduleSpecifier.text
      if (!spec.startsWith('.')) return n.getText()
      const dep = relative(root,resolve(root, dirname(file), spec)).replaceAll('\\','/')
      if (compile(dep)) visit(dep)
      return n.getText().replace(n.moduleSpecifier.getText(), JSON.stringify(imports(dir,compile(dep) ? output(dep) : resolve(root,dep))))
    }
    if (skip.has(n)) {
      const key = n.declarationList.declarations[0].name.text
      return key === '__generator' || key === '__values' ? '' : n.getText()
    }
    const f = closures.get(n)
    if (f) {
      if (ts.isFunctionDeclaration(n)) {
        if (f.parent) return ''
        const name = n.name.text
        const id = JSON.stringify(programId(f, []))
        postlude += '$register(' + id + ',() => ' + name + '); $bind(' + id + ')\n'
        return (n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword) ? 'export ' : '') + renderFunction(f)
      }
      return factory(f)
    }
    if (ts.isVariableDeclaration(n) && n.initializer) {
      const local = locals.get(checker.getSymbolAtLocation(n.name))
      if (local?.owner.captured.has(n.name.text))
        return n.name.text + ' = ' + slot(local.owner,n.name.text) + ' = ' + render(n.initializer)
    }
    const ref = refs.get(n)
    if (ref?.owner.captured.has(n.text)) {
      const value = slot(ref.owner,n.text)
      return ts.isCallExpression(n.parent) && n.parent.expression === n ? '(0,'+value+')' : value
    }
    return children(n)
  }
  const body = source.statements.map(render).join('\n')
  for (const n of source.statements) {
    if (ts.isVariableStatement(n)) {
      const d = n.declarationList.declarations[0]
      if (d.initializer?.getText().startsWith('(function (') && d.initializer.getText().includes('function '+d.name.text+'('))
        postlude += '$type(' + JSON.stringify(file + '/' + d.name.text) + ',' + d.name.text + ')\n'
    }
  }
  return prelude + body + '\n' + postlude
}

export function compilePrograms(entry, read) {
  const modules = new Map()
  function visit(file) {
    if (modules.has(file)) return
    const js = lower(file, read(file))
    const unit = ts.createSourceFile(file + '.js',js,ts.ScriptTarget.Latest,true,ts.ScriptKind.JS)
    modules.set(file, unit)
    for (const n of unit.statements) if (ts.isImportDeclaration(n) || (ts.isExportDeclaration(n) && n.moduleSpecifier)) {
      const spec = n.moduleSpecifier.text
      if (!spec.startsWith('.')) continue
      const dep = relative(root,resolve(root, dirname(file),spec)).replaceAll('\\','/')
      if (compile(dep)) visit(dep)
    }
  }
  visit(entry)
  const opts = { allowJs:true, checkJs:true, noResolve:true, noLib:true }
  const host = ts.createCompilerHost(opts)
  host.getSourceFile = name => modules.get(name.slice(0,-3))
  const program = ts.createProgram([...modules.keys()].map(f=>f+'.js'), opts, host)
  const checker = program.getTypeChecker()
  const programs = new Map()
  for (const [file, unit] of modules) programs.set(file, emit(file,unit,checker,visit))
  return programs
}

export function compileRules() {
  const programs = compilePrograms('engine/match.ts', file => readFileSync(resolve(root, file), 'utf8'))
  for (const [file, compiled] of programs) {
    const dst = output(file)
    mkdirSync(dirname(dst),{recursive:true})
    const tmp = dst + '.' + process.pid
    writeFileSync(tmp,compiled)
    renameSync(tmp,dst)
  }
  const manifest = join(out,'manifest.json')
  const tmp = manifest + '.' + process.pid
  writeFileSync(tmp, JSON.stringify([...programs.keys()]))
  renameSync(tmp, manifest)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) compileRules()
