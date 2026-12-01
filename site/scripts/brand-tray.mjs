import sharp from 'sharp'

const work = 512
const macos = [
  ['kuizerTemplate.png', 18, 15.5],
  ['kuizerTemplate@2x.png', 36, 31],
  ['kuizerTemplate@3x.png', 54, 46.5],
  ['kuizerTemplate-22.png', 22, 18],
  ['kuizerTemplate-22@2x.png', 44, 36],
]
const linux = [
  [16, 14],
  [22, 18],
  [24, 20],
  [32, 27],
  [44, 36],
  [48, 40],
]

function roundEven(value) {
  return value % 1 === 0.5 ? 2 * Math.round(value / 2) : Math.round(value)
}

async function loadGlyph(input) {
  const { data, info } = await sharp(input)
    .extractChannel('alpha')
    .raw()
    .toBuffer({ resolveWithObject: true })
  let left = info.width
  let top = info.height
  let right = 0
  let bottom = 0
  for (let y = 0; y < info.height; y++) {
    for (let x = 0; x < info.width; x++) {
      if (data[y * info.width + x] <= 10) continue
      left = Math.min(left, x)
      right = Math.max(right, x)
      top = Math.min(top, y)
      bottom = Math.max(bottom, y)
    }
  }
  const width = right - left + 1
  const height = bottom - top + 1
  const image = await sharp(data, { raw: { width: info.width, height: info.height, channels: 1 } })
    .extract({ left, top, width, height })
    .png()
    .toBuffer()
  return { image, width, height }
}

async function fitGlyph(glyph, canvas, size) {
  const scale = size / Math.max(glyph.width, glyph.height)
  const width = roundEven(glyph.width * scale)
  const height = roundEven(glyph.height * scale)
  const small = await sharp(glyph.image)
    .resize(width, height, { fit: 'fill' })
    .toColourspace('b-w')
    .raw()
    .toBuffer()
  const alpha = new Uint8Array(canvas * canvas)
  const left = Math.floor((canvas - width) / 2)
  const top = Math.floor((canvas - height) / 2)
  for (let y = 0; y < height; y++)
    alpha.set(small.subarray(y * width, (y + 1) * width), (top + y) * canvas + left)
  return alpha
}

function smooth(points) {
  let current = points
  for (let pass = 0; pass < 3; pass++) {
    current = current.flatMap(([x, y], index) => {
      const [nextX, nextY] = current[(index + 1) % current.length]
      return [
        [0.75 * x + 0.25 * nextX, 0.75 * y + 0.25 * nextY],
        [0.25 * x + 0.75 * nextX, 0.25 * y + 0.75 * nextY],
      ]
    })
  }
  return current
}

function tracePath(alpha, box, trace) {
  const paths = trace(alpha, work, 24, (points) => smooth(points), 0.55)
  return paths
    .map(
      (points) =>
        `M${points.map((point) => point.map((value) => ((value * box) / work).toFixed(2)).join(',')).join('L')}Z`,
    )
    .join('')
}

async function tint(glyph, canvas, size, color) {
  const alpha = await fitGlyph(glyph, canvas, size)
  const data = Buffer.alloc(canvas * canvas * 4)
  alpha.forEach((value, index) => {
    const level = value / 255
    const sharpened = canvas <= 22 ? Math.min(1, Math.max(0, (level - 0.04) / 0.9)) ** 0.88 : level
    data.fill(color, index * 4, index * 4 + 3)
    data[index * 4 + 3] = Math.round(sharpened * 255)
  })
  return sharp(data, { raw: { width: canvas, height: canvas, channels: 4 } })
    .png({ compressionLevel: 9 })
    .toBuffer()
}

/**
 * @name buildTray
 * @description Renders the macOS template images and Linux tray icons from the
 * monochrome mark and passes each file to the save callback.
 *
 * @example
 * await buildTray({ mono, trace, save })
 */
export async function buildTray({ mono, trace, save }) {
  const glyph = await loadGlyph(mono)

  async function vector(box, inset, render) {
    const alpha = await fitGlyph(glyph, work, (work * (box - 2 * inset)) / box)
    const path = tracePath(alpha, box, trace)
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${box}" height="${box}" viewBox="0 0 ${box} ${box}">\n${render(path)}\n</svg>\n`
  }

  await save(
    'tray/linux/com.remcostoeten.kuizer-symbolic.svg',
    await vector(
      16,
      0.9,
      (path) =>
        `  <style type="text/css" id="current-color-scheme">\n    .ColorScheme-Text { color: #222222; }\n  </style>\n  <path class="ColorScheme-Text" fill="currentColor" fill-rule="evenodd" d="${path}"/>`,
    ),
  )
  await save(
    'tray/kuizer-tray-template.svg',
    await vector(24, 2, (path) => `  <path fill="currentColor" fill-rule="evenodd" d="${path}"/>`),
  )
  await save(
    'tray/macos/kuizerTemplate.svg',
    await vector(18, 1.2, (path) => `  <path fill="#000000" fill-rule="evenodd" d="${path}"/>`),
  )
  for (const [name, canvas, size] of macos)
    await save(`tray/macos/${name}`, await tint(glyph, canvas, size, 0))
  for (const [canvas, size] of linux) {
    await save(`tray/linux/tray-dark-${canvas}.png`, await tint(glyph, canvas, size, 0x17))
    await save(`tray/linux/tray-light-${canvas}.png`, await tint(glyph, canvas, size, 0xfa))
  }
}
