import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import test from 'node:test'
import ts from 'typescript'
import { checkInterface, checkRenderedTitles } from '../checkInterface.ts'
import { checkDisabled } from '../checkDisabled.ts'
import { checkGameplay } from '../checkGameplay.ts'
import { opaque } from '../../engine/messageFormat.ts'
import { language } from '../../ui/i18n/translator.ts'
import german from '../../data/languages/de.json' with { type: 'json' }

test('a deck name identical to a printed title stays literal beside a public card reference', () => {
  const { t, title } = language('de', german)
  const userDeck = 'Offworld Office'
  const local = title({ id: 'offworld_office' })
  assert.notEqual(local, userDeck)
  assert.equal(t('{deck} · {card}', { deck: opaque(userDeck), card: local }), userDeck + ' · ' + local)
})

function fixture(path: string, text: string) {
  const sources = new Map([[resolve(path), text]])
  for (const module of ['ui/i18n/slots.ts', 'ui/disabled.ts', 'engine/messageFormat.ts'])
    sources.set(resolve(module), ts.sys.readFile(fileURLToPath(new URL('../../' + module, import.meta.url)))!)
  const options = { strict: true, noLib: true, types: [], jsx: ts.JsxEmit.Preserve }
  const host = ts.createCompilerHost(options)
  host.fileExists = file => sources.has(resolve(file))
  host.directoryExists = () => true
  host.readFile = file => sources.get(resolve(file))
  const program = ts.createProgram([...sources.keys()], options, host)
  return { program, file: program.getSourceFile(path)!, checker: program.getTypeChecker() }
}

test('translation slots reject unresolved text through shortcuts, aliases and forwarded maps', () => {
  // Type-check examples without putting broken call sites in application code.
  const path = 'ui/i18n/translator.ts'
  const text = `
    import { display, type LocalizedTitle, type PrintedTitle } from './slots'
    import { opaque, catalogKey } from '../../engine/messageFormat'
    type Face = { title: string }
    declare const face: Face, local: LocalizedTitle, user: string
    declare const spelling: PrintedTitle
    declare const bag: { [key: string]: string }
    declare const safe: { [key: string]: LocalizedTitle }
    declare const deck: { title: string }
    const { title: alias } = face
    const printed: string = face.title
    const t = (key: string, args: object) => key
    const lookup = t
    function inline(key: string, args: object) { return args }
    lookup('{0}', { 0: local })
    inline('{0}', { 0: opaque(deck.title) })
    t('{0}', { 0: display(user.length.toString()) })
    t('{0}', safe)
    t('{0}', { 0: 3 })
    declare const section: string
    declare function names(text: string): string
    names(lookup('{0}', { 0: opaque(user) })) // reject
    lookup(catalogKey(section), {})
    lookup(section, {}) // reject
    lookup(printed, {}) // reject
    lookup(local, {}) // reject
    lookup(catalogKey(printed), {}) // reject
    lookup(catalogKey('Use ' + section), {}) // reject
    lookup(catalogKey(opaque(user)), {}) // reject
    t('{0}', { 0: catalogKey(section) }) // reject
    lookup('{0}', { 0: face.title }) // reject
    inline('{0}', { 0: user }) // reject
    t('{0}', { 0: 'Cleaver' }) // reject
    t('{0}', { ...bag }) // reject
    t('{0}', bag) // reject
    opaque(printed) // reject
    display(alias) // reject
    display('Cleaver') // reject
    display(face.title + ' #1') // reject
    t('{0}', { 0: spelling }) // reject
    display(spelling) // reject
    function label(card: Face): string { return card.title }
    const wrapped = (card: Face) => label(card)
    display(wrapped(face)) // reject
  `
  const { file, checker } = fixture(path, text)
  const lines = text.split('\n')
  for (const statement of file.statements) if (ts.isExpressionStatement(statement)) {
    const errors: string[] = []
    function inspect(node: ts.Node) {
      if (ts.isCallExpression(node)) checkInterface(node, checker, errors)
      ts.forEachChild(node, inspect)
    }
    inspect(statement)
    const line = lines[file.getLineAndCharacterOfPosition(statement.getStart()).line]
    assert.equal(!!errors.length, line.includes('// reject'), line + ' ' + errors.join(', '))
  }
})

test('visible and accessible card labels retain their source through UI helpers', () => {
  const path = 'ui/probe.tsx'
  const text = `
    import type { LocalizedTitle } from './i18n/slots'
    type Face = { title: string }
    declare const face: Face, resolved: (card: Face) => LocalizedTitle
    declare const list: { map(label: (c: Face) => string): string[] }
    function source(c: Face): string { const { title } = c; return title }
    const label = (c: Face) => source(c)
    const safe = (c: Face): string => resolved(c)
    const a = <span>{label(face)}</span> // reject
    const b = <button aria-label={label(face)} /> // reject
    const c = <span>{list.map(source)}</span> // reject
    const d = <span>{list.map(safe)}</span>
    const e = <button aria-label={safe(face)} />
  `
  const { file, checker } = fixture(path, text)
  const errors: string[] = []
  function inspect(node: ts.Node) {
    checkRenderedTitles(node, checker, errors)
    ts.forEachChild(node, inspect)
  }
  inspect(file)
  expectRejections(path, text, errors)
})

test('live message producers cannot emit unclassified strings or forge disclosed card references', () => {
  const path = 'engine/probe.ts'
  const text = `
    import { msg as say, named, opaque, type Message, type OpaqueString } from './messageFormat'
    type Face = { title: string }
    declare const face: Face, name: string, disclosed: Message
    const { title } = face
    const fields = { card: title }
    say('Use {0}', disclosed)
    say('Deck {0}', opaque(name))
    say('Use ' + title) // reject
    named('Use {card}', { ...fields }) // reject
    say('Use {0}', opaque(title)) // reject
    say('Use {0}', name as OpaqueString) // reject
    say('@card', name) // reject
    say('@legacy', title) // reject
    const forged: Message = { key: name } // reject
  `
  const { file, checker } = fixture(path, text)
  const errors: string[] = []
  checkGameplay(path, file, errors, new Map(), checker)
  expectRejections(path, text, errors)
})

test('commands cannot rely on aria-disabled or unexplained flags to stop activation', () => {
  const path = 'ui/probe.tsx'
  const text = `
    import { pending, visibleLimit } from './disabled'
    import { display } from './i18n/slots'
    declare function DisabledButton(props: object): void
    declare function t(key: string): string
    declare const busy: boolean, amount: number
    const props = { disabled: busy };
    <button disabled={pending(busy)} />;
    <button disabled={visibleLimit(amount === 0, 'count')} />;
    <DisabledButton reason={t('Need a credit')} />;
    <button disabled={amount < 4} />; // reject
    <fieldset {...props} />; // reject
    <button aria-disabled={pending(busy)} />; // reject
    <DisabledButton />; // reject
    <DisabledButton reason="Need a credit" />; // reject
    <DisabledButton reason={display('Need a credit')} />; // reject
    <DisabledButton reason={t('Unavailable')} />; // reject
    <DisabledButton reason={busy ? 'Unavailable' : ''} />; // reject
  `
  const { program } = fixture(path, text)
  const errors: string[] = []
  checkDisabled(program, errors)
  expectRejections(path, text, errors)
})

function expectRejections(path: string, text: string, errors: string[]) {
  for (const [i, line] of text.split('\n').entries())
    assert.equal(errors.some(e => e.startsWith(path + ':' + (i + 1) + ' ')),
      line.includes('// reject'), line + ' · ' + errors.join(', '))
}
