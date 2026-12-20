// The shell pins optional scripts just as it pins game.js. Loading a module
// script with SRI first puts the verified module into the browser's module
// map; import() then gives the caller its exports without a second fetch.
const modules = new Map<string, Promise<unknown>>()
const retries = new Map<string, number>()

async function download(name: string) {
  const hash = document.querySelector<HTMLMetaElement>('meta[name="module-' + name + '"]')?.content
  if (!hash || !/^[a-f0-9]{64}$/.test(hash)) throw Error('Unknown game module: ' + name)
  // A failed module fetch can remain in the module map for this document.
  const attempt = retries.get(name)
  const url = '/modules/' + name + '/' + hash + '.js' + (attempt ? '?retry=' + attempt : '')
  const script = document.createElement('script')
  script.type = 'module'
  script.src = url
  script.integrity = 'sha256-' + btoa(String.fromCharCode(...hash.match(/../g)!.map(hex => parseInt(hex, 16))))
  try {
    await new Promise<void>((resolve, reject) => {
      script.onload = () => resolve()
      script.onerror = () => reject(Error('Could not load ' + name))
      document.head.append(script)
    })
    return await import(url)
  } finally {
    script.remove()
  }
}

export function loadModule(name: string) {
  if (!modules.has(name)) modules.set(name, download(name).catch(error => {
    modules.delete(name)
    retries.set(name, (retries.get(name) ?? 0) + 1)
    throw error
  }))
  return modules.get(name)!
}
