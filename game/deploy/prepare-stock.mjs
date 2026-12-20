import { createHash } from 'node:crypto'
import hashes from '../data/cardArt.json' with { type: 'json' }
import compact from '../data/compactPrints.json' with { type: 'json' }
import titles from '../data/printedTitles.json' with { type: 'json' }
import stock from '../data/translatedArt.json' with { type: 'json' }
import { checkoutMediaPath } from '../server/mediaManifest.ts'
import { localizedZoom } from '../server/printDetails/stockZoom.ts'
import { preparePrints } from './print-cache.mjs'
import { prepareStockZoom } from './stock-zoom.mjs'

export async function prepareStock() {
  const jobs = []
  for (const [locale, prints] of Object.entries(stock)) {
    for (const [code, path] of Object.entries(prints)) {
      const zoom = localizedZoom(locale, code)
      if (!zoom) continue
      const sources = [checkoutMediaPath(compact[path] ?? path)]
      // localPrint.py typesets missing translations on this exact scan.
      // Published sheets can have distinct crops, credits and illustrations.
      let key
      if (!Object.hasOwn(titles[locale], code)) {
        const [base, face] = code.split('/')
        key = hashes[base][Number(face ?? 0)]
        if (!/^[0-9a-f]{64}$/.test(key)) throw Error('Missing HD stock scan: ' + code)
        sources.push(checkoutMediaPath('/art/objects/' + key.slice(0, 2) + '/' + key + '.webp'))
      }
      jobs.push({ locale, code, sources, key, output: checkoutMediaPath(zoom) })
    }
  }
  await preparePrints('stock', jobs, [
    new URL('./stock-zoom.mjs', import.meta.url),
    new URL('../server/printDetails/currentPanels.json', import.meta.url),
  ], ({ locale, code, key }, [thumb, full]) => {
    if (full && createHash('sha256').update(full).digest('hex') !== key)
      throw Error('Wrong HD stock scan: ' + code)
    return prepareStockZoom(locale, code, thumb, full)
  })
}
