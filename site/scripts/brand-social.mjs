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
    mascot: [700, 96, 470],
    cubes: [
      [0, 700, 452, 46, -16],
      [2, 652, 520, 30, 14],
      [1, 734, 536, 24, 10],
      [0, 618, 456, 20, 20],
      [1, 672, 418, 16, -12],
      [2, 588, 548, 14, 8],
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
    mascot: [656, 92, 450],
    cubes: [
      [0, 654, 438, 44, -16],
      [2, 608, 504, 28, 14],
      [1, 690, 520, 23, 10],
      [0, 574, 440, 19, 20],
      [1, 628, 406, 15, -12],
      [2, 546, 532, 13, 8],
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
    mascot: [964, 42, 400],
    cubes: [
      [0, 936, 352, 42, -16],
      [2, 888, 410, 27, 14],
      [1, 972, 426, 22, 10],
      [0, 846, 352, 18, 20],
      [1, 908, 298, 14, -12],
      [2, 812, 428, 13, 8],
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
    mascot: [900, 20, 272],
    cubes: [
      [0, 866, 228, 32, -16],
      [2, 826, 270, 20, 14],
      [1, 892, 282, 17, 10],
      [0, 792, 228, 14, 20],
      [1, 842, 188, 11, -12],
      [2, 764, 274, 10, 8],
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
    mascot: [350, 66, 560],
    cubes: [
      [0, 318, 520, 54, -16],
      [2, 258, 594, 34, 14],
      [1, 372, 616, 28, 10],
      [0, 206, 510, 23, 20],
      [1, 272, 450, 18, -12],
      [2, 168, 588, 16, 8],
    ],
  },
]

function requireFonts() {
  for (const family of families) {
    const found = execFileSync('fc-match', ['-f', '%{family}', family], { encoding: 'utf8' })
    if (!found.split(',').includes(family)) throw new Error(`Install the font "${family}" first.`)
  }
}

function roundEven(value) {
  return value % 1 === 0.5 ? 2 * Math.round(value / 2) : Math.round(value)
}

async function placeMascot(input, [left, top, width]) {
  return { input: await sharp(input).resize(width, width).png().toBuffer(), left, top }
}

async function placeCube(sources, [index, x, y, size, rotation]) {
  const clear = { r: 0, g: 0, b: 0, alpha: 0 }
  const rotated = await sharp(sources[index]).rotate(-rotation, { background: clear }).png().toBuffer()
  const trimmed = await sharp(rotated).trim({ background: clear, threshold: 0 }).png().toBuffer()
  const { data, info } = await sharp(trimmed)
    .resize(size, size, { fit: 'inside' })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true })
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
 * await buildSocial({ source, wordmark, save })
 */
export async function buildSocial({ source, wordmark, save }) {
  requireFonts()
  const sources = [1, 2, 3].map((index) => join(source, `mascot/cube-${index}.png`))
  const hero = join(source, 'mascot/hero.png')
  for (const layout of layouts) {
    const mascot = await placeMascot(hero, layout.mascot)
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
        .composite([{ input: text }, mascot, ...cubes])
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
