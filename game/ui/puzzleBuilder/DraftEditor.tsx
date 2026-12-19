import { pending as pendingRequest } from '../disabled.ts'
import { useEffect, useRef, useState } from 'react'
import { errorMessage } from '../../engine/messageError.ts'
import type { DraftSummary, PuzzleDraft } from '../../puzzles/author.ts'
import type { PublishedPuzzle } from '../../puzzles/types.ts'
import type { SessionFrame } from '../Frame.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { sameJson, stored, tab } from '../storage.ts'
import { Editor } from './Editor.tsx'
import { Publication } from './Publication.tsx'
import { saveDraft, simulate } from './client.ts'

type Pending = { puzzle: PublishedPuzzle; revision: number }

export function DraftEditor({
  frame: { conn, nav },
  saved,
  storageKey,
}: {
  frame: SessionFrame
  saved: PuzzleDraft
  storageKey: string
}) {
  const { t, diagnostic } = useLanguage()
  // Browser Back or a reload can race an unacknowledged save. Retain the
  // revision with the unsent draft so we never overwrite a newer copy.
  const [initial] = useState(() => {
    const pending = stored<Pending | null>(storageKey, null, tab)
    return pending && !sameJson(saved.puzzle, pending.puzzle) ? pending : saved
  })
  const [draft, setDraft] = useState(initial.puzzle)
  const latest = useRef(draft)
  const base = useRef<DraftSummary>({ ...saved, revision: initial.revision })
  const last = useRef(saved.puzzle)
  const saving = useRef<Promise<void> | null>(null)
  const active = useRef(true)
  const [dirty, setDirty] = useState(last.current !== draft)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const [showError, show] = useState(false)
  const [copying, copy] = useState(false)
  const [sharing, share] = useState<DraftSummary>()
  useEffect(() => {
    if (!dirty) tab.set(storageKey, null)
    return () => {
      active.current = false
    }
  }, [])

  function remember() {
    tab.set(storageKey, JSON.stringify({ puzzle: latest.current, revision: base.current.revision }))
  }
  function change(puzzle: PublishedPuzzle) {
    latest.current = puzzle
    setDraft(puzzle)
    setDirty(true)
    remember()
  }
  function flush() {
    if (!saving.current) {
      saving.current = (async () => {
        while (active.current && last.current !== latest.current) {
          const value = latest.current
          const summary = await saveDraft(value, base.current)
          if (!active.current) return
          base.current = summary
          last.current = value
          if (value !== latest.current) remember()
        }
        if (active.current) {
          tab.set(storageKey, null)
          setDirty(false)
          fail('')
        }
      })().finally(() => {
        saving.current = null
      })
    }
    return saving.current
  }
  async function save(after?: () => void) {
    try {
      await flush()
      if (active.current) after?.()
    } catch (e) {
      if (!active.current) return
      fail(errorMessage(e))
      show(true)
    }
  }
  useEffect(() => {
    if (!dirty || !conn.online || error) return
    const timeout = setTimeout(() => {
      void save()
    }, 500)
    return () => clearTimeout(timeout)
  }, [dirty, draft, conn.online, error])
  useEffect(() => {
    if (!dirty) return
    const warn = (e: BeforeUnloadEvent) => e.preventDefault()
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [dirty])

  async function saveCopy() {
    copy(true)
    try {
      const row = await saveDraft(latest.current)
      if (!active.current) return
      tab.set(storageKey, null)
      nav.browsePuzzles({ section: 'edit', id: row.id }, true)
    } catch (e) {
      fail(errorMessage(e))
    } finally {
      copy(false)
    }
  }
  const leave = () => nav.browsePuzzles({ section: 'mine' })
  const label = t(error || (dirty && !conn.online) ? 'Unsaved changes' : dirty ? 'Saving…' : 'Saved')
  const status = error ? (
    <button className="bare draftSave" title={label} aria-label={label} onClick={() => show(true)}>
      <Icon name="interrupt" />
    </button>
  ) : (
    <span className="draftSave" title={label} role="status" aria-label={label}>
      <Icon name={dirty ? 'edit' : 'check'} />
    </span>
  )
  return (
    <>
      <Editor
        draft={draft}
        change={change}
        simulate={simulate}
        status={status}
        back={() => save(leave)}
        publish={puzzle => {
          if (!sameJson(puzzle, latest.current)) change(puzzle)
          void save(() => share(base.current))
        }}
      />
      {sharing && (
        <Publication
          draft={sharing}
          updated={summary => {
            base.current = summary
            share(summary)
          }}
          close={() => share(undefined)}
        />
      )}
      {showError && error && (
        <Modal label={t('Unsaved changes')} close={() => !copying && show(false)}>
          <h2>{t('Unsaved changes')}</h2>
          <p role="alert">{diagnostic(error)}</p>
          <div className="puzzleRow">
            <button disabled={pendingRequest(copying || !conn.online)} onClick={() => save(() => show(false))}>
              {t('Try again')}
            </button>
            <button disabled={pendingRequest(copying || !conn.online)} onClick={saveCopy}>
              {t('Save a copy')}
            </button>
            <button
              disabled={pendingRequest(copying)}
              onClick={() => {
                tab.set(storageKey, null)
                leave()
              }}
            >
              {t('Discard changes')}
            </button>
          </div>
        </Modal>
      )}
    </>
  )
}
