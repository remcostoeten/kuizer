import { describe, expect, test } from 'bun:test'
import { type Stroke, keyAction } from '@/components/desktop/keys'
import {
  type State,
  cursorOf,
  disk,
  initialState,
  mapTree,
  reclaim,
  restorable,
  rowIds,
  safeWins,
  sectionItems,
  sum,
  trailOf,
  viewFigure,
} from '@/components/desktop/model'
import { type Action, reduce } from '@/components/desktop/reducer'
import { squarify } from '@/components/desktop/squarify'
import { formatBytes } from '@/shared/helpers/bytes'

function run(actions: Action[], from: State = initialState) {
  return actions.reduce(reduce, from)
}

const finish: Action[] = [{ type: 'cleaned' }, { type: 'left', at: 0 }]
const box = { w: 900, h: 500 }

function press(state: State, key: string, extra: Partial<Stroke> = {}) {
  return keyAction(state, { key, code: '', ctrl: false, shift: false, repeat: false, ...extra }, box)
}

describe('desktop window', () => {
  test('shows the same totals as the app does for the sample home folder', () => {
    const { safe, review } = reclaim(initialState)
    expect(formatBytes(safe + review)).toBe('6.1 GiB')
    expect(formatBytes(safe)).toBe('5.4 GiB')
    expect(formatBytes(sum(safeWins(initialState)))).toBe('4.2 GiB')
    expect(viewFigure(initialState, 'app-caches')).toBe('633.1 MiB')
    expect(viewFigure(initialState, 'duplicates')).toBe('103.0 MiB')
  })

  test('a delete frees the space, clears the selection and lands in history', () => {
    const before = disk(initialState).free
    const state = run([
      { type: 'go', view: 'artifacts' },
      { type: 'toggle', id: 'editor/target' },
      { type: 'delete' },
      ...finish,
    ])
    expect(sectionItems(state, 'artifacts').map((item) => item.id)).not.toContain('editor/target')
    expect(disk(state).free).toBeGreaterThan(before)
    expect(state.selection).toEqual([])
    expect(state.runs).toHaveLength(1)
    expect(state.toast?.text).toBe('1 item deleted, 900.0 MiB freed')
  })

  test('large files ask first, go to the trash and can be restored', () => {
    const asked = run([{ type: 'go', view: 'large' }, { type: 'delete' }])
    expect(asked.confirm?.ids).toHaveLength(1)
    expect(asked.cleaning).toBeNull()
    const moved = run([{ type: 'confirm' }, ...finish], asked)
    expect(disk(moved).free).toBe(disk(initialState).free)
    expect(sum(sectionItems(moved, 'trash'))).toBeGreaterThan(sum(sectionItems(initialState, 'trash')))
    const back = reduce(moved, { type: 'restore', run: 1 })
    expect(sectionItems(back, 'large')).toHaveLength(3)
  })

  test('emptying the trash ends restoring', () => {
    const state = run([
      { type: 'setting', patch: { deleteMode: 'trash' } },
      { type: 'go', view: 'caches' },
      { type: 'delete' },
      ...finish,
      { type: 'go', view: 'trash' },
      { type: 'delete' },
      { type: 'confirm' },
      ...finish,
    ])
    expect(sectionItems(state, 'trash')).toEqual([])
    expect(state.runs.flatMap((entry) => restorable(state, entry))).toEqual([])
  })

  test('select all takes safe items first, review items the second time', () => {
    const list = reduce(initialState, { type: 'go', view: 'artifacts' })
    const once = reduce(list, { type: 'select-all' })
    const twice = reduce(once, { type: 'select-all' })
    expect(once.selection).toHaveLength(8)
    expect(twice.selection).toHaveLength(10)
  })

  test('visual mode selects every row the cursor passes', () => {
    const state = run([{ type: 'go', view: 'artifacts' }, { type: 'visual' }, { type: 'move', by: 2 }])
    expect(state.selection).toEqual(rowIds(state).slice(0, 3))
    expect(cursorOf(state)).toBe(rowIds(state)[2] ?? '')
  })

  test('escape backs out one level at a time, then leaves the window', () => {
    let state = run([
      { type: 'go', view: 'artifacts' },
      { type: 'toggle', id: 'api/node_modules' },
      { type: 'filter', text: 'api' },
    ])
    const steps: string[] = []
    for (let step = 0; step < 3; step += 1) {
      const answer = press(state, 'Escape')
      if (answer === 'leave' || answer === null) {
        steps.push(String(answer))
        break
      }
      steps.push(answer.type)
      state = reduce(state, answer)
    }
    expect(steps).toEqual(['filter', 'clear', 'leave'])
  })

  test('a held key never deletes and reload stays with the browser', () => {
    const state = reduce(initialState, { type: 'go', view: 'artifacts' })
    expect(press(state, 'Enter', { repeat: true })).toBeNull()
    expect(press(state, 'r', { ctrl: true })).toBeNull()
  })

  test('the space map drops a folder once everything in it is gone', () => {
    const opened = run([{ type: 'tour', stop: 'map' }])
    expect(trailOf(mapTree(opened), opened.map).at(-1)?.name).toBe('projects')
    const emptied = run([{ type: 'delete-project', project: '~/projects/editor' }, ...finish], opened)
    const names = trailOf(mapTree(emptied), emptied.map)
      .at(-1)
      ?.children.map((child) => child.name)
    expect(names).not.toContain('editor/target')
    expect(names).toContain('storefront')
  })

  test('tiles fill the whole map', () => {
    const areas = squarify([6, 6, 4, 3, 2, 2, 1], 600, 400).map((rect) => rect.w * rect.h)
    expect(areas.reduce((total, area) => total + area, 0)).toBeCloseTo(240_000)
  })
})
