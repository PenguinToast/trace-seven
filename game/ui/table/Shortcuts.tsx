import { useState, type KeyboardEvent } from 'react'
import { Modal } from '../shared.tsx'
import { destinations, rebind, shortcutDefaults, shortcutKey, shortcutNames, slots, type Shortcut } from './shortcuts.ts'
import { keyLabel, type TableShortcuts } from './useTableShortcuts.ts'

const areas = { actions: 'Actions', servers: 'Servers', board: 'Board cards', subs: 'Subroutines' }

export function ShortcutGuide({ keyboard, breakers, edit }: {
  keyboard: TableShortcuts; breakers: number; edit: () => void
}) {
  const { group, hints } = keyboard
  if (!group && !hints) return null
  return <div className="keyGuide">
    <span role="status">{group
      ? keyboard.empty ? 'No available ' + areas[group].toLowerCase()
        : group === 'subs' ? <>
            <strong>{!breakers ? 'Mark by number' : breakers === 1 && keyboard.keys.break
              ? keyLabel(keyboard.keys.break) + ' · Break selected' : 'Choose a breaker'}</strong> · Esc clears
          </>
        : <><strong>{areas[group]}</strong> · Press a key or use arrows and Enter</>
      : keyboard.preparing ? 'Choose a response · Esc closes' : 'Press paired keys in order'}</span>
    <button className="bare" onClick={edit} aria-haspopup="dialog">Edit keys</button>
    {hints && <button className="bare" onClick={keyboard.toggle}>Hide keys</button>}
  </div>
}

export function ShortcutDialog({ keyboard, close }: { keyboard: TableShortcuts; close: () => void }) {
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
      aria-label={shortcutNames[id] + ' · ' + (active ? 'Press a key' : keys[id] || 'Unbound')}
      onClick={e => {
        e.currentTarget.focus({ preventScroll: true })
        start(active ? undefined : id)
      }}>
      <span>{position ?? shortcutNames[id]}</span>
      <kbd>{active ? '…' : keyLabel(keys[id]) || '—'}</kbd>
    </button>
  }
  function section(title: string, ids: Shortcut[]) {
    return <section>
      <h3>{title}</h3>
      {ids.map(id => keyButton(id))}
    </section>
  }
  return <Modal label="Keyboard shortcuts" close={close}>
    <div className="keySettings" onKeyDownCapture={record}>
      <small>This browser</small>
      <h2>Keyboard shortcuts</h2>
      <div className="keyPreferences">
        <label><input type="checkbox" checked={enabled} onChange={e => { enable(e.target.checked); start() }} />Enable shortcuts</label>
        <button className="bare" onClick={() => { bind(shortcutDefaults); start() }}>Restore defaults</button>
      </div>
      <div className="keyCapture" data-editing={!!editing || undefined}>
        <span role="status">{editing
          ? <><b>{shortcutNames[editing]}</b> · {conflict
            ? keyLabel(keys[conflict]) + ' is used by ' + shortcutNames[conflict] + (swap ? '.' : '. Choose another key.')
            : error || 'Press a new key. Esc cancels.'}</>
          : 'Select a key to change it. Use A–Z, Shift + a letter, 0–9 or the question mark.'}</span>
        {editing && (swap
          ? <button onClick={() => { bind(swap); start() }}>
              {keys[editing] ? 'Swap keys' : 'Move key'}
            </button>
          : <button onClick={() => assign('')}>Clear</button>)}
        {editing && <button className="bare" onClick={() => start()}>Cancel</button>}
      </div>
      <div className="keyGroups">
        {section('During play', ['credit', 'draw', 'end', 'actions', 'board', 'servers', 'more'])}
        {section('During a run', ['pass', 'approachPass', 'rez', 'rezPass', 'subs', 'break', 'fire', 'jack'])}
        {section('Priority', ['prepare', 'cancelPrepare', 'respond'])}
        {section('At the table', ['hold', 'timing', 'log'])}
      </div>
      <p>Prepare stays private. Respond takes priority unless your opponent held it. Plan next action lets you pass and play if they pass too. At turn start, the Approach &amp; pass key keeps your pass.</p>
      <p>Mark subroutines by number, then break with the displayed breaker. If several are available, choose one.</p>
      <div className="keyHelp">{keyButton('hints')}</div>
      <h3>Servers {keys.servers && '· after ' + keyLabel(keys.servers)}</h3>
      <div className="keyServers">{destinations.map(id => keyButton(id))}</div>
      <p>{keys.servers ? 'Use the matching position below for Servers 1–10. Arrow keys and Enter reach any server.'
        : 'Set Choose a server to use these keys.'}</p>
      <h3>Positions</h3>
      <p>Review a hand card or mark a discard. Use the same positions in a card picker or Prepare menu. After {keyLabel(keys.actions) || 'Choose an action'} or {keyLabel(keys.board) || 'Choose a board card'}, press the key shown on a target to choose it.</p>
      <div className="keyPositions">{slots.map((id, i) => keyButton(id, i + 1))}</div>
      <div className="keyFooter">
        <span>Arrows move focus. Enter chooses. Esc backs out.</span>
        <button className="primary" onClick={close}>Done</button>
      </div>
    </div>
  </Modal>
}
