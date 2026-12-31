import { copyFile, mkdir, readdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { brotliCompressSync, constants, gzipSync } from 'node:zlib'

await mkdir('out/licenses', { recursive: true })
await copyFile('LICENSE', 'out/licenses/iskra-saver.txt')
await copyFile('app/fonts/OFL.txt', 'out/licenses/onest.txt')

for (const file of await readdir('out', { recursive: true })) {
  if (!/\.(js|css|html|svg|txt)$/.test(file)) continue
  const path = join('out', file)
  const data = await readFile(path)
  if (data.length < 1024) continue
  const br = brotliCompressSync(data, { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } })
  const gzip = gzipSync(data)
  if (br.length < data.length) await writeFile(path + '.br', br)
  if (gzip.length < data.length) await writeFile(path + '.gz', gzip)
}
