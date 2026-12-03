import { useEffect, useId, useRef, useState } from 'react'
import type { Deck } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { copyName } from '../deckDraft.ts'
import type { Library } from '../deckPicker.tsx'
import { Glyph } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { sameJson } from '../storage.ts'

const actions = {
  rename: { label: 'Rename', icon: 'edit' },
  duplicate: { label: 'Duplicate', icon: 'copy' },
  delete: { label: 'Delete', icon: 'delete' },
} as const
type Action = keyof typeof actions
const menu = Object.keys(actions) as Action[]
export type ManageDeck = (action: Action, id: string) => void
export type DeckChange = { action: Action; id: string; saved: Deck; draft?: Deck }

export function DeckActions({ id, name, manage }: { id: string; name: string; manage: ManageDeck }) {
  const target = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  if (library[id]) return <button className="bare ws-deck-action" aria-label={'Duplicate ' + name}
    title="Duplicate deck" onClick={() => manage('duplicate', id)}><Glyph name="copy" /></button>

  return <>
    <button ref={trigger} className="bare ws-deck-action" popoverTarget={target}
      aria-label={'Deck actions for ' + name} title="Rename, duplicate or delete">
      <Glyph name="more" />
    </button>
    <div id={target} className="ws-deck-menu" role="group" aria-label="Deck actions" popover="auto">
      {menu.map(action =>
        <button key={action} className="bare" onClick={e => {
          e.currentTarget.parentElement!.hidePopover()
          trigger.current?.focus({ preventScroll: true })
          manage(action, id)
        }}><Glyph name={actions[action].icon} />{actions[action].label}</button>
      )}
    </div>
  </>
}

export function ChangeDeck({ change, all, dirty, apply, close }: {
  change: DeckChange; all: Library; dirty: boolean; apply: (name: string) => void; close: () => void
}) {
  const { action, id, saved, draft } = change
  const source = draft ?? saved
  const [value, set] = useState(() => action === 'duplicate' ? copyName(source, all) : source.name)
  const name = value.trim()
  const deleting = action === 'delete'
  const label = actions[action].label + ' deck'
  const stale = !sameJson(all[id], saved)
  const ready = !stale && (deleting || !!name && name.length <= 120 && (action !== 'rename' || name !== saved.name))
  const input = useRef<HTMLInputElement>(null)
  // Select the suggestion after showModal, so typing replaces it.
  useEffect(() => {
    input.current?.focus()
    input.current?.select()
  }, [])
  return <Modal close={close} label={label}>
    <form className={'ws-change ' + saved.side} onSubmit={e => {
      e.preventDefault()
      if (ready) apply(name)
    }}>
      <h2>{deleting ? 'Delete saved deck?' : label}</h2>
      {deleting ? <p>Remove <strong>{saved.name || 'Untitled deck'}</strong> from your saved decks?
        {' '}Existing matches and replays keep their copies.</p>
        : <label>Name<input ref={input} value={value} maxLength={120}
            onChange={e => set(e.target.value)} /></label>}
      {dirty && <p>{deleting ? 'Your unsaved changes will stay in the workshop as a draft.'
        : action === 'rename' ? 'Only the name will be saved. Your other edits stay in the workshop.'
        : draft ? 'The copy will include your unsaved changes.' : 'The copy will use the saved list. Your edits stay in the workshop.'}</p>}
      {stale && <p role="alert">{all[id] ? 'This deck changed elsewhere. Reopen it to review the latest version.'
        : 'This deck was deleted elsewhere.'}</p>}
      <div>
        <button type="button" onClick={close}>Cancel</button>
        <button type="submit" className={deleting ? 'ws-delete' : 'primary'} disabled={!ready}>
          <Glyph name={actions[action].icon} />{deleting ? label : actions[action].label}
        </button>
      </div>
    </form>
  </Modal>
}
