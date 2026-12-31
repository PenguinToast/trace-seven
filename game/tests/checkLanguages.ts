import hints from '../data/browserHints.ts'
import type { Message } from '../engine/messageFormat.ts'
import { localizedCatalog } from '../data/localizedCatalog.ts'
import { readdirSync } from 'node:fs'
import { join, sep } from 'node:path'
import ts from 'typescript'
import { checkDisabled } from './checkDisabled.ts'
import { checkGameplay } from './checkGameplay.ts'
import { checkInterface, isInterfaceCall, checkRenderedTitles, textAttributes } from './checkInterface.ts'
import { lessons } from '../story/lessons.ts'
import { puzzles } from '../puzzles/index.ts'
import releaseNotes from '../server/releaseNotes.json' with { type: 'json' }
import rebootGuides from '../data/rebootGuides.json' with { type: 'json' }
import { sparring } from '../lists.ts'
import { translated, type Locale } from '../ui/i18n/messages.ts'
import { language, placeholders, rows, type Catalog } from '../ui/i18n/translator.ts'
import { notesOnly } from '../ui/localeData.ts'
import { glossaryForms } from '../ui/i18n/glossaryForms.ts'
import { literalCardNames } from '../ui/i18n/cards.ts'
import { compactName } from '../ui/cards/names.ts'
import { nameMatch } from '../ui/cards/nameMatches.ts'
import { normalize } from '../searchText.ts'
import { shortClauses } from '../ui/i18n/abilityShort.ts'
import { identityReminder } from '../ui/table/identityReminders.ts'
import { glossaryEntry, lessonTerms, type Term } from '../ui/table/lessonTerms.ts'
import { cards, cardName, printedFace, workshopCards, factions, setNames } from '../catalog.ts'
import { cardPrintings } from '../poolPrintings.ts'
import { heistCards } from '../heist/physical.ts'
import { systems } from '../heist/systems.ts'
import { corpPlans } from '../heist/plans.ts'

// Audit source at check time. Server errors arrive as English strings, and
// the interface must still be able to display them after a language change.
const keys = new Map<string, string>()
const gameplay = new Map<string, string>()
const directLabels = new Map<string, string>()
// Exact faction, plan and Heist system labels are independent catalog entries.
// Sentences referring to those labels still need a slot.
const standalone = new Set<string>([
  ...Object.values(factions), ...Object.values(corpPlans).map(p => p.title), ...Object.values(systems).map(s => s.name),
])
const problems: string[] = []
// Reprint products can lack a stock card or rotation named after them.
for (const prints of Object.values(cardPrintings)) for (const print of prints!) {
  const name = setNames[print.set]
  if (name) keys.set(name, 'card printing ' + print.code)
  else problems.push('Missing set name for printing ' + print.code)
}
const literals = new Set(['Trace Seven', 'Second', 'Shift', 'Enter', 'Esc'])

// Include inferred literal unions (e.g. a variable choosing between two
// warnings). Unbounded content such as story lines is audited as data.
const paths = readdirSync('.').filter(name => /\.tsx?$/.test(name) && !/^admin/i.test(name))
for (const dir of ['ui', 'server', 'engine', 'heist', 'puzzles', 'ai', 'story']) {
  for (const name of readdirSync(dir, { recursive: true, encoding: 'utf8' }))
    if (/\.tsx?$/.test(name) && !/^admin/i.test(name)) paths.push(join(dir, name).split(sep).join('/'))
}
const config = ts.readConfigFile('tsconfig.json', ts.sys.readFile).config
const options = ts.convertCompilerOptionsFromJson(config.compilerOptions, '.').options
const program = ts.createProgram(paths, options)
const checker = program.getTypeChecker()
checkDisabled(program, problems)

function inspect(path: string) {
  const file = program.getSourceFile(path)!
  checkGameplay(path, file, problems, gameplay, checker)
  if (/^(engine|ai|story)\//.test(path) && path !== 'story/coach.ts') return
  const location = (node: ts.Node) => path + ':' + (file.getLineAndCharacterOfPosition(node.getStart()).line + 1)
  function message(node: ts.Node | undefined, raw = false): void {
    if (!node) return
    if (ts.isJsxExpression(node)) return message(node.expression, raw)
    if (ts.isConditionalExpression(node)) {
      message(node.whenTrue, raw)
      message(node.whenFalse, raw)
    } else if (raw && ts.isTemplateExpression(node)) {
      message(node.head, true)
      for (const span of node.templateSpans) {
        message(span.expression, true)
        message(span.literal, true)
      }
    } else if (raw && ts.isBinaryExpression(node)) {
      if (node.operatorToken.kind === ts.SyntaxKind.PlusToken) message(node.left, raw)
      message(node.right, raw)
    } else if (ts.isStringLiteralLike(node) || ts.isJsxText(node) || ts.isTemplateLiteralToken(node)) {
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
    const outer = key.parent.parent
    // Authored prose may resolve names after translation. Do not apply
    // that transformation to labels interpolating player-entered text.
    const resolvesNames = ts.isCallExpression(outer) && outer.expression.getText().split('.').at(-1) === 'names'
    for (const variant of variants) {
      if (!variant.isStringLiteral()) continue
      if (/[a-z]/i.test(variant.value)) keys.set(variant.value, location(key))
      // Banner here means the profile background.
      if (!resolvesNames &&
          !(variant.value === 'Banner' && (path === 'ui/profile.ts' || path === 'ui/account/Personalize.tsx')))
        directLabels.set(variant.value, location(key))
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
    if (path === 'story/coach.ts' && ts.isReturnStatement(node) && node.expression) {
      const type = checker.getTypeAtLocation(node.expression)
      for (const variant of type.isUnion() ? type.types : [type])
        if (variant.isStringLiteral()) keys.set(variant.value, location(node))
    }
    checkRenderedTitles(node, checker, problems)
    if (ts.isCallExpression(node) || ts.isNewExpression(node)) {
      const name = node.expression.getText().split('.').at(-1)
      if (ts.isCallExpression(node)) {
        const lookup = isInterfaceCall(node, checker)
        checkInterface(node, checker, problems, lookup)
        if (lookup && node.arguments.length) checkCall(node.arguments[0], node.arguments[1])
      }
      if (name === 't' || name === 'tr' || name === 'report' || name === 'Invalid') message(node.arguments?.[0])
      if (name === 'check' || name === 'phrase' || name === 'AccountError' || name === 'Invalid')
        message(node.arguments?.[1])
      if (name === 'Error' && /(?:^|[\\/])(client|profile|importReplay|replayFile)\.ts$/.test(path))
        message(node.arguments?.[0])
    }
    if (ts.isJsxAttribute(node) && textAttributes.has(node.name.getText())) message(node.initializer, true)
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

// Data-driven board messages can depend on the public face, seat and
// available width. Inspect their slots even if no sampled deal shows them.
function boardMessage(catalog: Map<string, string>, where: string, { key, args }: Message) {
  if (key !== '@join' && key !== '@card') catalog.set(key, where)
  for (const part of Object.values(args ?? {})) if (typeof part === 'object') boardMessage(catalog, where, part)
}
for (const { id, type, faces } of Object.values(cards)) {
  if (type !== 'identity') continue
  for (let face = 0; face <= faces.length; face++) {
    const cue = identityReminder({ id, face })
    if (!cue) problems.push('Missing identity reminder · ' + id + ' face ' + face)
    else for (const [variant, message] of Object.entries(cue))
      if (message) boardMessage(keys, `identity reminder · ${id} face ${face} ${variant}`, message)
  }
}
for (const [id, actions] of Object.entries(hints.turnActions)) {
  for (const { label, help } of actions) {
    if (label) boardMessage(gameplay, 'browser hint · ' + id, label)
    for (const part of help ?? []) boardMessage(gameplay, 'browser hint · ' + id, part)
  }
}
for (const [id, { trigger, warning }] of Object.entries(hints.lockdowns)) {
  boardMessage(gameplay, 'browser hint · ' + id, trigger)
  boardMessage(gameplay, 'browser hint · ' + id, warning)
}
for (const [key, where] of gameplay) {
  if (!standalone.has(key) && literalCardNames(key).length) problems.push(where + ' · use a public card slot in ' + key)
}
for (const { id, title, intel = [], insight, hints } of puzzles) {
  for (const key of [title, ...intel, insight, ...hints])
    if (typeof key === 'string') keys.set(key, 'puzzle · ' + id)
}
for (const [name, lesson] of Object.entries(lessons))
  for (const step of lesson.steps)
    for (const key of [step.title, step.text, step.watch, ...Object.values(step.feedback ?? {})])
      if (key) keys.set(key, 'lesson · ' + name)
for (const [id, { plan, watch }] of Object.entries(rebootGuides))
  for (const key of [plan, watch]) keys.set(key, 'data/rebootGuides.json · ' + id)
for (const [id, { name, plan, opening, watch, counter }] of Object.entries(sparring))
  for (const key of [name, plan, opening, watch, counter])
    if (key) keys.set(key, 'sparring guide · ' + id)
for (const [full, short] of shortClauses) {
  if (placeholders(full) !== placeholders(short)) problems.push('Ability button changes a slot · ' + full)
  keys.set(short, 'ui/i18n/abilityShort.ts · ' + full)
}
for (const key of notesOnly) {
  const where = keys.get(key) ?? gameplay.get(key)
  if (where) problems.push(where + ' · keep this release note key shared in ui/localeData.ts · ' + key)
}
for (const { id, title, changes } of releaseNotes)
  for (const key of [title, ...changes]) keys.set(key, 'server/releaseNotes.json · ' + id)

// Some prints use ordinary nouns for the Runner's hand. Accept those and
// case endings in prose without making "hand" a Runner-only glossary link.
const ordinaryPileNames: Partial<Record<Locale, Record<string, string[]>>> = {
  fr: { Grip: ['main'] },
  ru: { Grip: ['рука', 'руке', 'руки', 'руку', 'рукой'], Heap: ['сброс', 'сброса', 'сбросе', 'сбросу', 'сбросом'] },
}
// The workshop, table and structured log take different routes to the same
// public design. Exercise all three, including reverses and catalogue-only
// titles. No choice of language or game format should make them ambiguous.
function checkNames(lang: ReturnType<typeof language>) {
  const labels = new Map<string, string>()
  for (const c of Object.values(workshopCards)) {
    const local = lang.card(c)
    for (const [i, record] of [local, ...local.faces].entries()) {
      const face = { id: c.id, face: i, uid: '' }
      const original = printedFace(c, i)
      const label = lang.title(face)
      const key = label.normalize()
      const previous = labels.get(key)
      if (previous && previous !== original.title)
        problems.push(lang.locale + ' · indistinguishable names for ' + previous + ' and ' + original.title)
      labels.set(key, original.title)
      const logLabel: string = lang.translate(cardName(original))
      if (record.title !== label || lang.name(original.title) !== label || logLabel !== label)
        problems.push(lang.locale + ' · inconsistent workshop, table or log name for ' + original.title)
      if (record.printedTitle && compactName(face, label) !== label)
        problems.push(lang.locale + ' · shortened qualifier for ' + original.title)
    }
    for (const name of new Set([local.title, c.title, lang.printedTitle(c), local.alias])) {
      if (name && nameMatch(c, normalize(name), lang) !== 'exact')
        problems.push(lang.locale + ' · cannot find ' + c.id + ' by ' + name)
    }
  }
}
checkNames(language('en'))
for (const locale of translated) {
  const catalog: Catalog = localizedCatalog(locale)
  const lang = language(locale, catalog)
  checkNames(lang)
  const { t, hasKey, card } = lang
  for (const label of Object.keys(glossaryForms[locale] ?? {}))
    if (glossaryEntry(label)?.label !== label) problems.push(locale + ' · unknown glossary term ' + label)
  // A named server must stay identifiable, even in a long ruling or
  // mission objective. Ordinary hand/deck labels and Heist Headquarters
  // are separate concepts. Accept local inflections and CJK particles.
  const zones = ['HQ', 'R&D', 'Archives', 'Grip', 'Stack', 'Heap'].map(label => {
    const runner = ['Grip', 'Stack', 'Heap'].includes(label)
    const forms = [t(label), ...(glossaryForms[locale]?.[label] ?? []), ...(ordinaryPileNames[locale]?.[label] ?? [])]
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
  for (const [key, where] of new Map([...directLabels, ...gameplay])) {
    if (standalone.has(key)) continue
    for (const name of literalCardNames(t(key))) {
      if (lang.name(name) !== name)
        problems.push(where + ' · ' + locale + ' embeds ' + name + ' outside a card slot in ' + key)
    }
  }
  for (const [key, where] of keys)
    if (!hasKey(key)) problems.push(where + ' · ' + locale + ' missing ' + key)
  for (const key of new Set([...keys.keys(), ...Object.keys(rows), ...Object.keys(catalog)])) {
    const text = t(key)
    if (!text.trim() || placeholders(text) !== placeholders(key) || (Object.hasOwn(catalog, key) && catalog[key] !== text))
      problems.push(locale + ' · invalid or shadowed translation of ' + key)
    if (!keys.get(key)?.startsWith('server/releaseNotes.json')) checkZones(key, text)
  }
  // PrintedRules links each paragraph independently. Root must remain
  // distinguishable from the contents of a central. Other terms can be
  // paraphrased, so report those gaps for review only on request.
  const audit = process.argv.includes('--glossary')
  const gaps = new Map<string, number>()
  function checkRules(source: string, text: string, title: string) {
    const lines = text.split('\n')
    for (const [i, line] of source.split('\n').entries()) {
      if (!audit && !/\broots?\b/i.test(line)) continue
      const expected = new Set<Term>(), linked = new Set<Term>()
      lessonTerms(line, expected)
      lessonTerms(lines[i] ?? '', linked, lang, line)
      for (const term of expected) if (!linked.has(term)) {
        if (term.label === 'Root') problems.push(locale + ' · missing Root link in ' + title)
        if (audit) gaps.set(term.label, (gaps.get(term.label) ?? 0) + 1)
      }
    }
  }
  for (const printed of [...Object.values(cards), ...heistCards]) {
    const local = card(printed)
    const faces = [local, ...local.faces]
    for (const [i, face] of [printed, ...printed.faces].entries()) {
      checkZones(face.text, faces[i].text)
      // Heist systems display outcomes instead of the printed rules.
      if (printed.set !== 'heist') checkRules(face.text, faces[i].text, face.title)
    }
  }
  if (audit) console.log(locale, [...gaps].sort((a, b) => b[1] - a[1]).map(([term, n]) => term + ' ' + n).join(', '))
}
if (problems.length) throw Error(problems.join('\n'))
console.log('Checked ' + gameplay.size + ' gameplay keys, ' + keys.size + ' interface and error messages and all ' + translated.length + ' language packs.')
