import { createContext, useContext, type ReactNode } from 'react'
import { useLanguage } from './i18n/language.tsx'
import { Select } from './Select.tsx'
import { useStored } from './storage.ts'

type Mode = 'auto' | 'always' | 'off'
const Preference = createContext<readonly [Mode, (mode: Mode) => void]>(['auto', () => {}])
export const useOpponentHandPreference = () => useContext(Preference)[0]

export function OpponentHandProvider({ children }: { children: ReactNode }) {
  const [saved, set] = useStored<Mode>('opponentHand', 'auto')
  const mode = saved === 'always' || saved === 'off' ? saved : 'auto'
  return <Preference value={[mode, set]}>{children}</Preference>
}

export function OpponentHandSettings() {
  const { t } = useLanguage()
  const [mode, set] = useContext(Preference)
  return <>
    <label htmlFor="opponent-hand">{t('Opponent’s hand')}</label>
    <Select id="opponent-hand" value={mode} aria-describedby="opponent-hand-note"
      onChange={e => set(e.target.value as Mode)}>
      <option value="auto">{t('Auto')}</option>
      <option value="always">{t('Always')}</option>
      <option value="off">{t('Off')}</option>
    </Select>
    <p id="opponent-hand-note">{t('Auto shows the hand above the board when there’s room. Otherwise, tap the hand count. Hidden cards stay hidden.')}</p>
  </>
}
