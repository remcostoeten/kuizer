import type { Category, Safety } from '@/content/desktop'
import { formatBytes } from '@/shared/helpers/bytes'
import {
  type OverviewMode,
  type ScanOption,
  type Settings,
  type State,
  type View,
  allItems,
  cursorOf,
  explorerRows,
  goesToTrash,
  initialState,
  isSection,
  listedItems,
  mapTree,
  plural,
  restorable,
  rowIds,
  safeWins,
  scanSteps,
  selectedItems,
  sum,
  trailOf,
} from './model'

export type TourStop = 'overview' | 'artifacts' | 'map' | 'caches' | 'duplicates'

export type Action =
  | { type: 'go'; view: View }
  | { type: 'mode'; mode: OverviewMode }
  | { type: 'tour'; stop: TourStop }
  | { type: 'move'; by: number; extend?: boolean }
  | { type: 'cursor'; id: string }
  | { type: 'toggle'; id: string }
  | { type: 'range'; id: string }
  | { type: 'toggle-cursor' }
  | { type: 'visual' }
  | { type: 'select-all' }
  | { type: 'select-safe' }
  | { type: 'select-wins' }
  | { type: 'select-none' }
  | { type: 'clear' }
  | { type: 'filter'; text: string }
  | { type: 'filter-focus' }
  | { type: 'filter-leave'; keep: boolean }
  | { type: 'safety'; safety: Safety | null }
  | { type: 'category'; category: Category }
  | { type: 'kind'; kind: string | null }
  | { type: 'delete' }
  | { type: 'delete-project'; project: string }
  | { type: 'confirm' }
  | { type: 'confirm-switch' }
  | { type: 'confirm-cancel' }
  | { type: 'cleaned' }
  | { type: 'left'; at: number }
  | { type: 'restore'; run: number }
  | { type: 'toast-dismiss' }
  | { type: 'palette' }
  | { type: 'shortcuts' }
  | { type: 'overlay-close' }
  | { type: 'query'; text: string }
  | { type: 'active'; index: number }
  | { type: 'explorer-open'; path: string }
  | { type: 'explorer-back'; depth: number }
  | { type: 'map-open'; path: string }
  | { type: 'map-back'; depth: number }
  | { type: 'map-focus'; path: string }
  | { type: 'sidebar' }
  | { type: 'settings' }
  | { type: 'setting'; patch: Partial<Settings> }
  | { type: 'new-scan' }
  | { type: 'option'; option: ScanOption }
  | { type: 'start-scan' }
  | { type: 'rescan' }
  | { type: 'scan-step' }

function opened(state: State, view: View): State {
  return {
    ...state,
    screen: 'report',
    view,
    settingsOpen: false,
    filtering: false,
    visual: null,
    overlay: null,
    confirm: null,
  }
}

function union(left: string[], right: string[]) {
  return [...new Set([...left, ...right])]
}

function between(ids: string[], from: string, to: string) {
  const ends = [ids.indexOf(from), ids.indexOf(to)].toSorted((a, b) => a - b)
  return ids.slice(ends[0], (ends[1] ?? 0) + 1)
}

function canSelect(state: State) {
  return isSection(state.view) && state.cleaning === null
}

function moved(state: State, by: number, extend: boolean): State {
  const ids = rowIds(state)
  const from = cursorOf(state)
  if (!from) return state
  const at = Math.min(ids.length - 1, Math.max(0, ids.indexOf(from) + by))
  const to = ids[at] ?? from
  const next = { ...state, cursors: { ...state.cursors, [state.view]: to } }
  if (!canSelect(state) || state.view === 'large') return next
  if (state.visual) return { ...next, selection: union(state.selection, between(ids, state.visual, to)) }
  if (extend) return { ...next, selection: union(state.selection, [from, to]) }
  return next
}

function toggled(state: State, id: string): State {
  if (state.cleaning) return state
  const selection = state.selection.includes(id)
    ? state.selection.filter((known) => known !== id)
    : [...state.selection, id]
  return { ...state, selection }
}

function startCleaning(state: State, ids: string[]): State {
  const items = allItems(state).filter((item) => ids.includes(item.id))
  if (items.length === 0 || state.cleaning) return state
  return {
    ...state,
    visual: null,
    confirm: null,
    cleaning: { ids: items.map((item) => item.id), phase: 'deleting' },
    toast: { text: `Deleting ${plural(items.length, 'item')}`, busy: true },
  }
}

function needsConfirm(state: State, ids: string[]) {
  return allItems(state).some(
    (item) => ids.includes(item.id) && (item.section === 'trash' || item.section === 'large'),
  )
}

function removal(state: State, at: number): State {
  const ids = state.cleaning?.ids ?? []
  const items = allItems(state).filter((item) => ids.includes(item.id))
  const mode = state.settings.deleteMode
  const trashed = items.filter((item) => goesToTrash(item, mode))
  const gone = items.filter((item) => !goesToTrash(item, mode))
  const removed = { ...state.removed }
  if (ids.includes('trash')) {
    for (const [id, status] of Object.entries(removed)) if (status === 'trashed') removed[id] = 'gone'
  }
  for (const item of trashed) removed[item.id] = 'trashed'
  for (const item of gone) removed[item.id] = 'gone'
  const movedText = `${plural(trashed.length, 'item')} moved to the trash, ${formatBytes(sum(trashed))}`
  const goneText = `${plural(gone.length, 'item')} deleted, ${formatBytes(sum(gone))} freed`
  const text = [trashed.length > 0 && movedText, gone.length > 0 && goneText].filter(Boolean).join('. ')
  return {
    ...state,
    removed,
    cleaning: null,
    selection: state.selection.filter((id) => !ids.includes(id)),
    toast: { text, busy: false },
    runs: [
      {
        id: state.runs.length + 1,
        at,
        ids,
        bytes: sum(items),
        mode: gone.length === 0 ? 'trash' : 'permanent',
      },
      ...state.runs,
    ],
  }
}

function tour(state: State, stop: TourStop): State {
  if (stop === 'overview') return { ...opened(state, 'overview'), mode: 'summary' }
  if (stop !== 'map') return opened(state, stop)
  const projects = mapTree(state).children.find((child) => child.path === '~/projects')
  return { ...opened(state, 'overview'), mode: 'map', map: projects ? [projects.path] : [], mapFocus: null }
}

/**
 * @name reduce
 * @description Applies one action to the copy of the desktop app on the landing
 * page. Deleting runs in three steps, deleting, leaving and gone, so each row
 * can animate out before the totals change.
 *
 * @example
 * const next = reduce(state, { type: 'go', view: 'caches' })
 */
export function reduce(state: State, action: Action): State {
  switch (action.type) {
    case 'go':
      return opened(state, action.view)
    case 'mode':
      return { ...opened(state, 'overview'), mode: action.mode }
    case 'tour':
      return tour(state, action.stop)
    case 'move':
      return moved(state, action.by, action.extend ?? false)
    case 'cursor':
      return { ...state, cursors: { ...state.cursors, [state.view]: action.id } }
    case 'toggle':
      return toggled(state, action.id)
    case 'range': {
      const from = cursorOf(state)
      if (!from || !canSelect(state) || state.view === 'large') return toggled(state, action.id)
      const span = between(rowIds(state), from, action.id)
      return {
        ...state,
        selection: union(state.selection, span),
        cursors: { ...state.cursors, [state.view]: action.id },
      }
    }
    case 'toggle-cursor': {
      const id = cursorOf(state)
      return id && canSelect(state) ? toggled(state, id) : state
    }
    case 'visual': {
      const id = cursorOf(state)
      if (!id || !canSelect(state) || state.view === 'large') return state
      if (state.visual) return { ...state, visual: null }
      return { ...state, visual: id, selection: union(state.selection, [id]) }
    }
    case 'select-all':
    case 'select-safe': {
      if (!canSelect(state) || !isSection(state.view) || state.view === 'large') return state
      const listed = listedItems(state, state.view)
      const safe = listed.filter((item) => item.safety === 'safe')
      const hasAllSafe = safe.every((item) => state.selection.includes(item.id))
      const picked = action.type === 'select-all' && hasAllSafe ? listed : safe
      return {
        ...state,
        selection: union(
          state.selection,
          picked.map((item) => item.id),
        ),
      }
    }
    case 'select-none': {
      const ids = rowIds(state)
      return { ...state, visual: null, selection: state.selection.filter((id) => !ids.includes(id)) }
    }
    case 'select-wins': {
      const wins = safeWins(state)
      const first = wins[0]
      if (!first || state.cleaning) return state
      const list = { ...opened(state, first.section), safety: null, hiddenCategories: [] }
      return { ...list, selection: wins.map((item) => item.id) }
    }
    case 'clear':
      return { ...state, selection: [], visual: null, confirm: null }
    case 'filter':
      return { ...state, filters: { ...state.filters, [state.view]: action.text } }
    case 'filter-focus':
      return ['overview', 'history'].includes(state.view) || state.settingsOpen
        ? state
        : { ...state, filtering: true }
    case 'filter-leave':
      return {
        ...state,
        filtering: false,
        filters: action.keep ? state.filters : { ...state.filters, [state.view]: '' },
      }
    case 'safety':
      return { ...state, safety: action.safety }
    case 'category': {
      const hidden = state.hiddenCategories
      return {
        ...state,
        hiddenCategories: hidden.includes(action.category)
          ? hidden.filter((known) => known !== action.category)
          : [...hidden, action.category],
      }
    }
    case 'kind':
      return { ...state, kind: action.kind }
    case 'delete': {
      if (state.cleaning || state.confirm) return state
      const cursor = cursorOf(state)
      const picked = selectedItems(state).map((item) => item.id)
      const ids = picked.length > 0 ? picked : cursor && isSection(state.view) ? [cursor] : []
      if (ids.length === 0) return state
      if (needsConfirm(state, ids)) return { ...state, visual: null, confirm: { ids, cancel: false } }
      return startCleaning(state, ids)
    }
    case 'delete-project': {
      const ids = allItems(state)
        .filter((item) => item.path.startsWith(`${action.project}/`) && item.safety === 'safe')
        .map((item) => item.id)
      return startCleaning(state, ids)
    }
    case 'confirm':
      return state.confirm ? startCleaning(state, state.confirm.ids) : state
    case 'confirm-switch':
      return state.confirm
        ? { ...state, confirm: { ...state.confirm, cancel: !state.confirm.cancel } }
        : state
    case 'confirm-cancel':
      return { ...state, confirm: null }
    case 'cleaned':
      return state.cleaning ? { ...state, cleaning: { ...state.cleaning, phase: 'leaving' } } : state
    case 'left':
      return state.cleaning ? removal(state, action.at) : state
    case 'restore': {
      const run = state.runs.find(({ id }) => id === action.run)
      const ids = run ? restorable(state, run) : []
      if (ids.length === 0) return state
      const removed = Object.fromEntries(Object.entries(state.removed).filter(([id]) => !ids.includes(id)))
      return {
        ...state,
        removed,
        toast: { text: `${plural(ids.length, 'item')} restored`, busy: false },
      }
    }
    case 'toast-dismiss':
      return { ...state, toast: null }
    case 'palette':
      return {
        ...state,
        overlay: state.overlay === 'palette' ? null : 'palette',
        query: '',
        active: 0,
        filtering: false,
      }
    case 'shortcuts':
      return { ...state, overlay: state.overlay === 'shortcuts' ? null : 'shortcuts', filtering: false }
    case 'overlay-close':
      return { ...state, overlay: null }
    case 'query':
      return { ...state, query: action.text, active: 0 }
    case 'active':
      return { ...state, active: action.index }
    case 'explorer-open': {
      const node = explorerRows(state).find((row) => row.path === action.path)
      if (!node || node.children.length === 0) {
        return { ...state, cursors: { ...state.cursors, explorer: action.path } }
      }
      return {
        ...state,
        explorer: [...state.explorer, action.path],
        filters: { ...state.filters, explorer: '' },
      }
    }
    case 'explorer-back':
      return {
        ...state,
        explorer: state.explorer.slice(0, Math.max(0, action.depth)),
        cursors: { ...state.cursors, explorer: state.explorer[Math.max(0, action.depth)] },
      }
    case 'map-open': {
      const level = trailOf(mapTree(state), state.map).at(-1)
      const node = level?.children.find((child) => child.path === action.path)
      if (!node || node.children.length === 0) return { ...state, mapFocus: action.path }
      return { ...state, map: [...state.map, action.path], mapFocus: null }
    }
    case 'map-back':
      return {
        ...state,
        map: state.map.slice(0, Math.max(0, action.depth)),
        mapFocus: state.map[Math.max(0, action.depth)] ?? null,
      }
    case 'map-focus':
      return { ...state, mapFocus: action.path }
    case 'sidebar':
      return { ...state, collapsed: !state.collapsed }
    case 'settings':
      return {
        ...state,
        settingsOpen: !state.settingsOpen,
        screen: 'report',
        overlay: null,
        filtering: false,
        confirm: null,
      }
    case 'setting':
      return { ...state, settings: { ...state.settings, ...action.patch } }
    case 'new-scan':
      return { ...opened(state, 'overview'), screen: 'start' }
    case 'option':
      return { ...state, options: { ...state.options, [action.option]: !state.options[action.option] } }
    case 'start-scan':
      return {
        ...initialState,
        collapsed: state.collapsed,
        settings: state.settings,
        options: state.options,
        scan: { fresh: true, step: 0 },
      }
    case 'rescan':
      return state.scan || state.cleaning ? state : { ...state, scan: { fresh: false, step: 0 } }
    case 'scan-step': {
      if (!state.scan) return state
      const step = state.scan.step + 1
      return { ...state, scan: step >= scanSteps ? null : { ...state.scan, step } }
    }
  }
}
