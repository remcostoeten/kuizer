import type { IconName } from './icons'
import { type State, cursorOf, isGraded, isSection, safeWins, selectedItems, views } from './model'
import type { Action } from './reducer'

export type Command = {
  label: string
  group: 'General' | 'Sections' | 'Lists' | 'View'
  icon: IconName
  keys: string[]
  action: Action
  blocked?: (state: State) => string | null
}

function needsList(state: State) {
  return isSection(state.view) && !state.settingsOpen ? null : 'Available in a list'
}

function needsGrades(state: State) {
  return isGraded(state.view) && !state.settingsOpen ? null : 'Available in a list'
}

function needsItem(state: State) {
  return selectedItems(state).length > 0 || (isSection(state.view) && cursorOf(state))
    ? null
    : 'Select an item first'
}

export const commands: Command[] = [
  {
    label: 'Keyboard shortcuts',
    group: 'General',
    icon: 'help',
    keys: ['?'],
    action: { type: 'shortcuts' },
  },
  { label: 'Settings', group: 'General', icon: 'settings', keys: ['Ctrl+,'], action: { type: 'settings' } },
  { label: 'Rescan', group: 'General', icon: 'rescan', keys: [], action: { type: 'rescan' } },
  { label: 'New scan', group: 'General', icon: 'play', keys: [], action: { type: 'new-scan' } },
  ...views.map((view): Command => ({
    label: `Go to ${view.label}`,
    group: 'Sections',
    icon: view.icon,
    keys: view.key ? [`Shift+${view.key}`] : [],
    action: { type: 'go', view: view.id },
  })),
  {
    label: 'Show the space map',
    group: 'Sections',
    icon: 'overview',
    keys: ['M'],
    action: { type: 'mode', mode: 'map' },
  },
  {
    label: 'Visual mode: motions select rows',
    group: 'Lists',
    icon: 'arrow',
    keys: ['V'],
    action: { type: 'visual' },
    blocked: needsGrades,
  },
  {
    label: 'Select all, safe first',
    group: 'Lists',
    icon: 'check',
    keys: ['Ctrl+A'],
    action: { type: 'select-all' },
    blocked: needsGrades,
  },
  {
    label: 'Select none in this list',
    group: 'Lists',
    icon: 'close',
    keys: ['Ctrl+Shift+A'],
    action: { type: 'select-none' },
    blocked: needsList,
  },
  {
    label: 'Select the biggest safe wins',
    group: 'Lists',
    icon: 'check',
    keys: ['W'],
    action: { type: 'select-wins' },
    blocked: (state) => (safeWins(state).length > 0 ? null : 'No safe items to select'),
  },
  {
    label: 'Delete selected',
    group: 'Lists',
    icon: 'trash',
    keys: ['Enter', 'D'],
    action: { type: 'delete' },
    blocked: needsItem,
  },
  {
    label: 'Filter this list',
    group: 'Lists',
    icon: 'search',
    keys: ['/'],
    action: { type: 'filter-focus' },
    blocked: needsList,
  },
  {
    label: 'Collapse or expand the sidebar',
    group: 'View',
    icon: 'sidebar',
    keys: ['Ctrl+B'],
    action: { type: 'sidebar' },
  },
]

export const motions: [label: string, keys: string[]][] = [
  ['Move down', ['J', 'Down']],
  ['Move up', ['K', 'Up']],
  ['First row', ['G']],
  ['Last row', ['Shift+G']],
  ['Select or deselect the row', ['Space']],
  ['Extend the selection', ['Shift+J', 'Shift+K']],
  ['Restore the cleanup in History', ['R']],
  ['Open a folder', ['Enter', 'L']],
  ['Back to the folder above', ['Backspace', 'H']],
  ['Close, clear or leave the window', ['Esc']],
]

/**
 * @name foundCommands
 * @description The palette entries whose label contains every word of the query.
 *
 * @example
 * foundCommands('go cache').map((command) => command.label)
 */
export function foundCommands(query: string): Command[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  return commands.filter((command) => words.every((word) => command.label.toLowerCase().includes(word)))
}
