import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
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

const errors = []
let count = 0
for (const dir of ['engine', 'heist']) {
  for (const name of readdirSync(dir, { recursive: true })) {
    const file = join(dir, name)
    if (!file.endsWith('.ts') || file === join('engine', 'effects.ts')) continue
    const source = ts.createSourceFile(file, readFileSync(file, 'utf8'), ts.ScriptTarget.Latest, true)
    function visit(node) {
      if (ts.isYieldExpression(node)) {
        count++
        if (!tailDelegation(node)) {
          const { line } = source.getLineAndCharacterOfPosition(node.getStart())
          errors.push(file + ':' + (line + 1) + ' Use request() for questions and follow() for remaining work.')
        }
      }
      ts.forEachChild(node, visit)
    }
    visit(source)
  }
}
if (errors.length) throw Error(errors.join('\n'))
console.log('Checked ' + count + ' rule delegations for unsaved work.')

// Exercise actual saves too. Static checks cannot see a newly captured
// callback or a lost reference to the same installed copy. Compare normal
// live answers after every restore against uninterrupted legacy recording.
for (const [seed, settings] of [[8, {}], [301, { BOT: 'hard', MANUAL: '1' }]]) {
  execFileSync(process.execPath, ['--experimental-strip-types', 'fuzz.ts', '1', String(seed)], {
    stdio: 'inherit',
    env: { ...process.env, CHECK_CONTINUATIONS: '1', ...settings },
  })
}
