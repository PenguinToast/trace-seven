import { catalogKey } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState, type KeyboardEvent } from 'react'
import { Modal } from '../shared.tsx'
import { destinations, rebind, shortcutDefaults, shortcutKey, shortcutNames, slots, type Shortcut } from './shortcuts.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'

const areas = { actions: 'Actions', servers: 'Servers', board: 'Board cards', subs: 'Subroutines' } as const
const empty = {
  actions: 'No available actions', servers: 'No available servers',
  board: 'No available board cards', subs: 'No available subroutines',
} as const

export function ShortcutGuide({ keyboard, breakers, edit }: {
  keyboard: TableShortcuts; breakers: number; edit: () => void
}) {
  const { t } = useLanguage()
  const { group, hints } = keyboard
  if (!group && !hints) return null
  return <div className="keyGuide">
    <span role="status">{group
      ? keyboard.empty ? t(empty[group])
        : group === 'subs' ? <>
            <strong>{!breakers ? t('Mark by number') : breakers === 1 && keyboard.keys.break
              ? keyLabel(keyboard.keys.break) + ' · ' + t('Break selected') : t('Choose a breaker')}</strong> {t('· Esc clears')}
          </>
        : <><strong>{t(areas[group])}</strong> {t('· Press a key or use arrows and Enter')}</>
      : keyboard.preparing ? t('Choose a response · Esc closes') : t('Press paired keys in order')}</span>
    <button className="bare" onClick={edit} aria-haspopup="dialog">{t('Edit keys')}</button>
    {hints && <button className="bare" onClick={keyboard.toggle}>{t('Hide keys')}</button>}
  </div>
}

export function ShortcutDialog({ keyboard, close }: { keyboard: Pick<TableShortcuts, 'keys' | 'bind' | 'enabled' | 'enable'>; close: () => void }) {
  const { t } = useLanguage()
  const { keys, bind, enabled, enable } = keyboard
  const [editing, edit] = useState<Shortcut>()
  const [pending, setPending] = useState<ReturnType<typeof rebind>>()
  const { conflict, swap } = pending ?? {}
  const [error, setError] = useState('')
  function start(id?: Shortcut) {
    edit(id)
    setPending(undefined)
    setError('')
  }
  function assign(key: string) {
    if (!editing) return
    const result = rebind(keys, editing, key)
    if (result.bindings) {
      bind(result.bindings)
      start()
    } else {
      setPending(result)
      setError('')
    }
  }
  function record(e: KeyboardEvent<HTMLDivElement>) {
    if (!editing || e.repeat || e.nativeEvent.isComposing || ['Shift', 'Tab'].includes(e.key)) return
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      return start()
    }
    if (e.key === 'Enter' || e.key === ' ') return
    // Keep browser commands available even while recording a replacement.
    if (e.metaKey || e.altKey || e.ctrlKey) {
      setPending(undefined)
      setError('Ctrl, Alt and Command are reserved for your browser.')
      return
    }
    const key = e.key === 'Backspace' || e.key === 'Delete' ? '' : shortcutKey(e)
    if (key !== undefined) {
      e.preventDefault()
      return assign(key)
    }
    setPending(undefined)
    setError('Use A–Z, Shift + a letter, 0–9 or the question mark.')
  }
  function keyButton(id: Shortcut, position?: number) {
    const active = editing === id
    return <button key={id} aria-pressed={active}
      aria-label={t(shortcutNames[id]) + ' · ' + (active ? t('Press a key') : keys[id] || t('Unbound'))}
      onClick={e => {
        e.currentTarget.focus({ preventScroll: true })
        start(active ? undefined : id)
      }}>
      <span>{position ?? t(shortcutNames[id])}</span>
      <kbd>{active ? '…' : keyLabel(keys[id]) || '—'}</kbd>
    </button>
  }
  function section(title: string, ids: Shortcut[]) {
    return <section>
      <h3>{t(catalogKey(title))}</h3>
      {ids.map(id => keyButton(id))}
    </section>
  }
  return <Modal label={t('Keyboard shortcuts')} close={close}>
    <div className="keySettings" onKeyDownCapture={record}>
      <small>{t('This browser')}</small>
      <h2>{t('Keyboard shortcuts')}</h2>
      <div className="keyPreferences">
        <label><input type="checkbox" checked={enabled} onChange={e => { enable(e.target.checked); start() }} />{t('Enable shortcuts')}</label>
        <button className="bare" onClick={() => { bind(shortcutDefaults); start() }}>{t('Restore defaults')}</button>
      </div>
      <div className="keyCapture" data-editing={!!editing || undefined}>
        <span role="status">{editing
          ? <><b>{t(shortcutNames[editing])}</b> · {conflict
            ? keyLabel(keys[conflict]) + ' · ' + t(shortcutNames[conflict]) + (swap ? '' : ' · ' + t('Choose another key.'))
            : t(catalogKey(error || 'Press a new key. Esc cancels.'))}</>
          : t('Select a key to change it. Use A–Z, Shift + a letter, 0–9 or the question mark.')}</span>
        {editing && (swap
          ? <button onClick={() => { bind(swap); start() }}>
              {keys[editing] ? t('Swap keys') : t('Move key')}
            </button>
          : <button onClick={() => assign('')}>{t('Clear')}</button>)}
        {editing && <button className="bare" onClick={() => start()}>{t('Cancel')}</button>}
      </div>
      <div className="keyGroups">
        {section('During play', ['credit', 'draw', 'removeTag', 'purge', 'end', 'actions', 'board', 'servers', 'more'])}
        {section('During a run', ['pass', 'approachPass', 'rez', 'rezPass', 'subs', 'break', 'fire', 'jack'])}
        {section('Priority', ['prepare', 'cancelPrepare', 'respond'])}
        {section('At the table', ['hold', 'timing', 'log'])}
      </div>
      <p>{t('Prepare stays private. Respond takes priority unless your opponent held it. Plan next action lets you pass and play if they pass too. At turn start, the Approach & pass key keeps your pass.')}</p>
      <p>{t('Mark subroutines by number, then break with the displayed breaker. If several are available, choose one.')}</p>
      <div className="keyHelp">{keyButton('hints')}</div>
      <h3>{t('Servers')} {keys.servers && '· ' + t('after') + ' ' + keyLabel(keys.servers)}</h3>
      <div className="keyServers">{destinations.map(id => keyButton(id))}</div>
      <p>{keys.servers ? t('Use the matching position below for Servers 1–10. Arrow keys and Enter reach any server.')
        : t('Set Choose a server to use these keys.')}</p>
      <h3>{t('Positions')}</h3>
      <p>{t('Review a hand card or mark a discard. Use the same positions in a card picker or Prepare menu. After')} {keyLabel(keys.actions) || t('Choose an action')} {t('or')} {keyLabel(keys.board) || t('Choose a board card')}{t(', press the key shown on a target to choose it.')}</p>
      <div className="keyPositions">{slots.map((id, i) => keyButton(id, i + 1))}</div>
      <div className="keyFooter">
        <span>{t('Arrows move focus. Enter chooses. Esc backs out.')}</span>
        <button className="primary" onClick={close}>{t('Done')}</button>
      </div>
    </div>
  </Modal>
}
