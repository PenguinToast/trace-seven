import { rpc } from '../client.ts'
import type { Locale } from '../i18n/messages.ts'

type Reply = { publicKey: string; enabled: boolean; stale: boolean }
export type DeviceAlerts = Reply & { subscription?: PushSubscription | null; needsNewKey: boolean }
const workerPath = '/join-alerts.js'

export const supportsJoinPush = () => isSecureContext && 'serviceWorker' in navigator &&
  'PushManager' in window && 'Notification' in window

function keyBytes(key: string) {
  return Uint8Array.from(atob(key.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0))
}

function keyChanged(sub: PushSubscription | null | undefined, expected: string) {
  const key = sub?.options?.applicationServerKey
  if (!key || !expected) return false
  const actual = new Uint8Array(key)
  const wanted = keyBytes(expected)
  return actual.length !== wanted.length || actual.some((value, i) => value !== wanted[i])
}

export async function readDeviceAlerts(accountId: string) {
  let sub
  try {
    const registration = await navigator.serviceWorker?.getRegistration('/')
    sub = await registration?.pushManager?.getSubscription()
  } catch { /* Blocked browser storage must still allow session opt-out. */ }
  // Granted origin permission alone says nothing about this account's opt-in.
  const status = await rpc<Reply>('joinPushStatus', { accountId, subscription: sub?.toJSON() }, 'manual')
  return { ...status, subscription: sub, needsNewKey: keyChanged(sub, status.publicKey) }
}

async function activeWorker() {
  const registration = await navigator.serviceWorker.register(workerPath, { scope: '/' })
  const worker = registration.active ?? registration.installing ?? registration.waiting
  if (!worker) throw Error('Missing push worker')
  // register() may resolve before activation. ready could wait indefinitely
  // on a failed install or resolve to a different (more specific) scope.
  await new Promise<void>((resolve, reject) => {
    const finish = () => {
      worker.removeEventListener('statechange', check)
      window.clearTimeout(timer)
      if (worker.state === 'activated') resolve()
      else reject(Error('Push worker did not activate'))
    }
    const check = () => {
      if (worker.state === 'activated' || worker.state === 'redundant') finish()
    }
    const timer = window.setTimeout(finish, 15_000)
    worker.addEventListener('statechange', check)
    check()
  })
  return registration
}

export async function changeDeviceAlerts(accountId: string, status: DeviceAlerts, enabled: boolean, locale: Locale, signal: AbortSignal) {
  let sub = status.subscription
  if (enabled) {
    // Ask directly from the button gesture, before worker/network awaits.
    if (Notification.permission !== 'granted' && await Notification.requestPermission() !== 'granted') return
    signal.throwIfAborted()
    const registration = await activeWorker()
    sub = await registration.pushManager.getSubscription()
    signal.throwIfAborted()
    if (sub && keyChanged(sub, status.publicKey)) {
      await sub.unsubscribe()
      sub = undefined
    }
    signal.throwIfAborted()
    sub ??= await registration.pushManager.subscribe({
      userVisibleOnly: true, applicationServerKey: keyBytes(status.publicKey),
    })
  }
  signal.throwIfAborted()
  // Disable the session's binding without revoking the origin subscription.
  // It may already belong to a newer login in another tab.
  const subscription = enabled || !status.stale ? sub?.toJSON() : undefined
  const result = await rpc<Reply>('setJoinPush', { accountId, subscription, enabled, locale }, 'manual')
  return { ...result, subscription: sub, needsNewKey: false }
}
