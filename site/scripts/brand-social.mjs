import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import sharp from 'sharp'

const aspect = 4094 / 710
const families = ['Inter Display', 'IBM Plex Mono Text']
const themes = {
  dark: { background: '#111111', heading: '#fafafa', detail: '#c5b9ae', url: '#b4a79c' },
  light: { background: '#f7f4f1', heading: '#171717', detail: '#5e534b', url: '#73665d' },
}

const layouts = [
  {
    name: 'github',
    width: 1280,
    height: 640,
    wordmark: [88, 92, 54],
    heading: [85, 316, 72, -1.5],
    detail: [87, 374, 23, -0.25],
    url: [87, 542, 23],
    icon: [746, 142, 384],
    cubes: [
      [1, 1152, 146, 40, -5, 0.97],
      [0, 1114, 92, 32, 13, 0.9],
      [2, 1179, 204, 28, -14, 0.88],
      [1, 1204, 112, 24, 16, 0.74],
      [0, 1168, 52, 19, -11, 0.6],
      [2, 1239, 152, 17, 10, 0.48],
      [1, 1244, 64, 13, -18, 0.34],
    ],
  },
  {
    name: 'opengraph',
    width: 1200,
    height: 630,
    wordmark: [80, 88, 50],
    heading: [77, 308, 68, -1.5],
    detail: [79, 364, 21.5, -0.25],
    url: [79, 534, 22],
    icon: [696, 146, 362],
    cubes: [
      [1, 1080, 150, 38, -5, 0.97],
      [0, 1044, 98, 30, 13, 0.9],
      [2, 1106, 204, 26, -14, 0.88],
      [1, 1128, 116, 22, 16, 0.74],
      [0, 1094, 58, 18, -11, 0.6],
      [2, 1160, 154, 16, 10, 0.48],
      [1, 1166, 70, 12, -18, 0.34],
    ],
  },
  {
    name: 'banner',
    width: 1500,
    height: 500,
    wordmark: [92, 74, 46],
    heading: [89, 256, 68, -1.5],
    detail: [91, 310, 23, -0.25],
    url: [91, 422, 22],
    icon: [988, 92, 326],
    cubes: [
      [1, 1340, 108, 36, -6, 0.97],
      [0, 1308, 60, 28, 12, 0.9],
      [2, 1368, 162, 25, -14, 0.88],
      [1, 1392, 82, 22, 16, 0.74],
      [0, 1362, 36, 17, -10, 0.58],
      [2, 1430, 122, 16, 10, 0.48],
      [1, 1446, 52, 12, -18, 0.34],
    ],
  },
  {
    name: 'readme',
    width: 1280,
    height: 320,
    wordmark: [68, 48, 36],
    heading: [66, 164, 56, -1.3],
    detail: [68, 210, 20.5, -0.2],
    url: [68, 268, 19],
    icon: [896, 48, 232],
    cubes: [
      [1, 1152, 76, 28, -6, 0.96],
      [0, 1126, 38, 22, 12, 0.88],
      [2, 1176, 118, 20, -14, 0.86],
      [1, 1196, 56, 17, 16, 0.7],
      [2, 1226, 92, 14, 10, 0.48],
      [0, 1236, 34, 11, -16, 0.34],
    ],
  },
  {
    name: 'square',
    width: 1200,
    height: 1200,
    centered: true,
    wordmark: [(1200 - 56 * aspect) / 2, 706, 56],
    heading: [600, 870, 76, -1.8],
    detail: [600, 936, 25, -0.25],
    url: [600, 1098, 25],
    icon: [366, 136, 468],
    cubes: [
      [1, 864, 166, 46, -5, 0.97],
      [0, 822, 102, 36, 13, 0.9],
      [2, 898, 234, 32, -14, 0.88],
      [1, 926, 126, 28, 16, 0.74],
      [0, 888, 58, 22, -11, 0.58],
      [2, 968, 174, 20, 10, 0.46],
      [1, 982, 76, 15, -18, 0.34],
    ],
  },
]

function requireFonts() {
  for (const family of families) {
    const found = execFileSync('fc-match', ['-f', '%{family}', family], { encoding: 'utf8' })
    if (!found.split(',').includes(family)) throw new Error(`Install the font "${family}" first.`)
  }
}

async function iconBounds(input) {
  const { data, info } = await sharp(input)
    .ensureAlpha()
    .extractChannel('alpha')
    .raw()
    .toBuffer({ resolveWithObject: true })
  let left = info.width
  let top = info.height
  let right = 0
  for (let y = 0; y < info.height; y++) {
    for (let x = 0; x < info.width; x++) {
      if (data[y * info.width + x] <= 10) continue
      left = Math.min(left, x)
      right = Math.max(right, x)
      top = Math.min(top, y)
    }
  }
  return { left, top, width: right - left + 1, fullWidth: info.width, fullHeight: info.height }
}

function roundEven(value) {
  return value % 1 === 0.5 ? 2 * Math.round(value / 2) : Math.round(value)
}

async function placeIcon(input, bounds, [x, y, width]) {
  const scale = width / bounds.width
  return {
    input: await sharp(input)
      .resize(Math.round(bounds.fullWidth * scale), Math.round(bounds.fullHeight * scale), { fit: 'fill' })
      .png()
      .toBuffer(),
    left: Math.round(x - bounds.left * scale),
    top: Math.round(y - bounds.top * scale),
  }
}

async function placeCube(sources, [index, x, y, size, rotation, opacity]) {
  const clear = { r: 0, g: 0, b: 0, alpha: 0 }
  const rotated = await sharp(sources[index]).rotate(-rotation, { background: clear }).png().toBuffer()
  const trimmed = await sharp(rotated).trim({ background: clear, threshold: 0 }).png().toBuffer()
  const { data, info } = await sharp(trimmed)
    .resize(size, size, { fit: 'inside' })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true })
  for (let at = 3; at < data.length; at += 4) data[at] *= opacity
  return {
    input: data,
    raw: { width: info.width, height: info.height, channels: 4 },
    left: roundEven(x - info.width / 2),
    top: roundEven(y - info.height / 2),
  }
}

function letters(layout, theme, wordmark) {
  const [x, y, height] = layout.wordmark
  const anchor = layout.centered ? ' text-anchor="middle"' : ''
  const logo = wordmark
    .replace('<svg ', `<svg x="${x}" y="${y}" width="${height * aspect}" height="${height}" `)
    .replace('currentColor', theme.heading)

  function line([left, baseline, size, spacing = 0.2], family, weight, color, text) {
    return `<text x="${left}" y="${baseline}" fill="${color}" font-family="${family}" font-weight="${weight}" font-size="${size}" letter-spacing="${spacing}"${anchor}>${text}</text>`
  }

  const [sans, mono] = families
  return Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${layout.width * 2}" height="${layout.height * 2}" viewBox="0 0 ${layout.width} ${layout.height}">${logo}${line(layout.heading, sans, 700, theme.heading, 'Reclaim your disk.')}${line(layout.detail, mono, 400, theme.detail, 'Caches, trash, build output and duplicates.')}${line(layout.url, mono, 400, theme.url, 'kuizer.app')}</svg>`,
  )
}

/**
 * @name buildSocial
 * @description Renders every social image in both themes and passes each file
 * to the save callback.
 *
 * @example
 * await buildSocial({ source, master, wordmark, save })
 */
export async function buildSocial({ source, master, wordmark, save }) {
  requireFonts()
  const sources = [1, 2, 3].map((index) => join(source, `cubes/cube-${index}.png`))
  const bounds = await iconBounds(master)
  for (const layout of layouts) {
    const icon = await placeIcon(master, bounds, layout.icon)
    const cubes = []
    for (const cube of layout.cubes) cubes.push(await placeCube(sources, cube))
    for (const [name, theme] of Object.entries(themes)) {
      const text = await sharp(letters(layout, theme, wordmark))
        .resize(layout.width, layout.height)
        .png()
        .toBuffer()
      const image = await sharp({
        create: { width: layout.width, height: layout.height, channels: 4, background: theme.background },
      })
        .composite([{ input: text }, icon, ...cubes])
        .png()
        .toBuffer()
      const flat = sharp(image).removeAlpha()
      await save(
        `social/${layout.name}-${name}.png`,
        await flat.clone().png({ compressionLevel: 9 }).toBuffer(),
      )
      await save(
        `social/${layout.name}-${name}.jpg`,
        await flat.clone().jpeg({ quality: 92, mozjpeg: true }).toBuffer(),
      )
    }
  }
}
