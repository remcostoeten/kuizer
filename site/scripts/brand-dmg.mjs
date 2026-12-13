import { join } from 'node:path'
import sharp from 'sharp'

const width = 660
const height = 400
const scale = 2
const letters = { width: 4094, height: 710, size: 20 }
const cubes = [
  [1, 396, 352, 24],
  [2, 424, 366, 17],
  [3, 440, 344, 13],
  [2, 466, 360, 10],
  [1, 490, 350, 8],
]

/**
 * @name dmgBackground
 * @description Renders the macOS install window at twice its size. The app icon
 * sits at 170,200 and the Applications folder at 490,200, both 128 wide, so
 * the artwork stays between and below them.
 *
 * @example
 * await writeFile('dmg-background.png', await dmgBackground({ source, wordmark }))
 */
export async function dmgBackground({ source, wordmark }) {
  const logoWidth = (letters.size * letters.width) / letters.height
  const logo = wordmark
    .replace(
      '<svg ',
      `<svg x="${(width - logoWidth) / 2}" y="50" width="${logoWidth}" height="${letters.size}" `,
    )
    .replace('currentColor', '#171717')
  const base = `<svg xmlns="http://www.w3.org/2000/svg" width="${width * scale}" height="${height * scale}" viewBox="0 0 ${width} ${height}">
    <defs>
      <radialGradient id="glow" gradientUnits="userSpaceOnUse" cx="330" cy="400" r="330" gradientTransform="matrix(1 0 0 .62 0 152)">
        <stop offset="0" stop-color="#ffd2ad" stop-opacity=".75"/><stop offset="1" stop-color="#ffd2ad" stop-opacity="0"/>
      </radialGradient>
      <linearGradient id="arrow" gradientUnits="userSpaceOnUse" x1="290" y1="0" x2="372" y2="0"><stop stop-color="#ffb35c"/><stop offset="1" stop-color="#f97844"/></linearGradient>
    </defs>
    <rect width="${width}" height="${height}" fill="#f7f4f1"/>
    <rect width="${width}" height="${height}" fill="url(#glow)"/>
    ${logo}
    <path d="M292 200h76m-17-17 17 17-17 17" fill="none" stroke="url(#arrow)" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>`

  async function place(name, x, y, size) {
    const side = Math.round(size * scale)
    const input = await sharp(join(source, 'mascot', name))
      .resize(side, side)
      .png()
      .toBuffer()
    return { input, left: Math.round(x * scale - side / 2), top: Math.round(y * scale - side / 2) }
  }

  const layers = [await place('hero.png', 312, 320, 150)]
  for (const [index, x, y, size] of cubes) layers.push(await place(`cube-${index}.png`, x, y, size))
  return sharp(Buffer.from(base)).composite(layers).removeAlpha().png({ compressionLevel: 9 }).toBuffer()
}
