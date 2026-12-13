import { GiB, MiB } from '@/shared/helpers/bytes'

export type Section = 'artifacts' | 'caches' | 'app-caches' | 'toolchains' | 'trash' | 'large'
export type Safety = 'safe' | 'review'
export type Category = 'dependencies' | 'build' | 'cache' | 'temp'

export type DesktopItem = {
  id: string
  section: Section
  path: string
  bytes: number
  files: number
  safety: Safety
  rule: string
  category: Category
  tool?: string
  ecosystem?: string
  group?: string
  kind?: string
  download?: boolean
  note?: string
}

export type PlainFile = {
  path: string
  bytes: number
  files: number
}

export type DuplicateGroup = {
  bytes: number
  paths: string[]
}

type Artifact = [
  path: string,
  size: number,
  category: Category,
  rule: string,
  ecosystem: string,
  files: number,
  safety?: Safety,
]

const artifactRows: Artifact[] = [
  ['editor/target', 900, 'build', 'cargo-target', 'rust', 6_214],
  ['storefront/node_modules', 620, 'dependencies', 'node-modules', 'node', 41_302],
  ['dashboard/node_modules', 310, 'dependencies', 'node-modules', 'node', 22_118],
  ['ml/.venv', 180, 'dependencies', 'python-venv', 'python', 9_840, 'review'],
  ['api/node_modules', 140, 'dependencies', 'node-modules', 'node', 11_004],
  ['storefront/dist', 80, 'build', 'js-dist', 'node', 312, 'review'],
  ['docs/node_modules', 60, 'dependencies', 'node-modules', 'node', 5_120],
  ['dashboard/.next', 44, 'build', 'next-build', 'nextjs', 1_204],
  ['landing/node_modules', 33, 'dependencies', 'node-modules', 'node', 2_870],
  ['docs/.turbo', 12, 'cache', 'turbo-cache', 'node', 88],
]

const artifacts: DesktopItem[] = artifactRows.map(
  ([path, size, category, rule, ecosystem, files, safety = 'safe']) => ({
    id: path,
    section: 'artifacts',
    path: `~/projects/${path}`,
    bytes: size * MiB,
    files,
    safety,
    rule,
    category,
    ecosystem,
  }),
)

type Cache = [path: string, size: number, tool: string, rule: string, files: number, safety?: Safety]

const cacheRows: Cache[] = [
  ['~/.npm/_cacache', 700, 'npm', 'npm', 18_220],
  ['~/.cargo/registry/cache', 520, 'cargo', 'cargo-registry-cache', 1_942],
  ['~/.cache/ms-playwright', 290, 'playwright', 'playwright', 1_130, 'review'],
  ['~/.cache/pip', 240, 'python', 'pip', 860],
  ['~/.cache/go-build', 160, 'go', 'go-build', 7_410],
]

const caches: DesktopItem[] = cacheRows.map(([path, size, tool, rule, files, safety = 'safe']) => ({
  id: rule,
  section: 'caches',
  path,
  bytes: size * MiB,
  files,
  safety,
  rule,
  category: 'cache',
  tool,
  note:
    rule === 'playwright'
      ? 'test browser binaries without user profiles; `npx playwright install` restores them'
      : undefined,
}))

type AppCache = [path: string, size: number, tool: string, group: string, rule: string, files: number]

const appCacheRows: AppCache[] = [
  ['~/.cache/google-chrome/Default/Cache', 410, 'Chrome', 'Browsers', 'chrome-cache', 3_904],
  ['~/.cache/mozilla/firefox', 120, 'Firefox', 'Browsers', 'firefox-cache', 1_480],
  ['~/.cache/thumbnails', 62, 'Desktop', 'System', 'thumbnails', 2_210],
  ['~/.cache/mesa_shader_cache', 41.1, 'Mesa', 'System', 'mesa-shader-cache', 640],
]

const appCaches: DesktopItem[] = appCacheRows.map(([path, size, tool, group, rule, files]) => ({
  id: rule,
  section: 'app-caches',
  path,
  bytes: size * MiB,
  files,
  safety: 'safe',
  rule,
  category: 'cache',
  tool,
  group,
}))

type Toolchain = [path: string, size: number, tool: string, version: string, files: number, preset?: boolean]

const toolchainRows: Toolchain[] = [
  [
    '~/.rustup/toolchains/stable-x86_64-unknown-linux-gnu',
    640,
    'rustup',
    'stable-x86_64-unknown-linux-gnu',
    18_410,
    true,
  ],
  [
    '~/.rustup/toolchains/1.85.0-x86_64-unknown-linux-gnu',
    610,
    'rustup',
    '1.85.0-x86_64-unknown-linux-gnu',
    18_102,
  ],
  ['~/.nvm/versions/node/v22.12.0', 185, 'nvm', 'v22.12.0', 5_804, true],
  ['~/.nvm/versions/node/v20.11.1', 170, 'nvm', 'v20.11.1', 5_610],
  ['~/.pyenv/versions/3.13.1', 102, 'pyenv', '3.13.1', 6_940, true],
  ['~/.pyenv/versions/3.11.9', 95, 'pyenv', '3.11.9', 6_722],
]

const toolchains: DesktopItem[] = toolchainRows.map(([path, size, tool, version, files, preset]) => ({
  id: `${tool}-${version}`,
  section: 'toolchains',
  path,
  bytes: size * MiB,
  files,
  safety: preset ? 'review' : 'safe',
  rule: version,
  category: 'dependencies',
  tool,
  note: preset ? 'default' : undefined,
}))

const trash: DesktopItem = {
  id: 'trash',
  section: 'trash',
  path: '~/.local/share/Trash',
  bytes: 300 * MiB,
  files: 12,
  safety: 'safe',
  rule: 'trash',
  category: 'temp',
}

type Large = [path: string, bytes: number, kind: string, download: boolean]

const largeRows: Large[] = [
  ['~/Downloads/ubuntu.iso', 2.9 * GiB, 'Disk image', true],
  ['~/Videos/screen-recording.mkv', 1.4 * GiB, 'Video', false],
  ['~/Downloads/dataset.zip', 0.8 * GiB, 'Archive', true],
]

const large: DesktopItem[] = largeRows.map(([path, bytes, kind, download]) => ({
  id: path,
  section: 'large',
  path,
  bytes,
  files: 1,
  safety: 'review',
  rule: download ? 'old-download' : 'large-file',
  category: 'temp',
  kind,
  download,
}))

export const desktopItems: DesktopItem[] = [
  ...artifacts,
  ...caches,
  ...appCaches,
  ...toolchains,
  trash,
  ...large,
]

export const duplicateGroups: DuplicateGroup[] = [
  { bytes: 48 * MiB, paths: ['~/Downloads/hero-final.mov', '~/projects/landing/public/hero.mov'] },
  {
    bytes: 21 * MiB,
    paths: [
      '~/Documents/invoices-2026.zip',
      '~/Downloads/invoices-2026 (1).zip',
      '~/Downloads/invoices-2026.zip',
    ],
  },
  { bytes: 9 * MiB, paths: ['~/Pictures/IMG_2041.heic', '~/Pictures/trip/IMG_2041.heic'] },
  { bytes: 4 * MiB, paths: ['~/Documents/manual.pdf', '~/projects/docs/public/manual.pdf'] },
]

export const filesCompared = 18

export const plainFiles: PlainFile[] = [
  { path: '~/projects/editor/.git', bytes: 210 * MiB, files: 3_120 },
  { path: '~/projects/editor/src', bytes: 48 * MiB, files: 1_240 },
  { path: '~/projects/storefront/.git', bytes: 148 * MiB, files: 2_410 },
  { path: '~/projects/storefront/public', bytes: 96 * MiB, files: 214 },
  { path: '~/projects/storefront/src', bytes: 36 * MiB, files: 890 },
  { path: '~/projects/dashboard/.git', bytes: 64 * MiB, files: 1_020 },
  { path: '~/projects/dashboard/src', bytes: 22 * MiB, files: 610 },
  { path: '~/projects/ml/data', bytes: 512 * MiB, files: 48 },
  { path: '~/projects/ml/notebooks', bytes: 130 * MiB, files: 36 },
  { path: '~/projects/api/src', bytes: 8 * MiB, files: 240 },
  { path: '~/projects/docs/content', bytes: 14 * MiB, files: 180 },
  { path: '~/projects/landing/src', bytes: 5 * MiB, files: 96 },
  { path: '~/Documents/taxes', bytes: 84 * MiB, files: 64 },
  { path: '~/Pictures/2026', bytes: 1.9 * GiB, files: 2_140 },
  { path: '~/Music', bytes: 820 * MiB, files: 310 },
]

export const diskBytes = 910.9 * GiB
export const diskFree = 63.1 * GiB
