// Loaded only in the isolated email flow test child. The production sender
// retains a fixed HTTPS destination. Forward its body to the test's mailbox.
const original = globalThis.fetch
const capture = new URL(process.env.TEST_MAIL_CAPTURE!)
if (capture.origin !== 'http://127.0.0.1:' + capture.port) throw Error('Expected a local test mailbox')
globalThis.fetch = (url, init) => url === 'https://api.resend.com/emails'
  ? original(capture, { method: 'POST', body: init?.body, headers: { 'Content-Type': 'application/json' } })
  : original(url, init)
