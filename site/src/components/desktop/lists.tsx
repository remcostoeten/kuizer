import { clsx } from 'clsx'
import { type Dispatch, type ReactNode, useEffect, useRef } from 'react'
import {
  type Category,
  type DesktopItem,
  type Section,
  duplicateGroups,
  filesCompared,
} from '@/content/desktop'
import { formatBytes, formatCount } from '@/shared/helpers/bytes'
import { Icon } from './icons'
import {
  type State,
  type View,
  cursorOf,
  duplicateBytes,
  explorerRows,
  explorerTree,
  groupBytes,
  isFolder,
  isGraded,
  listedDuplicates,
  listedItems,
  plural,
  restorable,
  sectionItems,
  splitBytes,
  sum,
  trailOf,
  viewInfo,
} from './model'
import { Button, Check, Crumbs, EmptyPage, Kbd, PathText, SafetyTag, Segments, Stat, Tag } from './parts'
import type { Action } from './reducer'
import { Tiles } from './tiles'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

export function rowDomId(id: string) {
  return `desktop-row-${id.replaceAll(/[^\w-]/g, '_')}`
}

function Filter({ state, dispatch }: Props) {
  const ref = useRef<HTMLInputElement>(null)
  const text = state.filters[state.view] ?? ''

  useEffect(() => {
    if (state.filtering) ref.current?.focus({ preventScroll: true })
  }, [state.filtering])

  return (
    <label className="group/filter flex h-8.5 w-full max-w-75 min-w-0 items-center gap-2 rounded-app border border-app-line bg-app-panel px-2.5 text-app-faint transition-colors duration-100 focus-within:border-app-accent">
      <Icon name="search" className="size-3" />
      <input
        ref={ref}
        type="text"
        value={text}
        aria-label="Filter by path or name"
        placeholder="Filter by path or name"
        spellCheck={false}
        autoComplete="off"
        onFocus={() => dispatch({ type: 'filter-focus' })}
        onChange={(event) => dispatch({ type: 'filter', text: event.target.value })}
        onKeyDown={(event) => {
          if (event.ctrlKey || event.metaKey) return
          event.stopPropagation()
          if (event.key === 'Escape' || event.key === 'Enter') {
            event.preventDefault()
            dispatch({ type: 'filter-leave', keep: event.key === 'Enter' })
          }
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault()
            dispatch({ type: 'move', by: event.key === 'ArrowDown' ? 1 : -1 })
          }
        }}
        className="min-w-0 flex-1 bg-transparent text-base text-app-fg placeholder:text-app-faint focus:outline-none md:text-app-body"
      />
      {text === '' ? (
        <span className="hidden group-focus-within/filter:hidden @2xl/app:inline">
          <Kbd>/</Kbd>
        </span>
      ) : null}
    </label>
  )
}

function Toolbar({ state, dispatch, children }: Props & { children?: ReactNode }) {
  return (
    <div className="flex min-h-13 shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b border-app-line px-3 py-2.25 @2xl/app:px-5.5">
      <Filter state={state} dispatch={dispatch} />
      {children}
    </div>
  )
}

function Tally({ view, shown, total, bytes }: { view: View; shown: number; total: number; bytes?: number }) {
  const [one, many] = viewInfo(view).noun
  return (
    <span className="ml-auto font-mono text-app-caption whitespace-nowrap text-app-faint">
      <span className="text-app-muted">{shown === total ? total : `${shown} of ${total}`}</span>{' '}
      {total === 1 ? one : many}
      {bytes === undefined ? null : (
        <>
          , <span className="text-app-muted">{formatBytes(bytes)}</span>
        </>
      )}
    </span>
  )
}

type Column = {
  label: string
  className: string
  cell: (item: DesktopItem) => ReactNode
}

const wide = 'hidden @4xl/app:block'
const medium = 'hidden @2xl/app:block'

const size: Column = {
  label: 'Size',
  className: 'w-18 text-right @2xl/app:w-24',
  cell: (item) => <span className="text-app-fg">{formatBytes(item.bytes)}</span>,
}
const sizeSplit: Column = {
  ...size,
  cell: (item) => {
    const [value, unit] = splitBytes(item.bytes)
    return (
      <span className="text-app-fg">
        {value} <span className="text-app-faint">{unit}</span>
      </span>
    )
  },
}
const safety: Column = {
  label: 'Safety',
  className: 'flex w-12 @2xl/app:w-18',
  cell: (item) => <SafetyTag safety={item.safety} />,
}
const changed: Column = {
  label: 'Changed',
  className: `${medium} w-14 text-right`,
  cell: () => <span className="text-app-muted">today</span>,
}
const tool: Column = {
  label: 'Tool',
  className: `${medium} w-18 truncate`,
  cell: (item) => <span className="text-app-muted">{item.tool}</span>,
}

function nameColumn(label: string, width: string): Column {
  return {
    label,
    className: `${wide} ${width} truncate`,
    cell: (item) => <span className="font-sans text-app-small text-app-fg">{item.rule}</span>,
  }
}

const path: Column = {
  label: 'Path',
  className: 'min-w-0 flex-1',
  cell: (item) => (
    <>
      <PathText path={item.path} />
      {item.note ? (
        <span title={item.note} className="block truncate font-sans text-app-caption text-app-faint">
          {item.note}
        </span>
      ) : null}
    </>
  ),
}

const columns: Record<Section, Column[]> = {
  artifacts: [
    sizeSplit,
    safety,
    {
      label: 'Category',
      className: `${medium} w-24`,
      cell: (item) => <span className="font-sans text-app-small text-app-muted">{item.category}</span>,
    },
    {
      label: 'Rule',
      className: `${wide} w-28 truncate`,
      cell: (item) => <span className="text-app-faint">{item.rule}</span>,
    },
    changed,
    path,
  ],
  caches: [size, safety, tool, nameColumn('Cache', 'w-36'), changed, path],
  'app-caches': [
    size,
    safety,
    tool,
    {
      label: 'Group',
      className: `${wide} w-18`,
      cell: (item) => <span className="text-app-muted">{item.group}</span>,
    },
    nameColumn('Cache', 'w-36'),
    changed,
    path,
  ],
  toolchains: [
    size,
    safety,
    tool,
    {
      label: 'Version',
      className: `${wide} w-52 truncate`,
      cell: (item) => <span className="text-app-fg">{item.rule}</span>,
    },
    path,
  ],
  trash: [
    size,
    {
      label: 'Items',
      className: 'w-18 text-right',
      cell: (item) => <span className="text-app-muted">{plural(item.files, 'item')}</span>,
    },
    path,
  ],
  large: [
    size,
    {
      label: 'Modified',
      className: `${medium} w-14 text-right`,
      cell: () => <span className="text-app-muted">today</span>,
    },
    {
      label: 'Kind',
      className: `${medium} w-38 @2xl/app:flex gap-1.5`,
      cell: (item) => (
        <>
          <Tag>{item.kind}</Tag>
          {item.download ? <Tag tone="review">Download</Tag> : null}
        </>
      ),
    },
    path,
  ],
}

const headLook =
  'flex h-8.5 shrink-0 items-center gap-3 border-b border-app-line px-3 font-mono text-app-tiny text-app-faint uppercase @2xl/app:gap-4 @2xl/app:px-5.5'

function CategoryBar({ state, dispatch }: Props) {
  const items = sectionItems(state, 'artifacts')
  const buckets = groupBytes(items, (item) => item.category)
  const total = sum(buckets)
  const fills: Record<string, string> = {
    dependencies: 'bg-app-bar-strong',
    build: 'bg-app-bar-mid',
    cache: 'bg-app-bar-soft',
    temp: 'bg-app-bar-rest',
  }
  if (total === 0) return null
  return (
    <>
      <div className="hidden shrink-0 flex-wrap items-center gap-1.5 px-5.5 py-1.5 @2xl/app:flex">
        <span className="mr-1.5 font-mono text-app-caption text-app-faint uppercase">Category</span>
        {buckets.map((bucket) => {
          const category = bucket.label as Category
          const on = !state.hiddenCategories.includes(category)
          return (
            <button
              key={category}
              type="button"
              aria-pressed={on}
              onClick={() => dispatch({ type: 'category', category })}
              className={clsx(
                'flex h-6.5 items-center gap-1.5 rounded-app-tag border px-1.5 text-app-small transition-colors duration-100',
                on
                  ? 'border-app-action-line bg-app-selected text-app-accent hover:bg-app-selected-hover focus-visible:bg-app-selected-hover'
                  : 'border-app-line text-app-faint hover:bg-app-control hover:text-app-fg focus-visible:bg-app-control',
              )}
            >
              {category}
              <span className="font-mono text-app-caption">{formatBytes(bucket.bytes)}</span>
            </button>
          )
        })}
      </div>
      <div aria-hidden="true" className="flex h-1.5 shrink-0">
        {buckets.map((bucket) => (
          <span
            key={bucket.label}
            className={`${fills[bucket.label]} transition-[width] duration-150 ease-out`}
            style={{ width: `${(bucket.bytes / total) * 100}%` }}
          />
        ))}
      </div>
    </>
  )
}

type RowProps = {
  id: string
  cursor: boolean
  checked?: boolean
  state: State
  tall?: boolean
  leaving?: boolean
  deleting?: boolean
  onClick: (event: React.MouseEvent) => void
  children: ReactNode
}

function Row({ id, cursor, checked, state, tall, leaving, deleting, onClick, children }: RowProps) {
  const compact = state.settings.density === 'compact'
  const height = tall ? (compact ? 'h-9.5' : 'h-11') : compact ? 'h-7' : 'h-9'
  return (
    <button
      type="button"
      id={rowDomId(id)}
      tabIndex={-1}
      aria-pressed={checked}
      aria-current={cursor || undefined}
      data-cursor={cursor || undefined}
      onClick={onClick}
      className={clsx(
        'relative flex w-full shrink-0 text-left items-center gap-3 overflow-hidden border-b px-3 font-mono text-app-caption outline-none transition-[height,opacity,background-color,border-color] duration-150 ease-out @2xl/app:gap-4 @2xl/app:px-5.5',
        leaving ? 'h-0 border-transparent opacity-0' : height,
        !leaving && (cursor ? 'border-app-accent' : 'border-app-line-row'),
        !leaving && deleting && 'opacity-40',
        checked ? 'bg-app-selected' : 'hover:bg-app-row',
      )}
    >
      {cursor ? <span className="pointer-events-none absolute inset-0 bg-app-cursor" /> : null}
      {children}
    </button>
  )
}

function ListBody({
  label,
  cursor,
  children,
}: {
  label: string
  cursor: string | null
  children: ReactNode
}) {
  const ref = useRef<HTMLElement>(null)

  useEffect(() => {
    const list = ref.current
    const row = list?.querySelector<HTMLElement>('[data-cursor]')
    if (!list || !row) return
    const above = row.offsetTop - list.scrollTop
    const below = above + row.offsetHeight - list.clientHeight
    if (above < 0) list.scrollTop += above
    else if (below > 0) list.scrollTop += below
  }, [cursor])

  return (
    <section
      ref={ref}
      aria-label={label}
      className="desktop-scroll relative flex min-h-0 flex-1 animate-app-in flex-col overflow-x-hidden outline-none group-not-focus-within/app:overflow-y-hidden group-focus-within/app:overflow-y-auto"
    >
      {children}
    </section>
  )
}

function emptyText(state: State, view: View) {
  if (state.scan?.fresh) return 'Nothing found yet, the scan is still running'
  if (view === 'large' && !state.options.large) return 'Large files were skipped for this scan'
  if (view === 'trash' && !state.options.trash) return 'The trash was skipped for this scan'
  if (view === 'toolchains' && !state.options.toolchains) return 'Toolchains were skipped for this scan'
  if ((view === 'caches' || view === 'app-caches') && !state.options.caches) {
    return 'Caches were skipped for this scan'
  }
  return viewInfo(view).empty
}

function largeKinds(items: DesktopItem[]) {
  const downloads = items.filter((item) => item.download).length
  const kinds = groupBytes(items, (item) => item.kind ?? 'Other')
  return [
    ...(downloads > 0 ? [{ label: 'Downloads', count: downloads }] : []),
    ...kinds.map(({ label, count }) => ({ label, count })),
  ]
}

export function ItemList({ state, dispatch, section }: Props & { section: Section }) {
  const items = sectionItems(state, section)
  const listed = listedItems(state, section)
  const cursor = cursorOf(state)
  const shown = columns[section]
  const tall = section === 'caches' || section === 'app-caches' || section === 'toolchains'
  const allChecked = listed.length > 0 && listed.every((item) => state.selection.includes(item.id))
  return (
    <>
      <Toolbar state={state} dispatch={dispatch}>
        {isGraded(section) ? (
          <Segments
            label="Safety"
            items={([null, 'safe', 'review'] as const).map((grade) => ({
              label: grade === null ? 'All' : grade === 'safe' ? 'Safe' : 'Review',
              active: state.safety === grade,
              onClick: () => dispatch({ type: 'safety', safety: grade }),
            }))}
          />
        ) : null}
        {section === 'large' && items.length > 0 ? (
          <Segments
            label="Kind of file"
            className="hidden @3xl/app:flex"
            items={[
              {
                label: `All  ${items.length}`,
                active: state.kind === null,
                onClick: () => dispatch({ type: 'kind', kind: null }),
              },
              ...largeKinds(items).map(({ label, count }) => ({
                label: `${label}  ${count}`,
                active: state.kind === label,
                onClick: () => dispatch({ type: 'kind', kind: label }),
              })),
            ]}
          />
        ) : null}
        <Tally view={section} shown={listed.length} total={items.length} bytes={sum(listed)} />
      </Toolbar>
      {section === 'artifacts' ? <CategoryBar state={state} dispatch={dispatch} /> : null}
      <div className={headLook}>
        {section === 'artifacts' ? (
          <button
            type="button"
            aria-pressed={allChecked}
            aria-label="Select all, safe first"
            onClick={() => dispatch({ type: allChecked ? 'select-none' : 'select-all' })}
            className="rounded-app-check focus-visible:bg-app-selected-hover"
          >
            <Check checked={allChecked} />
          </button>
        ) : (
          <span className="size-3 shrink-0" />
        )}
        {shown.map((column) => (
          <span key={column.label} className={column.className}>
            {column.label}
          </span>
        ))}
      </div>
      {listed.length === 0 ? (
        <EmptyPage>
          {items.length > 0
            ? `No ${viewInfo(section).noun[1]} match these filters`
            : emptyText(state, section)}
        </EmptyPage>
      ) : (
        <ListBody label={viewInfo(section).label} cursor={cursor}>
          {listed.map((item) => {
            const deleting = state.cleaning?.ids.includes(item.id) ?? false
            const checked = state.selection.includes(item.id)
            return (
              <Row
                key={item.id}
                id={item.id}
                state={state}
                cursor={cursor === item.id}
                checked={checked}
                tall={tall}
                deleting={deleting}
                leaving={deleting && state.cleaning?.phase === 'leaving'}
                onClick={(event) => {
                  if (event.shiftKey) {
                    dispatch({ type: 'range', id: item.id })
                    return
                  }
                  dispatch({ type: 'cursor', id: item.id })
                  dispatch({ type: 'toggle', id: item.id })
                }}
              >
                <Check checked={checked} deleting={deleting} />
                {shown.map((column) => (
                  <span key={column.label} className={column.className}>
                    {column.cell(item)}
                  </span>
                ))}
              </Row>
            )
          })}
        </ListBody>
      )}
    </>
  )
}

export function EmptyList({ state, dispatch }: Props) {
  return (
    <>
      <Toolbar state={state} dispatch={dispatch}>
        <Tally view={state.view} shown={0} total={0} />
      </Toolbar>
      <EmptyPage>{emptyText(state, state.view)}</EmptyPage>
    </>
  )
}

export function Duplicates({ state, dispatch }: Props) {
  const groups = listedDuplicates(state)
  const cursor = cursorOf(state)
  const found = state.options.duplicates && !state.scan?.fresh
  const total = found ? duplicateGroups.reduce((count, group) => count + group.paths.length, 0) : 0
  const shown = groups.reduce((count, group) => count + group.shown.length, 0)
  const largest = Math.max(...duplicateGroups.map((group) => group.bytes * (group.paths.length - 1)))
  if (!found) {
    return (
      <>
        <Toolbar state={state} dispatch={dispatch} />
        <EmptyPage>
          {state.scan
            ? 'Searched once the rest of the scan is on screen'
            : 'Duplicate files were skipped for this scan'}
        </EmptyPage>
      </>
    )
  }
  return (
    <>
      <Toolbar state={state} dispatch={dispatch}>
        <Tally view="duplicates" shown={shown} total={total} />
      </Toolbar>
      <div className="flex shrink-0 gap-3 px-3 py-4 @2xl/app:px-5.5 @2xl/app:py-5.5">
        <Stat label="Reclaimable" value={formatBytes(duplicateBytes(state))}>
          by keeping one copy of each
        </Stat>
        <Stat label="Groups" value={String(duplicateGroups.length)}>
          {total} files in total
        </Stat>
        <Stat label="Files compared" value={String(filesCompared)}>
          in 0.1s
        </Stat>
      </div>
      <div className={headLook}>
        <span className="flex-1">File</span>
        <span className="w-28 text-right">Changed</span>
      </div>
      {groups.length === 0 ? (
        <EmptyPage>No duplicate files match this filter</EmptyPage>
      ) : (
        <ListBody label="Duplicates" cursor={cursor}>
          {groups.map((group) => {
            const reclaimable = group.bytes * (group.paths.length - 1)
            return (
              <div key={group.paths[0]}>
                <div className="flex h-9 items-center gap-4 border-b border-app-line-row bg-app-panel px-3 text-app-small font-medium @2xl/app:px-5.5">
                  <span className="min-w-0 flex-1 truncate">
                    {group.paths.length} copies of {formatBytes(group.bytes)}, not byte-verified
                  </span>
                  <span className="hidden h-0.75 w-28 bg-app-track @2xl/app:block">
                    <span
                      className="block h-full bg-app-bar-mid"
                      style={{ width: `${(reclaimable / largest) * 100}%` }}
                    />
                  </span>
                  <span className="shrink-0 text-right font-mono text-app-caption font-normal text-app-muted @2xl/app:w-38">
                    {formatBytes(reclaimable)} <span className="hidden @2xl/app:inline">reclaimable</span>
                  </span>
                </div>
                {group.shown.map((file) => (
                  <Row
                    key={file}
                    id={file}
                    state={state}
                    cursor={cursor === file}
                    onClick={() => dispatch({ type: 'cursor', id: file })}
                  >
                    <PathText path={file} className="flex-1 pl-3" />
                    <span className="text-app-faint">today</span>
                  </Row>
                ))}
              </div>
            )
          })}
        </ListBody>
      )}
    </>
  )
}

export function Explorer({ state, dispatch }: Props) {
  const trail = trailOf(explorerTree(state), state.explorer)
  const level = trail.at(-1)
  const rows = explorerRows(state)
  const cursor = cursorOf(state)
  if (!level || !state.options.explorer || state.scan?.fresh) {
    return (
      <EmptyPage>
        {state.scan
          ? 'Measuring every folder for the disk explorer'
          : 'The disk explorer was skipped for this scan'}
      </EmptyPage>
    )
  }
  return (
    <>
      <Toolbar state={state} dispatch={dispatch}>
        <Tally view="explorer" shown={rows.length} total={level.children.length} />
      </Toolbar>
      <div className="flex min-h-0 flex-1 flex-col @3xl/app:flex-row">
        <div className="flex min-w-0 shrink-0 flex-col border-b border-app-line @3xl/app:min-h-0 @3xl/app:flex-1 @3xl/app:border-r @3xl/app:border-b-0">
          <div className="flex items-center gap-3 px-4 py-3">
            <Button
              disabled={state.explorer.length === 0}
              onClick={() => dispatch({ type: 'explorer-back', depth: state.explorer.length - 1 })}
            >
              Up
            </Button>
            <div className="flex min-w-0 flex-1 font-mono text-app-caption">
              <Crumbs
                label="Folders in the disk explorer"
                trail={trail.map((node) => node.name)}
                onOpen={(depth) => dispatch({ type: 'explorer-back', depth })}
              />
            </div>
            <span className="hidden shrink-0 text-app-small text-app-muted tabular-nums @4xl/app:inline">
              {formatBytes(level.bytes)}, {formatCount(level.files)} files
            </span>
          </div>
          <div className="hidden min-h-0 flex-1 px-3.5 pb-3.5 @3xl/app:flex">
            <Tiles
              nodes={rows}
              level={level.path}
              focus={cursor}
              selection={[]}
              look="explorer"
              onOpen={(node) => dispatch({ type: 'explorer-open', path: node.path })}
            />
          </div>
        </div>
        <div className="flex min-h-0 flex-1 flex-col @3xl/app:max-w-[42%]">
          <div className={headLook}>
            <span className="flex-1">Name</span>
            <span>Size</span>
          </div>
          {rows.length === 0 ? (
            <EmptyPage>{viewInfo('explorer').empty}</EmptyPage>
          ) : (
            <ListBody label={`Contents of ${level.name}`} cursor={cursor}>
              {rows.map((node) => (
                <Row
                  key={node.path}
                  id={node.path}
                  state={state}
                  cursor={cursor === node.path}
                  onClick={() => dispatch({ type: 'explorer-open', path: node.path })}
                >
                  <Icon name={isFolder(node) ? 'folder' : 'large'} className="size-3.5 text-app-muted" />
                  <span title={node.path} className="min-w-0 flex-1 truncate font-sans text-app-small">
                    {node.name}
                  </span>
                  <span>{formatBytes(node.bytes)}</span>
                </Row>
              ))}
            </ListBody>
          )}
        </div>
      </div>
      <p className="hidden shrink-0 border-t border-app-line px-5.5 py-1.5 text-app-small text-app-muted @2xl/app:block">
        Enter opens a folder, Backspace goes up
      </p>
    </>
  )
}

function clock(at: number) {
  return new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
}

export function History({ state, dispatch }: Props) {
  const { runs } = state
  const cursor = cursorOf(state)
  const items = runs.reduce((count, run) => count + run.ids.length, 0)
  const inTrash = sectionItems(state, 'trash').length > 0 ? sum(sectionItems(state, 'trash')) : 0
  const freed = sum(runs.filter((run) => run.mode === 'permanent'))
  return (
    <>
      <div className="grid shrink-0 grid-cols-2 gap-3 px-3 py-4 @2xl/app:grid-cols-4 @2xl/app:px-5.5 @2xl/app:py-5.5">
        <Stat label="Cleanups" value={String(runs.length)}>
          {runs.length > 0 ? 'since today' : 'none yet'}
        </Stat>
        <Stat label="Items removed" value={String(items)}>
          from this window
        </Stat>
        <Stat label="Freed" value={formatBytes(freed)}>
          removed or emptied from the trash
        </Stat>
        <Stat label="Still in the trash" value={formatBytes(inTrash)}>
          restore from the table below
        </Stat>
      </div>
      <div className={headLook}>
        <span className="w-10">Run</span>
        <span className="w-18">Started</span>
        <span className="w-14 text-right">Items</span>
        <span className="w-18 text-right">Size</span>
        <span className={`${medium} w-24`}>Mode</span>
        <span className="flex-1">Trash</span>
      </div>
      {runs.length === 0 ? (
        <EmptyPage>{viewInfo('history').empty}</EmptyPage>
      ) : (
        <ListBody label="History" cursor={cursor}>
          {runs.map((run) => (
            <div key={run.id} className="relative shrink-0">
              <Row
                id={String(run.id)}
                state={state}
                cursor={cursor === String(run.id)}
                onClick={() => dispatch({ type: 'cursor', id: String(run.id) })}
              >
                <span className="w-10">s{run.id}</span>
                <span className="w-18 text-app-muted">{clock(run.at)}</span>
                <span className="w-14 text-right">{run.ids.length}</span>
                <span className="w-18 text-right">{formatBytes(run.bytes)}</span>
                <span className={`${medium} w-24 text-app-muted`}>{run.mode}</span>
                <span className="text-app-faint">{restorable(state, run).length > 0 ? '' : '-'}</span>
              </Row>
              {restorable(state, run).length > 0 ? (
                <span className="absolute inset-y-0 right-3 flex items-center @2xl/app:right-5.5">
                  <Button onClick={() => dispatch({ type: 'restore', run: run.id })}>
                    Restore
                    <Kbd>R</Kbd>
                  </Button>
                </span>
              ) : null}
            </div>
          ))}
        </ListBody>
      )}
    </>
  )
}
