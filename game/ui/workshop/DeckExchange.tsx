import { useCardArt } from '../cards/artwork.ts'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cards, deckStats, fixedList, formats, validate, type Deck } from '../../catalog.ts'
import { deckEndpoint, exportOctgn, fetchDeck, readDeck } from '../deckExchange.ts'
import { exportList, parseList } from '../deckText.ts'
import { defaultFormat, FormatPicker } from '../formatRules.tsx'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import './exchange.css'

const maxLength = 256 * 1024
const tooLarge = 'Choose a single deck under 256 KB.'
const message = (e: unknown) => e instanceof Error ? e.message : 'Couldn’t read this deck.'

function Summary({ deck }: { deck: Deck }) {
  const cardArt = useCardArt()
  const identity = cards[deck.identity]
  const issues = validate(deck).length
  return <div className={'exchangeSummary ' + deck.side}>
    <img src={cardArt(identity.art)} alt="" />
    <div>
      <h3>{deck.name || 'Untitled deck'}</h3>
      <span>{identity.title}</span>
      <div>{deckStats(deck).size} cards · {formats[deck.format]} · {issues
        ? <span className="ws-warning">{issues} {issues === 1 ? 'issue' : 'issues'} to fix</span>
        : <b><Glyph name="check" /> Legal</b>}</div>
    </div>
  </div>
}

function preview(input: string, format: string, name?: string) {
  if (!input.trim()) return {}
  try {
    if (input.length > maxLength) throw Error(tooLarge)
    const endpoint = deckEndpoint(input)
    return endpoint ? { endpoint } : { deck: name ? parseList(input, format, name) : readDeck(input, format) }
  } catch (e) { return { error: message(e) } }
}

export function ImportDeck({ initialFormat, load, focusField, close }: {
  focusField: boolean
  initialFormat: string
  load: (deck: Deck) => void
  close: () => void
}) {
  const [format, setFormat] = useState(fixedList(initialFormat) ? defaultFormat : initialFormat)
  const [input, edit] = useState('')
  const [sourceFile, setSourceFile] = useState<{ filename: string; deckName: string }>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const request = useRef<AbortController | null>(null)
  const file = useRef<HTMLInputElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const result = useMemo(() => preview(input, format, sourceFile?.deckName), [input, format, sourceFile])
  const problem = error || result.error
  useEffect(() => {
    if (focusField) field.current?.focus()
    return () => request.current?.abort()
  }, [focusField])

  function change(text: string) {
    edit(text)
    if (!text.trim()) setSourceFile(undefined)
    setError('')
  }
  async function openFile(source: File) {
    setBusy(true)
    try {
      if (source.size > maxLength) throw Error(tooLarge)
      const text = await source.text()
      if (!text.trim()) throw Error('This file is empty. Choose another deck.')
      const deck = readDeck(text, format, source.name)
      setSourceFile({ filename: source.name, deckName: deck.name })
      change(exportList(deck))
    } catch (e) {
      change('')
      setError(message(e))
    }
    finally { setBusy(false) }
  }
  async function submit() {
    if (busy) return
    if (result.deck) return load(result.deck)
    if (!result.endpoint) return
    const controller = request.current = new AbortController()
    const timeout = setTimeout(() => controller.abort('timeout'), 12000)
    setBusy(true)
    setError('')
    try {
      const deck = await fetchDeck(result.endpoint, format, controller.signal)
      if (!controller.signal.aborted) load(deck)
    } catch (e) {
      setError(controller.signal.reason === 'timeout' ? 'NetrunnerDB timed out. Try again or paste the list.' : message(e))
    } finally {
      clearTimeout(timeout)
      setBusy(false)
    }
  }

  return <Modal label="Import deck" close={close}>
    <div className="deckExchange">
      <h2>Import deck</h2>
      <p>Paste a published or shared NetrunnerDB link. For a private deck, paste the list or open an exported file.</p>
      <textarea ref={field} aria-label="NetrunnerDB link or decklist" spellCheck={false} autoCapitalize="off"
        readOnly={busy} value={input} onChange={e => change(e.target.value)}
        onPaste={() => setSourceFile(undefined)}
        placeholder={'https://netrunnerdb.com/en/decklist/…\n\nor paste an identity and card quantities'}
        onKeyDown={e => {
          if (e.key !== 'Enter' || e.nativeEvent.isComposing) return
          if (result.endpoint || (result.deck && (e.ctrlKey || e.metaKey))) {
            e.preventDefault()
            void submit()
          }
        }} />
      <div className="exchangeFiles">
        <input hidden type="file" accept=".txt,.md,.json,.o8d,text/plain" ref={file} onChange={e => {
          const selected = e.target.files?.[0]
          e.target.value = ''
          if (selected) void openFile(selected)
        }} />
        <button onClick={() => file.current?.click()} disabled={busy}><Glyph name="folder" /> Open file</button>
        <span>{sourceFile?.filename || 'Text, Markdown, OCTGN or JSON'}</span>
        {input && !busy && <button className="bare" onClick={() => { change(''); field.current?.focus() }}>Clear</button>}
      </div>
      <div className="exchangeResult" aria-live="polite">
        {problem ? <p role="alert">{problem}</p> : result.deck ? <Summary deck={result.deck} />
          : result.endpoint ? <p>Import will request this {result.endpoint.includes('/decklist/') ? 'published list' : 'shared deck'} from NetrunnerDB.</p>
          : <p>Opens as a new draft. Your saved decks stay intact.</p>}
      </div>
      <footer>
        <fieldset disabled={busy}><FormatPicker format={format} onChange={setFormat} /></fieldset>
        <button className="primary" disabled={busy || !(result.deck || result.endpoint)} onClick={submit}>
          {busy ? 'Reading…' : 'Import deck'} <Glyph name="arrow" />
        </button>
      </footer>
    </div>
  </Modal>
}

function download(deck: Deck, type: 'txt' | 'o8d') {
  const link = document.createElement('a')
  const name = deck.name.trim().replace(/[\\/:*?"<>|]/g, '-') || 'Deck'
  link.download = name + '.' + type
  const text = type === 'txt' ? exportList(deck) : exportOctgn(deck)
  link.href = URL.createObjectURL(new Blob([text], { type: type === 'txt' ? 'text/plain' : 'application/octgn' }))
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}

export function ExportDeck({ deck, close }: { deck: Deck; close: () => void }) {
  const text = exportList(deck)
  const field = useRef<HTMLTextAreaElement>(null)
  const [copy, setCopy] = useState<'idle' | 'copied' | 'manual'>('idle')
  async function copyList() {
    try {
      await navigator.clipboard.writeText(text)
      setCopy('copied')
    } catch {
      field.current?.focus()
      field.current?.select()
      setCopy('manual')
    }
  }
  return <Modal label="Export deck" close={close}>
    <div className="deckExchange">
      <h2>Export deck</h2>
      <Summary deck={deck} />
      <textarea ref={field} aria-label="Decklist to copy" readOnly value={text} spellCheck={false}
        onFocus={e => e.target.select()} />
      <div className="exchangeFiles">
        <button onClick={() => download(deck, 'txt')}><Glyph name="download" /> Text</button>
        <button onClick={() => download(deck, 'o8d')}><Glyph name="download" /> OCTGN</button>
        <span>OCTGN keeps exact card IDs.</span>
      </div>
      <p aria-live="polite">{copy === 'manual'
        ? 'Copy the selected text manually, then paste it into NetrunnerDB.'
        : 'Sign in to NetrunnerDB, paste the list and enter the deck name separately.'}</p>
      <footer>
        <button className="primary" onClick={copyList}>
          <Glyph name={copy === 'copied' ? 'check' : 'copy'} /> {copy === 'copied' ? 'Copied' : 'Copy list'}
        </button>
        <a href="https://netrunnerdb.com/en/deck/import" target="_blank" rel="noreferrer">
          Open NetrunnerDB <Glyph name="launch" />
        </a>
      </footer>
    </div>
  </Modal>
}
