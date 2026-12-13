import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFile, cp, mkdir, readFile, readdir, stat, writeFile } from 'node:fs/promises'
import { dirname, extname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { dmgBackground } from './brand-dmg.mjs'
import { buildSocial } from './brand-social.mjs'
import { buildTray } from './brand-tray.mjs'

const site = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const brand = join(site, 'public/brand')
const root = join(brand, 'sweep')
const source = join(root, 'source')
const sizes = [16, 24, 32, 48, 64, 96, 128, 180, 192, 256, 512, 1024]
const smallSize = 48
const markBox = '140 185 720 720'
const colors = { black: '#171717', white: '#fafafa', orange: '#f97844' }

function svg(width, height, body) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>`
}

async function save(relative, data) {
  const path = join(root, relative)
  await mkdir(dirname(path), { recursive: true })
  await writeFile(path, data)
}

async function copyInto(from, to) {
  await save(to, await readFile(join(root, from)))
}

async function png(relative, input, width, height = width) {
  await save(relative, await sharp(input).resize(width, height).png({ compressionLevel: 9 }).toBuffer())
}

function vectorAt(artwork, x, y, width, viewBox = '0 0 1024 1024') {
  return artwork.replace(
    /<svg [^>]*>/,
    `<svg x="${x}" y="${y}" width="${width}" height="${width}" viewBox="${viewBox}">`,
  )
}

async function readVector(name) {
  return (await readFile(join(source, `${name}.svg`), 'utf8')).trim()
}

async function raster(artwork, size = 1024) {
  return sharp(Buffer.from(artwork), { density: 72 }).resize(size, size).png().toBuffer()
}

function wordmarkAt(wordmark, x, y, width, height, color) {
  return wordmark
    .replace('<svg ', `<svg x="${x}" y="${y}" width="${width}" height="${height}" `)
    .replace('currentColor', color)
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
  const artwork = {
    light: { full: await readVector('app-icon'), small: await readVector('small') },
    dark: { full: await readVector('app-icon-dark'), small: await readVector('small-dark') },
  }
  const mark = await readVector('mark')
  const bleed = Buffer.from(await readVector('full-bleed'))
  const wordmark = await readVector('wordmark')
  const mono = await readVector('mono')
  const outline = mono.replace(/<\/?svg[^>]*>/g, '')
  const croppedMark = Buffer.from(svg(1024, 1024, vectorAt(mark, 0, 0, 1024, markBox)))

  async function icon(theme, size) {
    return raster(size <= smallSize ? artwork[theme].small : artwork[theme].full, size)
  }

  await save('marks/full-color.svg', croppedMark)
  await png('marks/full-color.png', croppedMark, 1024)
  await save(
    'marks/full-color.webp',
    await sharp(croppedMark).webp({ quality: 95, alphaQuality: 100 }).toBuffer(),
  )
  for (const pose of ['hero', 'idle', 'happy']) {
    await copyInto(`source/mascot/${pose}.png`, `mascot/${pose}.png`)
  }
  await copyInto('source/mascot/kuizer.glb', 'mascot/kuizer.glb')

  for (const [name, color] of Object.entries(colors)) {
    const vector = svg(1024, 1024, `<g fill="${color}">${outline}</g>`)
    await save(`marks/mono-${name}.svg`, vector)
    await png(`marks/mono-${name}.png`, Buffer.from(vector), 1024)
    await save(`wordmarks/${name}.svg`, wordmark.replace('currentColor', color))
  }

  for (const size of sizes) {
    await save(`icons/app-${size}.png`, await icon('light', size))
    await save(`icons/app-dark-${size}.png`, await icon('dark', size))
  }
  for (const size of [192, 512]) await png(`icons/maskable-${size}.png`, bleed, size)
  await save('icons/kuizer.icns', await icns())

  for (const [theme, color] of [
    ['light', colors.black],
    ['dark', colors.white],
  ]) {
    for (const layout of ['horizontal', 'stacked']) {
      const stacked = layout === 'stacked'
      const width = stacked ? 1000 : 1600
      const height = stacked ? 1000 : 480
      const symbol = stacked ? vectorAt(mark, 200, 60, 600, markBox) : vectorAt(mark, 24, 24, 432, markBox)
      const letters = stacked
        ? wordmarkAt(wordmark, 140, 730, 720, 170, color)
        : wordmarkAt(wordmark, 500, 136, 1040, 208, color)
      const lockup = svg(width, height, symbol + letters)
      await save(`logos/${layout}-${theme}.svg`, lockup)
      await png(`logos/${layout}-${theme}.png`, Buffer.from(lockup), width, height)
      await save(
        `logos/${layout}-${theme}.webp`,
        await sharp(Buffer.from(lockup)).webp({ quality: 95, alphaQuality: 100 }).toBuffer(),
      )
      const monoMark = `<g transform="translate(${stacked ? 200 : 24},${stacked ? 60 : 24}) scale(${(stacked ? 600 : 432) / 1024})" fill="${color}">${outline}</g>`
      const monochrome = svg(width, height, monoMark + letters)
      await save(`logos/${layout}-mono-${theme}.svg`, monochrome)
      await png(`logos/${layout}-mono-${theme}.png`, Buffer.from(monochrome), width, height)
    }
  }

  const faviconImages = []
  for (const size of [16, 32, 48, 64, 128, 256]) {
    const data = await icon('light', size)
    await save(`favicons/favicon-${size}.png`, data)
    if (size <= 48) faviconImages.push({ size, data })
  }
  await save('favicons/favicon.ico', ico(faviconImages))
  await png('favicons/apple-touch-icon.png', bleed, 180)
  for (const theme of ['light', 'dark']) await save(`favicons/favicon-${theme}.svg`, artwork[theme].small)

  await buildSocial({ source, wordmark, save })
  await buildTray({ mono: await readVector('mono-small'), save })
  for (const theme of ['light', 'dark']) {
    await png(`email/signature-${theme}.png`, join(root, `logos/horizontal-${theme}.png`), 600, 180)
  }

  await copyFile(join(root, 'icons/app-512.png'), join(brand, 'kuizer.png'))
  for (const [theme, name] of [
    ['light', 'kuizer.webp'],
    ['dark', 'kuizer-dark.webp'],
  ]) {
    await sharp(await raster(artwork[theme].full, 256))
      .webp({ quality: 92 })
      .toFile(join(brand, name))
  }
  await sharp(join(source, 'mascot/happy.png'))
    .resize(640, 640)
    .webp({ quality: 90, alphaQuality: 95 })
    .toFile(join(brand, 'kuizer-happy.webp'))
  await copyFile(join(root, 'favicons/favicon-32.png'), join(site, 'src/app/icon.png'))
  await copyFile(join(root, 'favicons/favicon.ico'), join(site, 'src/app/favicon.ico'))
  await copyFile(join(root, 'favicons/apple-touch-icon.png'), join(site, 'src/app/apple-icon.png'))

  const packaging = resolve(site, '../packaging')
  for (const size of [32, 128, 256, 512]) {
    await copyFile(join(root, `icons/app-${size}.png`), join(packaging, `icons/${size}x${size}.png`))
  }
  await copyFile(join(source, 'app-icon-flat.svg'), join(packaging, 'kuizer-gui.svg'))
  await copyFile(join(root, 'social/github-dark.png'), resolve(site, '../.github/social-preview.png'))
  await writeFile(join(packaging, 'macos/dmg-background.png'), await dmgBackground({ source, wordmark }))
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
        artwork: 'Vector broom mascot with a Blender model',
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
