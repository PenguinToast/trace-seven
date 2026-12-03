// A phone can spend minutes out of coverage. Back off after a failed
// request, but try immediately when connectivity or the tab returns.
// Keep a visible retry even if the OS still reports the device offline.
export function retryConnection(connect: () => void, delay: number) {
  function retry() {
    cancel()
    connect()
  }
  function resume() {
    if (!document.hidden) retry()
  }
  function cancel() {
    window.clearTimeout(timer)
    window.removeEventListener('online', retry)
    document.removeEventListener('visibilitychange', resume)
  }
  const timer = window.setTimeout(() => {
    if (!document.hidden || navigator.onLine) retry()
  }, delay + Math.random() * 500)
  window.addEventListener('online', retry)
  document.addEventListener('visibilitychange', resume)
  return cancel
}
