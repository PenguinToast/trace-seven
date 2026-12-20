import { catalogKey } from './i18n/messages.ts'
import { opaque } from '../engine/messageFormat.ts'
import { pending as waiting, visibleLimit } from './disabled.ts'
import { useLanguage } from './i18n/language.tsx'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { DeckArtwork, usePoolArtwork } from './cards/artwork.ts'
import { IdentityImage } from './cards/IdentityRules.tsx'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import { cards, fixedList, deckStats, deckIssues, printedInfluence, type Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import { deckGuides } from './deckGuides.ts'
import { errorMessage } from '../engine/messageError.ts'
import { DeckCatalog } from './deckCatalog.tsx'
import { copyName, useDeckDraft, type WorkshopRoom } from './deckDraft.ts'
import { useFieldOpener } from './device.ts'
import { InspectDeck, type Library } from './deckPicker.tsx'
import { FormatLabel, FormatPicker, SeatEdition } from './formatRules.tsx'
import { chosenFormat, type RuleChoice } from '../ruleChoice.ts'
import { useRuleChoices } from './useRuleChoices.ts'
import { Glyph } from './icons.tsx'
import { cardLabel, secondaryIdentity } from './cards/names.ts'
import { DisabledButton } from './DisabledButton.tsx'
import { Modal } from './shared.tsx'
import { Budget } from './workshop/budget.tsx'
import { typeLabel, factionName, prettify } from './cards/labels.ts'
import { useTitleOrder, CardRow, restriction, useInspectCards, type CardSelection } from './workshop/cards.tsx'
import { CardBrowser } from './workshop/CardBrowser.tsx'
import { ChangeDeck, DeckActions, type DeckChange, type ManageDeck } from './workshop/DeckActions.tsx'
import { ExportDeck, ImportDeck } from './workshop/DeckExchange.tsx'
import { DeckLabels, DraftLabels } from './workshop/DeckLabels.tsx'
import { DeckSetup } from './workshop/DeckSetup.tsx'
import { LibraryPicker } from './workshop/LibraryPicker.tsx'

export function Editor({ all, put, play, room }: {
  all: Library
  put: (k: string, d?: Deck) => void
  play: (k: string) => void
  room?: WorkshopRoom
}) {
  const { t } = useLanguage()
  const byTitle = useTitleOrder()
  const draft = useDeckDraft(all, put, t, room)
  const [sending, send] = useState(false)
  const [failure, fail] = useState<ReturnType<typeof errorMessage>>()
  const latest = useRef({ room, draft })
  latest.current = { room, draft }
  const mounted = useRef(false)
  useEffect(() => { mounted.current = true; return () => { mounted.current = false } }, [])
  const { deck, key, dirty, conflict, edit, setCount } = draft
  const { card: localize, translate, diagnostic } = useLanguage(deck.format)
  const cardArt = usePoolArtwork(deck.format, deck.format)
  const [info, inspect] = useState<CardSelection>()
  const [dialog, open] = useState('')
  const [focusField, setFocusField] = useState(false)
  type Source = string | { deck: Deck, choice: RuleChoice }
  const [pending, confirm] = useState<Source>()
  const { setDeckChoice } = useRuleChoices()
  const [change, setChange] = useState<DeckChange>()
  const [feedback, notify] = useState<{ message: string; id?: string }>()
  const [session, reset] = useState(0)
  const [pane, setPane] = useState<'deck' | 'catalog'>('deck')
  const search = useRef<HTMLInputElement>(null)
  // The catalog starts out hidden on narrow screens. Once revealed (by the
  // tab, shortcut, or a wider layout), keep its filters and scroll position.
  // The workshop container is at most the viewport width. Either split
  // display always shows both panes, even below the 689px container cutoff.
  const [wide] = useState(() => matchMedia('(width > 689px), (horizontal-viewport-segments: 2), (vertical-viewport-segments: 2)'))
  const [catalogReady, reveal] = useState(wide.matches)
  const catalog = useCallback(() => { reveal(true); setPane('catalog') }, [])
  // Folding a two-pane workshop should keep the pane the player was using.
  // Tapping a button doesn't always move focus on touch screens.
  const activateDeck = () => setPane('deck')
  useEffect(() => {
    if (catalogReady) return
    const check = () => { if (wide.matches) reveal(true) }
    wide.addEventListener('change', check)
    check()
    return () => wide.removeEventListener('change', check)
  }, [catalogReady, wide])
  useEffect(() => {
    function shortcut(e: KeyboardEvent) {
      if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented ||
          document.querySelector('dialog[open]') ||
          (e.target instanceof Element && e.target.closest('input,select,textarea,[contenteditable]'))) return
      e.preventDefault()
      catalog()
      requestAnimationFrame(() => { search.current?.focus(); search.current?.select() })
    }
    document.addEventListener('keydown', shortcut)
    return () => document.removeEventListener('keydown', shortcut)
  }, [catalog])
  const identity = cards[deck.identity]
  const title = cardLabel(localize(identity).title)
  const portrait = cardArt(identity.art)
  const errors = useMemo(() => deckIssues(deck), [deck])
  const groups = useMemo(() => {
    const entries = Object.keys(deck.cards).map(id => cards[id]).sort(byTitle)
    return [...new Set(entries.map(c => c.type))].sort().map(type => {
      const group = entries.filter(c => c.type === type)
      return { type, group, count: group.reduce((sum, c) => sum + deck.cards[c.id], 0) }
    })
  }, [deck.cards, byTitle])
  const deckList = useMemo(() => [identity, ...groups.flatMap(g => g.group)], [identity, groups])
  const inspectDeck = useInspectCards(deckList, inspect)
  // A quantity edit can change Alliance influence, but never the catalog's
  // search scope. Pass each row its current cost without replacing the rules.
  const rules = useMemo(() => ({ side: deck.side, format: deck.format, identity: deck.identity }),
    [deck.side, deck.format, deck.identity])
  const choose = useCallback((identity: string) => edit({ identity }), [edit])
  const actions = useMemo(() => ({ deck: rules, setCount, choose }), [rules, setCount, choose])
  const close = () => { open(''); notify(undefined) }
  const openLibrary = useFieldOpener(focus => {
    confirm(undefined)
    setFocusField(focus)
    open('library')
  })
  const openImport = useFieldOpener(focus => {
    setFocusField(focus)
    open('import')
  })
  const manage: ManageDeck = (action, id) => {
    if (all[id]) setChange({ action, id, saved: all[id], draft: dialog === 'library' ? undefined : deck })
  }
  function applyChange({ action, id, saved, draft: active }: DeckChange, name: string) {
    if (action === 'delete') {
      draft.deleteDeck(id)
      if (key === id && !dirty) reset(session + 1)
      if (!active) notify({ message: t('Deleted {name}', { name: opaque(saved.name) }) })
    } else if (action === 'rename') {
      draft.rename(id, name)
      if (!active) notify({ message: t('Renamed to {name}', { name: opaque(name) }), id })
    } else {
      const next = draft.duplicate(active ?? saved, name, !!active)
      if (!active) notify({ message: t('Created {name}', { name: opaque(name) }), id: next })
    }
    setChange(undefined)
  }
  const copy = conflict || !!library[key]
  const name = library[key]?.name === deck.name ? t(catalogKey(deck.name)) : deck.name
  // Personal deck edits stay unsaved when organizing. Only a changed
  // preset, a conflict, or a brand-new draft needs a separate saved ID.
  const labelId = all[key] && !(copy && dirty) ? key : undefined
  const displayName = name || t('Untitled deck')
  const saveLabel = t(copy ? 'Save copy' : !dirty ? 'Saved' : errors.length ? 'Save draft' : 'Save')
  const useLabel = t(room?.skirmish ? 'Use' : 'Use in room')
  async function useInRoom(imported?: Deck) {
    const { room: seat, draft: current } = latest.current
    if (!seat || seat.blocked || sending) return
    // Store before sending. A server rejection leaves this same saved copy
    // selected for retry, even when it came directly from Import.
    const saved = flushSync(() => {
      send(true)
      if (imported) return { key: current.duplicate(imported, imported.name, true), deck: imported }
      return current.dirty ? current.persist() : { key: current.key, deck: current.deck }
    })
    try {
      await seat.choose(saved.deck, saved.key)
      if (!mounted.current) return
      flushSync(current.finish)
      seat.back()
    } catch (e) {
      if (mounted.current) fail(errorMessage(e))
    } finally {
      send(false)
    }
  }
  function replace(next: Source) {
    confirm(undefined)
    if (typeof next === 'string') {
      if (!room) draft.load(next)
      else if (all[next]?.side === room.side)
        draft.start({ ...all[next], format: room.format, name: copyName(all[next], all, t, next) })
    } else if (room && !room.blocked && !latest.current.room?.blocked && !deckIssues(next.deck).length) void useInRoom(next.deck)
    else {
      draft.start(next.deck)
      if (!room) setDeckChoice(next.choice)
    }
    reset(session + 1)
    setPane('deck')
  }
  function load(next: Source) {
    close()
    if (key && dirty) confirm(next)
    else replace(next)
  }

  const start = (deck: Deck, choice: RuleChoice) => load({ deck, choice })
  const source = <>
    {dialog === 'library' && <LibraryPicker copies={!!room} selected={key} load={load} focusField={focusField}
      all={room ? Object.fromEntries(Object.entries(all).filter(([, d]) => d.side === room.side && !fixedList(d.format))) : all}
      create={() => open('new')} manage={manage} feedback={feedback} close={close} />}
    {dialog === 'import' && <ImportDeck room={room} draftFormat={deck.format} load={start} focusField={focusField} close={close} />}
    {dialog === 'new' && <DeckSetup room={room} apply={start} close={close} />}
  </>
  if (room && !key) return dialog ? source : <Modal label={t('Deck workshop')} close={room.back}>
    <section className={'roomWorkshopStart ' + room.side}>
      <h2>{t('Deck workshop')}</h2>
      <SeatEdition seat={room} />
      <button className="primary" aria-haspopup="dialog" onClick={() => open('new')}><Glyph name="plus" /> {t('New deck')}</button>
      <button aria-haspopup="dialog" {...openImport}><Glyph name="down" /> {t('Import deck')}</button>
      <button className="bare" aria-haspopup="dialog" {...openLibrary}><Glyph name="deck" /> {t('Edit a copy')}</button>
    </section>
  </Modal>
  const blocked = errors.length ? translate(errors[0]) : room?.blocked ? t(room.blocked) : undefined
  return <DeckArtwork format={deck.format}><section data-art-deck={deck.format} className={'editor page ' + deck.side} data-pane={pane} inert={sending} aria-busy={sending || undefined}>
    <ChoiceGroup value={pane} className="workshop-nav segments" role="group" aria-label={t('Deck workshop')}>
      <button aria-pressed={pane === 'deck'} onClick={activateDeck}>
        <Glyph name="deck" /> {t('My deck')} · {deckStats(deck).size}
      </button>
      <button aria-pressed={pane === 'catalog'} onClick={catalog}><Glyph name="search" /> {t('Catalog')}</button>
    </ChoiceGroup>
    <article key={'deck' + session} className="panel myDeck" aria-label={t('My deck')}
      onFocus={activateDeck} onPointerDown={activateDeck}>
      <div className="ws-links">
        <button className="primary" aria-haspopup="dialog" onClick={() => open('new')}><Glyph name="plus" /> {t('New deck')}</button>
        <button aria-haspopup="dialog" {...openLibrary}><Glyph name="deck" /> {t(room ? 'Edit a copy' : 'Decks')}</button>
        <button className="bare" {...openImport} title={t('Import deck')}>
          <Glyph name="down" /> {t('Import')}
        </button>
        <button className="bare" onClick={() => open('export')} title={t('Export deck')}>
          <Glyph name="up" /> {t('Export')}
        </button>
      </div>
      <div className="ws-hero">
        <button className="ws-id" data-preview={portrait} aria-label={t('Inspect') + ' ' + title}
          onClick={() => inspectDeck(identity)}><IdentityImage src={portrait} /></button>
        <div className="ws-identity-line">
          <span>{t(catalogKey(prettify(deck.side)))} · {t(factionName(identity.faction))}</span>
          <button className="ws-name bare" aria-label={t('Edit deck')} aria-haspopup="dialog"
            aria-description={displayName + ' · ' + title} title={t('Edit deck')} onClick={() => open('edit')}>
            <strong>{displayName}</strong>
            <span className="ws-switch-id" data-invalid={!!restriction(deck, identity) || undefined}>
              {restriction(deck, identity) ? t('Change ineligible identity')
                : secondaryIdentity(name, title, identity) ?? t('Change identity')}
            </span>
            <Glyph name="edit" />
          </button>
          {deckGuides[key] && !dirty && <InspectDeck id={key} deck={deck} />}
        </div>
      </div>
      <div className="ws-label-bar">
        <DraftLabels id={labelId} title={displayName} open={() => open('labels')} />
        {!room && !copy && all[key] && <DeckActions id={key} name={deck.name} manage={manage} />}
      </div>
      <div className="ws-format">
        {room ? <FormatLabel format={room.format} /> :
          <FormatPicker choice={{ exact: deck.format }} original={all[key]?.format ?? deck.format}
            onChange={choice => edit({ format: chosenFormat(choice) })} />}
      </div>
      {fixedList(deck.format) && <p>{t('Preset list. Change format to customize it.')}</p>}
      {conflict && <p role="status">{t(all[key] ? 'This deck changed elsewhere.' : 'This deck was deleted elsewhere.')} {t(room ? 'Your draft will be saved as a copy.' : 'Save or Test will keep your draft as a new copy.')}</p>}
      {!groups.length && <div className="ws-empty">
        <button onClick={() => { catalog(); requestAnimationFrame(() => search.current?.focus()) }}>
          <Glyph name="search" /> {t('Find cards')}
        </button>
      </div>}
      {groups.map(({ type, group, count }) => <section className="ws-group" key={type}>
        <h3>{typeLabel(type, t)}<span>{count}</span></h3>
        {group.map(card => <CardRow key={card.id} card={card} inspect={inspectDeck} count={deck.cards[card.id]}
          influenceCost={printedInfluence(card, deck.cards)} {...actions} compact />)}
      </section>)}
    </article>
    <footer className="workshop-save">
      <Budget deck={deck} errors={errors} />
      <div className="row" data-room={room && true}>
        {(!room || blocked) && <button className="primary" disabled={visibleLimit(!dirty && !copy, 'unchanged')} onClick={() => draft.commit()}>{saveLabel}</button>}
        {room ? blocked
          ? <DisabledButton label={useLabel} reason={blocked}>{useLabel}</DisabledButton>
          : <button className="primary" disabled={waiting(sending)} onClick={() => void useInRoom()}>
            {sending ? t('Loading…') : dirty ? t('Save & use') : useLabel} <Glyph name="arrow" />
          </button>
        : errors.length ? <DisabledButton label={t('Test')} reason={translate(errors[0])}>
          <Glyph name="play" /> {t('Test')}
        </DisabledButton> : <button title={t('Test in Skirmish')}
          onClick={() => {
            // Persist the new draft key before navigation unmounts the workshop.
            play(dirty ? flushSync(() => draft.commit()) : key)
          }}><Glyph name="play" /> {t('Test')}</button>}
      </div>
    </footer>
    {catalogReady && <DeckCatalog key={session} actions={actions} openCard={inspect} counts={deck.cards} input={search} activate={catalog} />}
    {source}
    {failure && <Modal label={useLabel} close={() => fail(undefined)}>
      <h2>{useLabel}</h2>
      <p role="alert">{diagnostic(failure)}</p>
    </Modal>}
    {change && <ChangeDeck change={change} all={all} dirty={change.id === key && dirty}
      apply={name => applyChange(change, name)} close={() => setChange(undefined)} />}
    {dialog === 'export' && <ExportDeck deck={{ ...deck, name }} close={close} />}
    {dialog === 'labels' && <DeckLabels key={labelId ?? 'draft-' + key} ids={labelId ? [labelId] : []}
      draft={labelId ? undefined : { copy, commit: draft.commit }} title={displayName} close={close} saved={close} />}
    {dialog === 'edit' && <DeckSetup room={room} deck={deck} initialName={name} apply={next => { edit(next); close() }} close={close} />}
    {typeof pending === 'string' && !all[pending] ? <Modal close={() => confirm(undefined)} label={t('Deck unavailable')}>
      <h2>{t('Deck unavailable')}</h2>
      <p>{t('That deck was deleted elsewhere. Your current draft is unchanged.')}</p>
      <button {...openLibrary}>{t('Choose another deck')}</button>
    </Modal> : pending && <Modal close={() => confirm(undefined)} label={t('Unsaved changes')}>
      <h2>{t('Save changes?')}</h2>
      <p>{t('Switching decks will replace your draft of {name}.', { name: opaque(name) })}</p>
      <div className="row wrap">
        <button className="primary" onClick={() => { flushSync(draft.commit); replace(pending) }}>{t('{save} & switch', { save: saveLabel })}</button>
        <button onClick={() => replace(pending)}>{t('Discard changes')}</button>
        <button onClick={() => confirm(undefined)}>{t('Keep editing')}</button>
      </div>
    </Modal>}
    {info && <CardBrowser selection={info} actions={actions} counts={deck.cards} close={() => inspect(undefined)} />}
  </section></DeckArtwork>
}
