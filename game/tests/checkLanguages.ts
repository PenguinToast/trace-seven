import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import ts from 'typescript'
import { checkGameplay } from './checkGameplay.ts'
import { translated } from '../ui/i18n/messages.ts'
import { language } from '../ui/i18n/translator.ts'
import type { Catalog } from '../ui/i18n/prose.ts'

// Audit source at check time. Server errors arrive as English strings, and
// the interface must still be able to display them after a language change.
const keys = new Map<string, string>()
const gameplay = new Map<string, string>()
const problems: string[] = []
const attributes = new Set(['title', 'aria-label', 'placeholder', 'alt'])
const literals = new Set(['Trace Seven', 'Second', 'Shift', 'Enter', 'Esc'])

function inspect(path: string) {
  const file = ts.createSourceFile(path, readFileSync(path, 'utf8'), ts.ScriptTarget.Latest, true)
  checkGameplay(file, problems, gameplay)
  if (path.startsWith('engine/') || path.startsWith('heist/')) return
  const location = (node: ts.Node) => path + ':' + (file.getLineAndCharacterOfPosition(node.getStart()).line + 1)
  function message(node: ts.Node | undefined, raw = false): void {
    if (!node) return
    if (ts.isJsxExpression(node)) return message(node.expression, raw)
    if (ts.isConditionalExpression(node)) {
      message(node.whenTrue, raw)
      message(node.whenFalse, raw)
    } else if (raw && ts.isBinaryExpression(node)) {
      if (node.operatorToken.kind === ts.SyntaxKind.PlusToken) message(node.left, raw)
      message(node.right, raw)
    } else if (ts.isStringLiteralLike(node) || ts.isJsxText(node)) {
      if (!/[a-z]/i.test(node.text)) return
      if (!raw) keys.set(node.text, location(node))
      else {
        const label = node.text.trim().replace(/&(?:nbsp|lt|gt|amp);/g, '')
        if (/[a-z]{2}/i.test(label) && !literals.has(label) && !label.startsWith('https://'))
          problems.push(location(node) + ' · untranslated text ' + label)
      }
    } else if (raw && /^(?:\w+\.)?(?:notice|error)$/.test(node.getText())) {
      problems.push(location(node) + ' · untranslated ' + node.getText())
    }
  }
  function visit(node: ts.Node) {
    if (ts.isCallExpression(node) || ts.isNewExpression(node)) {
      const name = node.expression.getText().split('.').at(-1)
      if (name === 't' || name === 'tr' || name === 'report' || name === 'Invalid') message(node.arguments?.[0])
      if (name === 'check' || name === 'phrase' || name === 'AccountError' || name === 'Invalid')
        message(node.arguments?.[1])
      if (name === 'Error' && /(?:^|[\\/])(client|profile|importReplay|replayFile)\.ts$/.test(path))
        message(node.arguments?.[0])
    }
    if (ts.isJsxAttribute(node) && attributes.has(node.name.getText())) message(node.initializer, true)
    if (ts.isJsxText(node) || (ts.isJsxExpression(node) && !ts.isJsxAttribute(node.parent))) {
      // LessonText and the field guide's Term translate their own children.
      const owner = ts.isJsxElement(node.parent) && node.parent.openingElement.tagName.getText()
      if (owner === 'LessonText' || owner === 'Term') {
        if (ts.isJsxText(node)) {
          const key = node.text.trim().replace(/&amp;/g, '&').replace(/\s*\n\s*/g, ' ')
          keys.set(key, location(node))
        } else message(node)
      } else message(node, true)
    }
    if (ts.isVariableDeclaration(node) && node.type?.getText() === 'ReleaseNotes' && node.initializer) {
      const release = (part: ts.Node) => {
        if (ts.isStringLiteralLike(part)) message(part)
        else ts.forEachChild(part, release)
      }
      release(node.initializer)
    }
    ts.forEachChild(node, visit)
  }
  visit(file)
}

for (const dir of ['ui', 'server', 'engine', 'heist']) {
  for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' }))
    if (/\.tsx?$/.test(name) && !/^admin/i.test(name)) inspect(join(dir, name))
}
inspect('engine.ts')
inspect('decisionLabels.ts')
inspect('main.tsx')
inspect('server.ts')

const slots = (s: string) => s.match(/\{\w+\}/g)?.sort().join()
for (const locale of translated) {
  const catalog: Catalog = JSON.parse(readFileSync('data/languages/' + locale + '.json', 'utf8'))
  const { t, known, hasKey } = language(locale, catalog)
  for (const [key, where] of gameplay) {
    if (!hasKey(key) && !Object.hasOwn(catalog, '[subroutine] ' + key))
      problems.push(where + ' · ' + locale + ' missing gameplay key ' + key)
  }
  for (const [key, where] of keys)
    if (!known(key)) problems.push(where + ' · ' + locale + ' missing ' + key)
  for (const key of new Set([...keys.keys(), ...Object.keys(catalog)])) {
    const text = t(key)
    if (!text.trim() || slots(text) !== slots(key) || (Object.hasOwn(catalog, key) && catalog[key] !== text))
      problems.push(locale + ' · invalid or shadowed translation of ' + key)
  }
}
if (problems.length) throw Error(problems.join('\n'))
console.log('Checked ' + gameplay.size + ' gameplay keys, ' + keys.size + ' interface and error messages and all ' + translated.length + ' language packs.')
