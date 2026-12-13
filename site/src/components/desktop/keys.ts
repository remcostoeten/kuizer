import { type State, cursorOf, mapTree, trailOf, views } from './model'
import type { Action } from './reducer'
import { type Direction, neighbor, squarify } from './squarify'

export type Stroke = {
  key: string
  code: string
  ctrl: boolean
  shift: boolean
  repeat: boolean
}

export type Box = { w: number; h: number }

type Answer = Action | 'leave' | null

const page = 8

const directions: Record<string, Direction> = {
  ArrowLeft: 'left',
  h: 'left',
  ArrowRight: 'right',
  l: 'right',
  ArrowUp: 'up',
  k: 'up',
  ArrowDown: 'down',
  j: 'down',
}

function confirmKey(state: State, { key, repeat }: Stroke): Answer {
  if (key === 'Escape') return { type: 'confirm-cancel' }
  if (key === 'Enter') {
    if (repeat) return null
    return state.confirm?.cancel ? { type: 'confirm-cancel' } : { type: 'confirm' }
  }
  return key === 'Tab' || key in directions ? { type: 'confirm-switch' } : null
}

function backKey(state: State): Answer {
  if (state.settingsOpen) return { type: 'settings' }
  if (state.screen === 'start') return { type: 'go', view: 'overview' }
  if (state.visual) return { type: 'visual' }
  if (state.view === 'overview' && state.mode === 'map' && state.map.length > 0) {
    return { type: 'map-back', depth: state.map.length - 1 }
  }
  if (state.filters[state.view]) return { type: 'filter', text: '' }
  if (state.view === 'explorer' && state.explorer.length > 0) {
    return { type: 'explorer-back', depth: state.explorer.length - 1 }
  }
  if (state.selection.length > 0) return { type: 'clear' }
  return state.toast && !state.toast.busy ? { type: 'toast-dismiss' } : 'leave'
}

function mapKey(state: State, { key }: Stroke, box: Box): Answer {
  const children = trailOf(mapTree(state), state.map).at(-1)?.children ?? []
  const at = Math.max(
    0,
    children.findIndex((child) => child.path === state.mapFocus),
  )
  const focused = children[at]
  if (!focused) return null
  const direction = directions[key]
  if (direction) {
    const rects = squarify(
      children.map((child) => child.bytes),
      box.w,
      box.h,
    )
    const next = children[neighbor(rects, at, direction) ?? at]
    return next ? { type: 'map-focus', path: next.path } : null
  }
  if (key === 'Enter') return { type: 'map-open', path: focused.path }
  if (key === ' ' && focused.item) return { type: 'toggle', id: focused.item.id }
  if (key === 'Backspace') return { type: 'map-back', depth: state.map.length - 1 }
  return null
}

function explorerKey(state: State, { key }: Stroke): Answer {
  const cursor = cursorOf(state)
  if (['Enter', 'ArrowRight', 'l'].includes(key) && cursor) return { type: 'explorer-open', path: cursor }
  if (['Backspace', 'ArrowLeft', 'h'].includes(key) && state.explorer.length > 0) {
    return { type: 'explorer-back', depth: state.explorer.length - 1 }
  }
  return null
}

function ctrlKey({ key, shift }: Stroke): Answer {
  switch (key.toLowerCase()) {
    case 'k':
      return { type: 'palette' }
    case ',':
      return { type: 'settings' }
    case 'b':
      return { type: 'sidebar' }
    case 'a':
      return { type: shift ? 'select-none' : 'select-all' }
    case 'd':
      return { type: 'move', by: page }
    case 'u':
      return { type: 'move', by: -page }
    default:
      return null
  }
}

function listKey({ key, shift, repeat }: Stroke): Answer {
  switch (key) {
    case 'j':
    case 'J':
    case 'ArrowDown':
      return { type: 'move', by: 1, extend: shift }
    case 'k':
    case 'K':
    case 'ArrowUp':
      return { type: 'move', by: -1, extend: shift }
    case 'g':
    case 'Home':
      return { type: 'move', by: Number.NEGATIVE_INFINITY }
    case 'G':
    case 'End':
      return { type: 'move', by: Number.POSITIVE_INFINITY }
    case 'PageDown':
      return { type: 'move', by: page }
    case 'PageUp':
      return { type: 'move', by: -page }
    case ' ':
      return { type: 'toggle-cursor' }
    case 'v':
      return { type: 'visual' }
    case 'Enter':
    case 'Delete':
    case 'd':
      return repeat ? null : { type: 'delete' }
    default:
      return null
  }
}

/**
 * @name keyAction
 * @description Turns a key press inside the window into an action, with the
 * default bindings of the desktop app. Returns `leave` when Escape has nothing
 * left to close, and null for keys the page or the browser should handle.
 *
 * @example
 * keyAction(state, { key: 'j', code: 'KeyJ', ctrl: false, shift: false, repeat: false }, box)
 */
export function keyAction(state: State, stroke: Stroke, box: Box): Answer {
  const { key, code, ctrl, shift } = stroke
  if (state.confirm) return confirmKey(state, stroke)
  if (ctrl) return ctrlKey(stroke)
  if (key === 'Escape') return backKey(state)
  if (state.screen === 'start') return key === 'Enter' ? { type: 'start-scan' } : null
  if (state.settingsOpen) return null
  const digit = shift && code.startsWith('Digit') ? code.slice(5) : null
  const view = digit ? views.find((known) => known.key === digit) : undefined
  if (view) return { type: 'go', view: view.id }
  if (key === '?') return { type: 'shortcuts' }
  if (key === '/') return state.view === 'overview' ? null : { type: 'filter-focus' }
  if (key === 'w') return { type: 'select-wins' }
  if (key === 'm') {
    const shown = state.view === 'overview' && state.mode === 'map'
    return { type: 'mode', mode: shown ? 'summary' : 'map' }
  }
  if (state.view === 'overview') {
    const answer = state.mode === 'map' ? mapKey(state, stroke, box) : null
    if (answer) return answer
    return ['Enter', 'Delete', 'd'].includes(key) && !stroke.repeat && state.selection.length > 0
      ? { type: 'delete' }
      : null
  }
  if (state.view === 'history' && key === 'r') {
    const run = cursorOf(state)
    return run ? { type: 'restore', run: Number(run) } : null
  }
  const explorer = state.view === 'explorer' ? explorerKey(state, stroke) : null
  return explorer ?? listKey(stroke)
}
