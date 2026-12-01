import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFile, cp, mkdir, readFile, readdir, stat, writeFile } from 'node:fs/promises'
import { dirname, extname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { buildSocial } from './brand-social.mjs'
import { buildTray } from './brand-tray.mjs'

const site = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const brand = join(site, 'public/brand')
const root = join(brand, 'sweep')
const source = join(root, 'source')
const sizes = [16, 24, 32, 48, 64, 96, 128, 180, 192, 256, 512, 1024]
const colors = { black: '#171717', white: '#fafafa', orange: '#f97844' }

function svg(width, height, body) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>`
}

async function save(relative, data) {
  const path = join(root, relative)
  await mkdir(dirname(path), { recursive: true })
  await writeFile(path, data)
}

async function png(relative, input, width, height = width) {
  await save(relative, await sharp(input).resize(width, height).png({ compressionLevel: 9 }).toBuffer())
}

function distance(point, first, last) {
  const dx = last[0] - first[0]
  const dy = last[1] - first[1]
  if (dx === 0 && dy === 0) return Math.hypot(point[0] - first[0], point[1] - first[1])
  return (
    Math.abs(dy * point[0] - dx * point[1] + last[0] * first[1] - last[1] * first[0]) / Math.hypot(dx, dy)
  )
}

function simplify(points, tolerance = 0.65) {
  let furthest = 0
  let maximum = tolerance
  for (let index = 1; index < points.length - 1; index++) {
    const value = distance(points[index], points[0], points.at(-1))
    if (value > maximum) {
      maximum = value
      furthest = index
    }
  }
  if (furthest === 0) return [points[0], points.at(-1)]
  return [
    ...simplify(points.slice(0, furthest + 1), tolerance).slice(0, -1),
    ...simplify(points.slice(furthest), tolerance),
  ]
}

function traceContours(alpha, width, minimum, shape, tolerance) {
  const stride = width + 1
  const edges = new Map()

  function filled(x, y) {
    return x >= 0 && y >= 0 && x < width && y < width && alpha[y * width + x] >= 128
  }

  function edge(x, y, endX, endY) {
    const key = y * stride + x
    const ends = edges.get(key) ?? []
    ends.push(endY * stride + endX)
    edges.set(key, ends)
  }

  for (let y = 0; y < width; y++) {
    for (let x = 0; x < width; x++) {
      if (!filled(x, y)) continue
      if (!filled(x, y - 1)) edge(x, y, x + 1, y)
      if (!filled(x + 1, y)) edge(x + 1, y, x + 1, y + 1)
      if (!filled(x, y + 1)) edge(x + 1, y + 1, x, y + 1)
      if (!filled(x - 1, y)) edge(x, y + 1, x, y)
    }
  }

  const paths = []
  while (edges.size > 0) {
    const start = edges.keys().next().value
    const points = []
    let current = start
    do {
      points.push([current % stride, Math.floor(current / stride)])
      const ends = edges.get(current)
      if (!ends?.length) throw new Error('The monochrome outline contains an open contour.')
      const next = ends.pop()
      if (ends.length === 0) edges.delete(current)
      current = next
    } while (current !== start)
    if (points.length < minimum) continue
    const outline = shape(points)
    const midpoint = Math.floor(outline.length / 2)
    paths.push([
      ...simplify(outline.slice(0, midpoint + 1), tolerance).slice(0, -1),
      ...simplify([...outline.slice(midpoint), outline[0]], tolerance).slice(0, -1),
    ])
  }
  if (paths.length !== 4)
    throw new Error(`Expected a ribbon and three blocks, found ${paths.length} contours.`)
  return paths
}

async function traceMark() {
  const width = 512
  const alpha = await sharp(join(source, 'mono.png'))
    .resize(width, width)
    .extractChannel('alpha')
    .raw()
    .toBuffer()
  const paths = traceContours(alpha, width, 20, (points) => points, 0.65)
  const outline = paths.map(
    (points) => `M${[...points, points[0]].map((point) => point.join(',')).join('L')}Z`,
  )
  return `<path fill-rule="evenodd" d="${outline.join('')}"/>`
}

function wordmarkAt(wordmark, x, y, width, height, color) {
  return wordmark
    .replace('<svg ', `<svg x="${x}" y="${y}" width="${width}" height="${height}" `)
    .replace('currentColor', color)
}

function imageAt(buffer, x, y, width, height = width) {
  return `<image x="${x}" y="${y}" width="${width}" height="${height}" href="data:image/png;base64,${buffer.toString('base64')}"/>`
}

function ico(images) {
  const header = Buffer.alloc(6 + images.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(images.length, 4)
  let offset = header.length
  images.forEach(({ size, data }, index) => {
    const entry = 6 + index * 16
    header[entry] = size === 256 ? 0 : size
    header[entry + 1] = size === 256 ? 0 : size
    header.writeUInt16LE(1, entry + 4)
    header.writeUInt16LE(32, entry + 6)
    header.writeUInt32LE(data.length, entry + 8)
    header.writeUInt32LE(offset, entry + 12)
    offset += data.length
  })
  return Buffer.concat([header, ...images.map((entry) => entry.data)])
}

async function icns() {
  const chunks = []
  for (const [size, type] of [
    [16, 'icp4'],
    [32, 'icp5'],
    [64, 'icp6'],
    [128, 'ic07'],
    [256, 'ic08'],
    [512, 'ic09'],
    [1024, 'ic10'],
  ]) {
    const data = await readFile(join(root, `icons/app-${size}.png`))
    const header = Buffer.alloc(8)
    header.write(type, 0, 'ascii')
    header.writeUInt32BE(data.length + 8, 4)
    chunks.push(header, data)
  }
  const header = Buffer.alloc(8)
  header.write('icns', 0, 'ascii')
  header.writeUInt32BE(8 + chunks.reduce((length, chunk) => length + chunk.length, 0), 4)
  return Buffer.concat([header, ...chunks])
}

async function main() {
  sharp.concurrency(2)
  const master = await readFile(join(source, 'app-icon.png'))
  const mark = await sharp(join(source, 'mark.png')).resize(1024).png().toBuffer()
  const wordmark = (await readFile(join(source, 'wordmark.svg'), 'utf8')).trim()
  const outline = await traceMark()
  await save('marks/full-color.png', mark)
  await save('marks/full-color.webp', await sharp(mark).webp({ quality: 95, alphaQuality: 100 }).toBuffer())

  for (const [name, color] of Object.entries(colors)) {
    const vector = svg(512, 512, `<g fill="${color}">${outline}</g>`)
    await save(`marks/mono-${name}.svg`, vector)
    await png(`marks/mono-${name}.png`, Buffer.from(vector), 1024)
    await save(`wordmarks/${name}.svg`, wordmark.replace('currentColor', color))
  }

  for (const size of sizes) await png(`icons/app-${size}.png`, master, size)
  for (const size of [192, 512]) {
    const icon = svg(
      size,
      size,
      `<rect width="${size}" height="${size}" fill="#fff0da"/>${imageAt(mark, size * 0.18, size * 0.18, size * 0.64)}`,
    )
    await png(`icons/maskable-${size}.png`, Buffer.from(icon), size)
  }
  await save('icons/kuizer.icns', await icns())

  for (const [theme, color] of [
    ['light', colors.black],
    ['dark', colors.white],
  ]) {
    for (const layout of ['horizontal', 'stacked']) {
      const stacked = layout === 'stacked'
      const width = stacked ? 1000 : 1600
      const height = stacked ? 1000 : 480
      const artwork = stacked ? imageAt(mark, 200, 24, 600) : imageAt(mark, 24, 24, 432)
      const letters = stacked
        ? wordmarkAt(wordmark, 140, 730, 720, 170, color)
        : wordmarkAt(wordmark, 500, 136, 1040, 208, color)
      const lockup = svg(width, height, artwork + letters)
      await save(`logos/${layout}-${theme}.svg`, lockup)
      await png(`logos/${layout}-${theme}.png`, Buffer.from(lockup), width, height)
      await save(
        `logos/${layout}-${theme}.webp`,
        await sharp(Buffer.from(lockup)).webp({ quality: 95, alphaQuality: 100 }).toBuffer(),
      )
      const monoMark = `<g transform="translate(${stacked ? 200 : 24},24) scale(${(stacked ? 600 : 432) / 512})" fill="${color}">${outline}</g>`
      const monochrome = svg(width, height, monoMark + letters)
      await save(`logos/${layout}-mono-${theme}.svg`, monochrome)
      await png(`logos/${layout}-mono-${theme}.png`, Buffer.from(monochrome), width, height)
    }
  }

  const faviconImages = []
  for (const size of [16, 32, 48, 64, 128, 256]) {
    const input =
      size <= 48 ? Buffer.from(svg(512, 512, `<g fill="${colors.orange}">${outline}</g>`)) : master
    const data = await sharp(input).resize(size, size).png().toBuffer()
    await save(`favicons/favicon-${size}.png`, data)
    faviconImages.push({ size, data })
  }
  await save('favicons/favicon.ico', ico(faviconImages))
  await png('favicons/apple-touch-icon.png', master, 180)
  for (const [theme, color] of [
    ['light', colors.black],
    ['dark', colors.white],
  ]) {
    await save(`favicons/favicon-${theme}.svg`, svg(512, 512, `<g fill="${color}">${outline}</g>`))
  }

  await buildSocial({ source, master, wordmark, save })
  await buildTray({ mono: join(source, 'mono.png'), trace: traceContours, save })
  for (const theme of ['light', 'dark']) {
    await png(`email/signature-${theme}.png`, join(root, `logos/horizontal-${theme}.png`), 600, 180)
  }

  await copyFile(join(root, 'icons/app-512.png'), join(brand, 'kuizer.png'))
  await sharp(master).resize(128).webp({ quality: 92 }).toFile(join(brand, 'kuizer.webp'))
  await copyFile(join(root, 'favicons/favicon-32.png'), join(site, 'src/app/icon.png'))
  await copyFile(join(root, 'favicons/favicon.ico'), join(site, 'src/app/favicon.ico'))
  await copyFile(join(root, 'favicons/apple-touch-icon.png'), join(site, 'src/app/apple-icon.png'))

  const packaging = resolve(site, '../packaging')
  for (const size of [32, 128, 256, 512]) {
    await copyFile(join(root, `icons/app-${size}.png`), join(packaging, `icons/${size}x${size}.png`))
  }
  await copyFile(join(root, 'marks/mono-orange.svg'), join(packaging, 'kuizer-gui.svg'))
  await copyFile(join(root, 'social/github-dark.png'), resolve(site, '../.github/social-preview.png'))
  const symbolic = 'com.remcostoeten.kuizer-symbolic.svg'
  await copyFile(join(root, 'tray/linux', symbolic), join(packaging, 'icons', symbolic))
  await cp(join(root, 'tray/macos'), join(packaging, 'macos/tray'), { recursive: true })
  await cp(join(root, 'tray/linux'), join(packaging, 'icons/tray'), {
    recursive: true,
    filter: (path) => !path.endsWith('.svg'),
  })

  const files = []
  async function collect(directory, prefix = '') {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
      const relative = join(prefix, entry.name)
      if (entry.isDirectory()) await collect(join(directory, entry.name), relative)
      else if (entry.name !== 'manifest.json') {
        const data = await readFile(join(directory, entry.name))
        const format = extname(entry.name).slice(1)
        const dimensions = ['png', 'webp', 'jpg'].includes(format) ? await sharp(data).metadata() : {}
        files.push({
          path: relative,
          format,
          bytes: data.length,
          width: dimensions.width,
          height: dimensions.height,
          sha256: createHash('sha256').update(data).digest('hex'),
          ...(format === 'svg'
            ? {
                artwork: data.includes('<image')
                  ? 'raster mark with outlined vector typography'
                  : 'vector paths',
              }
            : {}),
        })
      }
    }
  }
  await collect(root)
  await save(
    'manifest.json',
    JSON.stringify(
      {
        identity: 'kuizer / Sweep',
        selectedConcept: 'Round 01 / Sweep',
        primaryColor: colors.orange,
        files: files.sort((a, b) => a.path.localeCompare(b.path)),
      },
      null,
      2,
    ) + '\n',
  )
  const archive = join(brand, 'kuizer-sweep-brand-kit.zip')
  execFileSync('zip', ['-q', '-r', '-FS', archive, 'sweep'], { cwd: brand })
  console.log(
    `Exported ${files.length} files. Kit: ${archive} (${Math.round((await stat(archive)).size / 1024 / 1024)} MB)`,
  )
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
