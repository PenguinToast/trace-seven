import { pending } from '../disabled.ts'
import { useContext, useEffect, useRef, useState } from 'react'
import { mobilePlatform, standalone } from '../device.ts'
import { AccountStorage, local, tab } from '../storage.ts'
import { useLanguage } from '../i18n/language.tsx'
import { changeDeviceAlerts, readDeviceAlerts, supportsJoinPush, type DeviceAlerts } from './joinPush.ts'
import './joinPush.css'

type Props = { accountId: string; online: boolean }
const tipKey = (account: string) => account + '.joinPushTip'
const changed = 'trace7-device-alerts'
const needsHomeScreen = () => mobilePlatform() === 'ios' && !standalone()

export function offerJoinPush(account: string | null, room: string) {
  if (account && mobilePlatform() && !local.get(tipKey(account)) && (needsHomeScreen() || supportsJoinPush()))
    tab.set(tipKey(account), room)
}

export function RoomPushTip({ room, ...props }: Props & { room: string }) {
  const account = useContext(AccountStorage)
  const [offer] = useState(() => account && !local.get(tipKey(account)) && tab.get(tipKey(account)) === room)
  return offer && account ? <JoinPushSettings {...props} tip={tipKey(account)} /> : null
}

export function JoinPushSettings({ accountId, online, tip }: Props & { tip?: string }) {
  const { t, locale } = useLanguage()
  const mobile = !!mobilePlatform(), install = needsHomeScreen(), supported = supportsJoinPush()
  const [status, setStatus] = useState<DeviceAlerts>()
  const [error, report] = useState(false)
  const [saving, save] = useState(false)
  const [version, refresh] = useState(0)
  const [offer, show] = useState<boolean>()
  const operation = useRef<AbortController | null>(null)
  const read = useRef(0)
  useEffect(() => () => operation.current?.abort(), [])

  // Settings can be open in another tab or over the waiting-room tip.
  useEffect(() => {
    const wake = () => { if (!document.hidden) refresh(n => n + 1) }
    const storage = (e: StorageEvent) => { if (e.key === changed) wake() }
    window.addEventListener('storage', storage)
    window.addEventListener('focus', wake)
    document.addEventListener('visibilitychange', wake)
    window.addEventListener(changed, wake)
    return () => {
      window.removeEventListener('storage', storage)
      window.removeEventListener('focus', wake)
      document.removeEventListener('visibilitychange', wake)
      window.removeEventListener(changed, wake)
    }
  }, [])
  useEffect(() => {
    if (!online || operation.current) return
    const id = ++read.current
    readDeviceAlerts(accountId).then(result => {
      if (id === read.current) { report(false); setStatus(result) }
    }, () => { if (id === read.current) report(true) })
    return () => { read.current++ }
  }, [accountId, online, version])

  const denied = supported && Notification.permission === 'denied'
  const enabled = status?.enabled
  const registered = enabled || status?.stale
  const reconnect = status?.stale || (enabled && (status.needsNewKey || !supported || Notification.permission !== 'granted'))
  useEffect(() => {
    if (!tip || offer !== undefined || !status?.publicKey) return
    show(!local.get(tip) && !enabled && !denied)
    local.set(tip, '1')
    tab.set(tip, null)
  }, [tip, offer, status?.publicKey, enabled, denied])

  if ((tip && !offer) || (!mobile && !registered)) return null
  async function set(enabled: boolean) {
    if (!status || operation.current) return
    const controller = operation.current = new AbortController()
    read.current++
    save(true)
    report(false)
    try {
      const result = await changeDeviceAlerts(accountId, status, enabled, locale, controller.signal)
      if (result) {
        setStatus(result)
        local.set(changed, String(Date.now()))
        window.dispatchEvent(new Event(changed))
      }
    } catch { if (!controller.signal.aborted) report(true) }
    finally { operation.current = null; save(false) }
  }

  const message = !online ? 'Reconnecting…'
    : saving ? 'Updating alerts…'
    : error ? 'Couldn’t update alerts. Check the status and try again.'
    : !status ? 'Loading…'
    : !status.publicKey ? 'Alerts are unavailable on this server.'
    : install ? 'In Safari, choose Share → Add to Home Screen. Open Trace Seven from that icon, sign in, then enable alerts in Settings.'
    : !supported ? 'This browser doesn’t support notifications.'
    : denied ? 'Allow notifications for Trace Seven in your device settings.'
    : reconnect ? 'Enable alerts again to reconnect this device.'
    : enabled ? 'Alerts are on until you sign out.' : 'Alerts are off.'
  return <fieldset className="joinPush">
    <legend>{t('Opponent alerts')}</legend>
    {status?.publicKey && (supported || install) && <>
      <p>{t('Notify me on this device when someone takes the other seat, even with Trace Seven closed.')}</p>
      {!tip && supported && !denied && !install && <p>{t('With alerts on, you can go offline while waiting for a public game. Your open seat stays listed as Mobile for up to 12 hours after your last activity.')}</p>}
    </>}
    <p role={error ? 'alert' : 'status'}>{t(message)}</p>
    <div>
      {error ? <button disabled={pending(!online)} onClick={() => refresh(n => n + 1)}>{t('Retry')}</button> : <>
        {mobile && supported && !install && status?.publicKey && !denied && (!enabled || reconnect) &&
          <button className="primary" disabled={pending(saving || !online)} onClick={() => set(true)}>{t('Enable phone alerts')}</button>}
        {registered && <button disabled={pending(saving || !online)} onClick={() => set(false)}>{t('Disable phone alerts')}</button>}
      </>}
      {tip && <button className="bare" onClick={() => show(false)}>{t('Dismiss')}</button>}
    </div>
  </fieldset>
}
