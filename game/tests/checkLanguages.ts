import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import ts from 'typescript'
import { checkGameplay } from './checkGameplay.ts'
import { lessons } from '../story/lessons.ts'
import { puzzles } from '../puzzles/index.ts'
import releaseNotes from '../server/releaseNotes.json' with { type: 'json' }
import { translated, type Locale } from '../ui/i18n/messages.ts'
import { language, placeholders, rows, type Catalog } from '../ui/i18n/translator.ts'
import { centralAliases } from '../ui/i18n/table.ts'
import { cards } from '../catalog.ts'
import { cardRole } from '../ui/workshop/cardRole.ts'
import { heistCards } from '../heist/physical.ts'

// Audit source at check time. Server errors arrive as English strings, and
// the interface must still be able to display them after a language change.
const keys = new Map<string, string>()
const gameplay = new Map<string, string>()
const problems: string[] = []
const attributes = new Set(['title', 'aria-label', 'placeholder', 'alt'])
const literals = new Set(['Trace Seven', 'Second', 'Shift', 'Enter', 'Esc'])

// Include inferred literal unions (e.g. a variable choosing between two
// warnings). Unbounded content such as story lines is audited as data.
const paths = ['engine.ts', 'catalog.ts', 'decisionLabels.ts', 'main.tsx', 'server.ts']
for (const dir of ['ui', 'server', 'engine', 'heist', 'puzzles']) {
  for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' }))
    if (/\.tsx?$/.test(name) && !/^admin/i.test(name)) paths.push(join(dir, name))
}
const config = ts.readConfigFile('tsconfig.json', ts.sys.readFile).config
const options = ts.convertCompilerOptionsFromJson(config.compilerOptions, '.').options
const program = ts.createProgram(paths, options)
const checker = program.getTypeChecker()

function inspect(path: string) {
  const file = program.getSourceFile(path)!
  checkGameplay(path, file, problems, gameplay)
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
  function checkCall(key: ts.Expression, args?: ts.Expression) {
    const type = checker.getTypeAtLocation(key)
    const variants = type.isUnion() ? type.types : [type]
    const slots = new Set<string>()
    for (const variant of variants) {
      if (!variant.isStringLiteral()) continue
      if (/[a-z]/i.test(variant.value)) keys.set(variant.value, location(key))
      for (const hit of variant.value.matchAll(/\{(\w+)\}/g)) slots.add(hit[1])
    }
    if (!variants.every(v => v.isStringLiteral())) return
    const values = args && checker.getTypeAtLocation(args)
    if (values?.getStringIndexType()) return
    const supplied = values?.getProperties().map(p => p.name) ?? []
    if (supplied.length !== slots.size || supplied.some(name => !slots.has(name)))
      problems.push(location(key) + ' · expected slots [' + [...slots].join() + '], got [' + supplied.join() + ']')
  }
  function visit(node: ts.Node) {
    if (ts.isCallExpression(node) || ts.isNewExpression(node)) {
      const name = node.expression.getText().split('.').at(-1)
      if (node.arguments?.length && (name === 't' || name === 'tr' || name === 'inline'))
        checkCall(node.arguments[0], node.arguments[1])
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
    ts.forEachChild(node, visit)
  }
  visit(file)
}

for (const path of paths) inspect(path)
for (const card of Object.values(cards)) {
  const role = cardRole(card)
  if (!role) problems.push('Missing deckbuilding hint for ' + card.id)
  else keys.set(role, 'deckbuilding hint · ' + card.id)
}
for (const { id, title, intel = [], insight, hints } of puzzles) {
  for (const key of [title, ...intel, insight, ...hints])
    if (typeof key === 'string') keys.set(key, 'puzzle · ' + id)
}
for (const [name, lesson] of Object.entries(lessons))
  for (const step of lesson.steps)
    for (const key of [step.title, step.text, step.watch, ...Object.values(step.feedback ?? {})])
      if (key) keys.set(key, 'lesson · ' + name)
for (const { id, title, changes } of releaseNotes)
  for (const key of [title, ...changes]) keys.set(key, 'server/releaseNotes.json · ' + id)

// Some prints use ordinary nouns for the Runner's hand. Accept those and
// case endings in prose without making "hand" a Runner-only glossary link.
const runnerForms: Partial<Record<Locale, Record<string, string[]>>> = {
  de: { Grip: ['Griffs', 'Griffes'], Stack: ['Stapels'] },
  fr: { Grip: ['main'] },
  pl: { Grip: ['garści', 'garścią'], Stack: ['stosu', 'stosie', 'stosem'], Heap: ['sterty', 'stertę', 'stercie', 'stertą'] },
  ru: { Grip: ['рука', 'руке', 'руки', 'руку', 'рукой'], Stack: ['стека', 'стеке', 'стеку', 'стеком'], Heap: ['сброс', 'сброса', 'сбросе', 'сбросу', 'сбросом'] },
}
for (const locale of translated) {
  const catalog: Catalog = JSON.parse(readFileSync('data/languages/' + locale + '.json', 'utf8'))
  const { t, hasKey, card } = language(locale, catalog)
  // A named server must stay identifiable, even in a long ruling or
  // mission objective. Ordinary hand/deck labels and Heist Headquarters
  // are separate concepts. Accept local inflections and CJK particles.
  const zones = ['HQ', 'R&D', 'Archives', 'Grip', 'Stack', 'Heap'].map(label => {
    const runner = ['Grip', 'Stack', 'Heap'].includes(label)
    const variants = (runner ? runnerForms : centralAliases)[locale]?.[label]
    const forms = [t(label), ...(variants ?? [])]
    const names = forms.map(s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
    // "Effects stack" and "+2 grip" (a hand limit) do not name a pile.
    const prefix = runner ? "(?:from|into|in|to|on|of|Runner['’]s|the|your|their) " : ''
    const flags = runner ? 'iu' : 'u'
    const word = '[\\p{Script=Latin}\\p{Script=Cyrillic}]'
    return { label, source: new RegExp('\\b' + prefix + label + '\\b', flags),
      local: new RegExp('(?<!' + word + ')(?:' + names + ')(?!' + word + ')', flags) }
  })
  function checkZones(source: string, text: string) {
    for (const name of zones)
      if (name.source.test(source) && !name.local.test(text))
        problems.push(locale + ' · missing ' + t(name.label) + ' in translation of ' + source)
  }
  for (const [key, where] of gameplay) {
    if (!hasKey(key) && !Object.hasOwn(catalog, '[subroutine] ' + key))
      problems.push(where + ' · ' + locale + ' missing gameplay key ' + key)
  }
  for (const [key, where] of keys)
    if (!hasKey(key)) problems.push(where + ' · ' + locale + ' missing ' + key)
  for (const key of new Set([...keys.keys(), ...Object.keys(rows), ...Object.keys(catalog)])) {
    const text = t(key)
    if (!text.trim() || placeholders(text) !== placeholders(key) || (Object.hasOwn(catalog, key) && catalog[key] !== text))
      problems.push(locale + ' · invalid or shadowed translation of ' + key)
    if (!keys.get(key)?.startsWith('server/releaseNotes.json')) checkZones(key, text)
  }
  for (const printed of [...Object.values(cards), ...heistCards]) {
    const local = card(printed)
    checkZones(printed.text, local.text)
    printed.faces.forEach((face, i) => checkZones(face.text, local.faces[i].text))
  }
}
if (problems.length) throw Error(problems.join('\n'))
console.log('Checked ' + gameplay.size + ' gameplay keys, ' + keys.size + ' interface and error messages and all ' + translated.length + ' language packs.')
