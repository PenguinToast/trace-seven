import { createContext, useContext, useMemo, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { AccountStorage, useStored } from '../storage.ts'
import { readBindings, type Bindings } from './shortcuts.ts'

// Settings and the active table share the existing browser preferences.
// Only the rig grouping follows the signed-in account on this device.
function usePreferences() {
  const scope = useContext(AccountStorage) ?? 'guest'
  const [quick, setQuick] = useStored('quickPlay', true)
  const [stackCopies, setStackCopies] = useStored('stackCopies', true)
  const [groupRig, setGroupRig] = useStored(scope + '.groupRig', true)
  const [saved, bind] = useStored<Partial<Bindings>>('tableKeys', {})
  const keys = useMemo(() => readBindings(saved), [saved])
  const [enabled, enable] = useStored('tableKeysEnabled', true)
  return useMemo(() => ({ quick, setQuick, stackCopies, setStackCopies, groupRig, setGroupRig,
    keys, bind, enabled, enable }), [quick, stackCopies, groupRig, keys, enabled])
}

export const TablePreferences = createContext<ReturnType<typeof usePreferences> | null>(null)

export function TablePreferencesProvider({ children }: { children: ReactNode }) {
  return <TablePreferences value={usePreferences()}>{children}</TablePreferences>
}

export const TableHeader = createContext<{
  slot: HTMLElement | null
  settingsSlot: HTMLElement | null
  settings: (show: boolean) => void
} | null>(null)

// Keep the command with its table so a replay, spectator or result page
// cannot open a stale menu. Standalone tables have no app bar.
export function MatchButton({ open }: { open: () => void }) {
  const { t } = useLanguage()
  const header = useContext(TableHeader)
  const button = <button className="matchOptions bare" title={t('Match controls')} aria-haspopup="dialog"
    onClick={e => { e.currentTarget.focus({ preventScroll: true }); open() }}>
    {t('Match')}<Glyph name="chevron" />
  </button>
  return header ? header.slot && createPortal(button, header.slot) : button
}

export function TableOptions({ shortcuts, viewing }: { shortcuts: () => void; viewing?: boolean }) {
  const { t } = useLanguage()
  const { quick, setQuick, groupRig, setGroupRig, stackCopies, setStackCopies } = useContext(TablePreferences)!
  return <section className="tablePreferences">
    {!viewing && <label>
      <input type="checkbox" checked={quick} onChange={e => setQuick(e.target.checked)} />
      {t('One-click plays, abilities, rez, advance, score and full breaks')}
    </label>}
    <label>
      <input type="checkbox" checked={groupRig} onChange={e => setGroupRig(e.target.checked)} />
      {t('Group Runner cards by type')}
    </label>
    <label>
      <input type="checkbox" checked={stackCopies} onChange={e => setStackCopies(e.target.checked)} />
      {t('Stack matching rig cards and undefended faceup remotes')}
    </label>
    {!viewing && <button aria-haspopup="dialog" onClick={shortcuts}><Glyph name="settings" /> {t('Keyboard shortcuts')}</button>}
  </section>
}
