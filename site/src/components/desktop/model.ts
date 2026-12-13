import {
  type Category,
  type DesktopItem,
  type Safety,
  type Section,
  desktopItems,
  diskBytes,
  diskFree,
  duplicateGroups,
  plainFiles,
} from '@/content/desktop'
import { GiB, formatBytes } from '@/shared/helpers/bytes'
import type { IconName } from './icons'

export type View =
  | 'overview'
  | 'explorer'
  | 'app-caches'
  | 'trash'
  | 'system'
  | 'large'
  | 'artifacts'
  | 'caches'
  | 'toolchains'
  | 'docker'
  | 'repos'
  | 'duplicates'
  | 'history'
  | 'issues'

export type OverviewMode = 'summary' | 'projects' | 'map'
export type Accent = 'orange' | 'purple' | 'blue' | 'teal' | 'pink'
export type Density = 'comfortable' | 'compact'
export type WindowTheme = 'dark' | 'light'
export type DeleteMode = 'permanent' | 'trash'
export type ScanOption = 'large' | 'explorer' | 'duplicates' | 'caches' | 'trash' | 'toolchains'

export type Settings = {
  theme: WindowTheme | null
  accent: Accent
  density: Density
  deleteMode: DeleteMode
}

export type Run = {
  id: number
  at: number
  ids: string[]
  bytes: number
  mode: DeleteMode
}

export type Toast = {
  text: string
  busy: boolean
}

export type State = {
  screen: 'report' | 'start'
  view: View
  settingsOpen: boolean
  mode: OverviewMode
  collapsed: boolean
  selection: string[]
  cursors: Partial<Record<View, string>>
  filters: Partial<Record<View, string>>
  filtering: boolean
  safety: Safety | null
  hiddenCategories: Category[]
  kind: string | null
  visual: string | null
  removed: Record<string, 'trashed' | 'gone'>
  cleaning: { ids: string[]; phase: 'deleting' | 'leaving' } | null
  confirm: { ids: string[]; cancel: boolean } | null
  runs: Run[]
  toast: Toast | null
  overlay: 'palette' | 'shortcuts' | null
  query: string
  active: number
  explorer: string[]
  map: string[]
  mapFocus: string | null
  settings: Settings
  options: Record<ScanOption, boolean>
  scan: { fresh: boolean; step: number } | null
}

export type ViewInfo = {
  id: View
  label: string
  icon: IconName
  heading?: string
  reach?: 'your home folder' | 'this computer'
  noun: [one: string, many: string]
  empty: string
  key?: string
}

export const views: ViewInfo[] = [
  { id: 'overview', label: 'Overview', icon: 'overview', noun: ['item', 'items'], empty: '', key: '1' },
  {
    id: 'explorer',
    label: 'Disk explorer',
    icon: 'folder',
    heading: 'Clean up',
    reach: 'your home folder',
    noun: ['entry', 'entries'],
    empty: 'No entries match this filter',
    key: '2',
  },
  {
    id: 'app-caches',
    label: 'App caches',
    icon: 'app-caches',
    reach: 'this computer',
    noun: ['cache', 'caches'],
    empty: 'No app or browser caches found',
    key: '3',
  },
  {
    id: 'trash',
    label: 'Trash',
    icon: 'trash',
    reach: 'this computer',
    noun: ['folder', 'folders'],
    empty: 'The trash is empty',
    key: '4',
  },
  {
    id: 'system',
    label: 'System',
    icon: 'system',
    reach: 'this computer',
    noun: ['cache', 'caches'],
    empty: 'No system package caches found',
    key: '5',
  },
  {
    id: 'large',
    label: 'Large files',
    icon: 'large',
    reach: 'your home folder',
    noun: ['file', 'files'],
    empty: 'No large files or old downloads found',
    key: '6',
  },
  {
    id: 'artifacts',
    label: 'Project artifacts',
    icon: 'artifacts',
    heading: 'Developer',
    reach: 'your home folder',
    noun: ['item', 'items'],
    empty: 'No project artifacts found',
    key: '7',
  },
  {
    id: 'caches',
    label: 'Developer caches',
    icon: 'caches',
    reach: 'this computer',
    noun: ['cache', 'caches'],
    empty: 'No developer caches found',
    key: '8',
  },
  {
    id: 'toolchains',
    label: 'Toolchains',
    icon: 'toolchains',
    reach: 'this computer',
    noun: ['version', 'versions'],
    empty: 'No installed toolchain versions found',
    key: '9',
  },
  {
    id: 'docker',
    label: 'Docker',
    icon: 'docker',
    reach: 'this computer',
    noun: ['object', 'objects'],
    empty: 'Nothing to free in Docker or Podman',
  },
  {
    id: 'repos',
    label: 'Git repositories',
    icon: 'repos',
    reach: 'your home folder',
    noun: ['repository', 'repositories'],
    empty: 'No git repositories to clean up',
  },
  {
    id: 'duplicates',
    label: 'Duplicates',
    icon: 'duplicates',
    heading: 'Files',
    reach: 'your home folder',
    noun: ['file', 'files'],
    empty: 'No duplicate files found',
  },
  {
    id: 'history',
    label: 'History',
    icon: 'history',
    heading: 'Activity',
    noun: ['cleanup', 'cleanups'],
    empty: 'Cleanups show up here once you delete something',
  },
  {
    id: 'issues',
    label: 'Issues',
    icon: 'issues',
    noun: ['issue', 'issues'],
    empty: 'No issues in this scan',
  },
]

const sections: Section[] = ['artifacts', 'caches', 'app-caches', 'toolchains', 'trash', 'large']
const graded: View[] = ['artifacts', 'caches', 'app-caches', 'toolchains', 'system', 'docker']
const itemsById = new Map(desktopItems.map((item) => [item.id, item]))
const trashId = 'trash'
export const scanSteps = 10
export const categories: Category[] = ['dependencies', 'build', 'cache', 'temp']

export const initialState: State = {
  screen: 'report',
  view: 'overview',
  settingsOpen: false,
  mode: 'summary',
  collapsed: false,
  selection: [],
  cursors: {},
  filters: {},
  filtering: false,
  safety: null,
  hiddenCategories: [],
  kind: null,
  visual: null,
  removed: {},
  cleaning: null,
  confirm: null,
  runs: [],
  toast: null,
  overlay: null,
  query: '',
  active: 0,
  explorer: [],
  map: [],
  mapFocus: null,
  settings: { theme: null, accent: 'orange', density: 'comfortable', deleteMode: 'permanent' },
  options: { large: true, explorer: true, duplicates: true, caches: true, trash: true, toolchains: true },
  scan: null,
}

export function plural(count: number, one: string, many = `${one}s`) {
  return `${count} ${count === 1 ? one : many}`
}

export function viewInfo(view: View): ViewInfo {
  const info = views.find(({ id }) => id === view)
  if (!info) throw new Error(`Unknown view ${view}`)
  return info
}

export function isSection(view: View): view is Section {
  return (sections as View[]).includes(view)
}

export function isGraded(view: View) {
  return graded.includes(view)
}

export function sum(items: { bytes: number }[]) {
  return items.reduce((total, item) => total + item.bytes, 0)
}

function scanned(state: State, section: Section) {
  if (section === 'large') return state.options.large
  if (section === 'trash') return state.options.trash
  if (section === 'toolchains') return state.options.toolchains
  if (section === 'caches' || section === 'app-caches') return state.options.caches
  return true
}

function trashItem(state: State): DesktopItem | null {
  const base = itemsById.get(trashId)
  if (!base) return null
  const kept = state.removed[trashId] === 'gone' ? null : base
  const moved = desktopItems.filter((item) => state.removed[item.id] === 'trashed')
  const bytes = (kept?.bytes ?? 0) + sum(moved)
  return bytes > 0 ? { ...base, bytes, files: (kept?.files ?? 0) + moved.length } : null
}

/**
 * @name sectionItems
 * @description What a section lists right now, largest first: everything the
 * scan found there that has not been removed since. The trash grows with the
 * items that were moved into it.
 *
 * @example
 * sectionItems(state, 'artifacts')
 */
export function sectionItems(state: State, section: Section): DesktopItem[] {
  if (!scanned(state, section)) return []
  if (section === 'trash') {
    const item = trashItem(state)
    return item ? [item] : []
  }
  const items = desktopItems.filter((item) => item.section === section && !state.removed[item.id])
  const found = state.scan?.fresh
    ? items.slice(0, Math.floor((items.length * state.scan.step) / scanSteps))
    : items
  return found.toSorted((a, b) => b.bytes - a.bytes)
}

export function allItems(state: State) {
  return sections.flatMap((section) => sectionItems(state, section))
}

export function selectedItems(state: State) {
  return allItems(state).filter((item) => state.selection.includes(item.id))
}

function matches(state: State, view: View, path: string) {
  return path.toLowerCase().includes((state.filters[view] ?? '').toLowerCase())
}

/**
 * @name listedItems
 * @description The rows of a section after its filter text, safety grade,
 * category chips and file kind are applied.
 *
 * @example
 * listedItems(state, 'caches')
 */
export function listedItems(state: State, section: Section): DesktopItem[] {
  return sectionItems(state, section).filter((item) => {
    if (!matches(state, section, item.path)) return false
    if (isGraded(section) && state.safety && item.safety !== state.safety) return false
    if (section === 'artifacts' && state.hiddenCategories.includes(item.category)) return false
    if (section === 'large' && state.kind) {
      return state.kind === 'Downloads' ? Boolean(item.download) : item.kind === state.kind
    }
    return true
  })
}

export function listedDuplicates(state: State) {
  if (!state.options.duplicates || state.scan?.fresh) return []
  return duplicateGroups
    .map((group) => ({
      ...group,
      shown: group.paths.filter((path) => matches(state, 'duplicates', path)),
    }))
    .filter((group) => group.shown.length > 0)
}

export function duplicateBytes(state: State) {
  if (!state.options.duplicates || state.scan?.fresh) return 0
  return duplicateGroups.reduce((total, group) => total + group.bytes * (group.paths.length - 1), 0)
}

export function viewBytes(state: State, view: View): number {
  if (view === 'duplicates') return duplicateBytes(state)
  return isSection(view) ? sum(sectionItems(state, view)) : 0
}

export function viewFigure(state: State, view: View): string | null {
  const bytes = viewBytes(state, view)
  if (bytes > 0) return formatBytes(bytes)
  if (view === 'history' && state.runs.length > 0) return String(state.runs.length)
  return null
}

export function reclaim(state: State) {
  const items = allItems(state).filter((item) => item.section !== 'large')
  const safe = sum(items.filter((item) => item.safety === 'safe'))
  const review = sum(items.filter((item) => item.safety === 'review' && item.section !== 'toolchains'))
  return { safe, review: review + duplicateBytes(state) }
}

export function disk(state: State) {
  const gone = desktopItems.filter((item) => state.removed[item.id] === 'gone')
  const free = diskFree + sum(gone)
  return { total: diskBytes, free, used: diskBytes - free }
}

const winSections: Section[] = ['trash', 'caches', 'app-caches', 'artifacts']

/**
 * @name safeWins
 * @description The ten largest safe items, from the same sections the desktop
 * app counts: the trash, every cache and project artifacts.
 *
 * @example
 * safeWins(state).slice(0, 5)
 */
export function safeWins(state: State): DesktopItem[] {
  return winSections
    .flatMap((section) => sectionItems(state, section))
    .filter((item) => item.safety === 'safe')
    .toSorted((a, b) => b.bytes - a.bytes)
    .slice(0, 10)
}

export type TreeNode = {
  name: string
  path: string
  bytes: number
  files: number
  folders: number
  item: DesktopItem | null
  items: number
  children: TreeNode[]
}

type Leaf = { path: string; bytes: number; files: number; item: DesktopItem | null }

function emptyNode(name: string, path: string): TreeNode {
  return { name, path, bytes: 0, files: 0, folders: 0, item: null, items: 0, children: [] }
}

function settle(node: TreeNode, collapse: boolean): TreeNode {
  const children = node.children.map((child) => settle(child, collapse)).toSorted((a, b) => b.bytes - a.bytes)
  const settled = {
    ...node,
    children,
    folders: children.reduce((total, child) => total + child.folders + (isFolder(child) ? 1 : 0), 0),
  }
  const only = children[0]
  if (!collapse || children.length !== 1 || !only || node.name === '~') return settled
  return { ...only, name: `${node.name}/${only.name}` }
}

export function isFolder(node: TreeNode) {
  return node.children.length > 0 || node.files > 1
}

function buildTree(leaves: Leaf[], collapse: boolean): TreeNode {
  const root = emptyNode('~', '~')
  for (const leaf of leaves) {
    let node = root
    for (const name of leaf.path.split('/').slice(1)) {
      node.bytes += leaf.bytes
      node.files += leaf.files
      node.items += leaf.item ? 1 : 0
      let child = node.children.find((known) => known.name === name)
      if (!child) {
        child = emptyNode(name, `${node.path}/${name}`)
        node.children.push(child)
      }
      node = child
    }
    node.bytes += leaf.bytes
    node.files += leaf.files
    node.items += leaf.item ? 1 : 0
    node.item = leaf.item
  }
  return settle(root, collapse)
}

function leafOf(item: DesktopItem): Leaf {
  return { path: item.path, bytes: item.bytes, files: item.files, item }
}

/**
 * @name explorerTree
 * @description The whole home folder as the disk explorer shows it: every item
 * still on disk plus the files that no section lists.
 *
 * @example
 * explorerTree(state).bytes
 */
export function explorerTree(state: State): TreeNode {
  const everything = { ...state, options: initialState.options }
  const plain = [
    ...plainFiles,
    ...duplicateGroups.flatMap((group) =>
      group.paths.map((path) => ({ path, bytes: group.bytes, files: 1 })),
    ),
  ].map((file) => ({ ...file, item: null }))
  return buildTree([...allItems(everything).map(leafOf), ...plain], false)
}

/**
 * @name mapTree
 * @description The project artifacts and developer caches as a tree for the
 * space map. Folders with one child are joined into one tile.
 *
 * @example
 * mapTree(state).children[0]?.name
 */
export function mapTree(state: State): TreeNode {
  const items = [...sectionItems(state, 'artifacts'), ...sectionItems(state, 'caches')]
  return buildTree(items.map(leafOf), true)
}

/**
 * @name trailOf
 * @description The nodes from the root down to the opened folder. Stops early
 * when a folder on the way no longer exists, for example after a delete.
 *
 * @example
 * trailOf(explorerTree(state), state.explorer).at(-1)
 */
export function trailOf(tree: TreeNode, path: string[]): TreeNode[] {
  const trail = [tree]
  for (const name of path) {
    const next = trail.at(-1)?.children.find((child) => child.path === name)
    if (!next || next.children.length === 0) break
    trail.push(next)
  }
  return trail
}

export function explorerRows(state: State): TreeNode[] {
  if (!state.options.explorer || state.scan?.fresh) return []
  const level = trailOf(explorerTree(state), state.explorer).at(-1)
  return (level?.children ?? []).filter((child) => matches(state, 'explorer', child.name))
}

/**
 * @name rowIds
 * @description The ids of the rows the keyboard moves over in the open view,
 * in the order they are shown.
 *
 * @example
 * const last = rowIds(state).at(-1)
 */
export function rowIds(state: State): string[] {
  const { view } = state
  if (isSection(view)) return listedItems(state, view).map((item) => item.id)
  if (view === 'duplicates') return listedDuplicates(state).flatMap((group) => group.shown)
  if (view === 'explorer') return explorerRows(state).map((node) => node.path)
  if (view === 'history') return state.runs.map((run) => String(run.id))
  return []
}

export function cursorOf(state: State): string | null {
  const ids = rowIds(state)
  const cursor = state.cursors[state.view]
  return cursor && ids.includes(cursor) ? cursor : (ids[0] ?? null)
}

export function goesToTrash(item: DesktopItem, mode: DeleteMode) {
  if (item.section === 'large') return true
  return mode === 'trash' && item.section !== 'toolchains' && item.section !== 'trash'
}

export function restorable(state: State, run: Run) {
  return run.ids.filter((id) => state.removed[id] === 'trashed')
}

export type Bucket = { label: string; bytes: number; count: number }

const sizeLimits: [label: string, limit: number][] = [
  ['< 1 MB', 1e6],
  ['< 10 MB', 1e7],
  ['< 100 MB', 1e8],
  ['< 1 GB', 1e9],
  ['< 10 GB', 1e10],
  ['10 GB +', Number.POSITIVE_INFINITY],
]

export function sizeBuckets(items: DesktopItem[]): Bucket[] {
  return sizeLimits.map(([label, limit], index) => {
    const floor = sizeLimits[index - 1]?.[1] ?? 0
    const inside = items.filter((item) => item.bytes >= floor && item.bytes < limit)
    return { label, bytes: sum(inside), count: inside.length }
  })
}

export function groupBytes(items: DesktopItem[], key: (item: DesktopItem) => string): Bucket[] {
  const groups = new Map<string, Bucket>()
  for (const item of items) {
    const label = key(item)
    const bucket = groups.get(label) ?? { label, bytes: 0, count: 0 }
    groups.set(label, { label, bytes: bucket.bytes + item.bytes, count: bucket.count + 1 })
  }
  return [...groups.values()].toSorted((a, b) => b.bytes - a.bytes)
}

export function projectOf(path: string) {
  return path.split('/').slice(0, 3).join('/')
}

export function diskTicks(total: number) {
  const size = total / GiB
  return Array.from({ length: 9 }, (_, index) => ({ at: (index * 100) / size, label: String(index * 100) }))
}

export function splitBytes(bytes: number): [value: string, unit: string] {
  const [value = '0', unit = 'B'] = formatBytes(bytes).split(' ')
  return [value, unit]
}
