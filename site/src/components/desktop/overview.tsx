import { clsx } from 'clsx'
import { type Dispatch, type ReactNode, useCallback } from 'react'
import { formatBytes } from '@/shared/helpers/bytes'
import { Icon } from './icons'
import type { Box } from './keys'
import {
  type Bucket,
  type State,
  categories,
  disk,
  diskTicks,
  explorerTree,
  groupBytes,
  mapTree,
  plural,
  projectOf,
  reclaim,
  safeWins,
  sectionItems,
  sizeBuckets,
  splitBytes,
  sum,
  trailOf,
  viewBytes,
  viewInfo,
  views,
} from './model'
import {
  BarRow,
  Button,
  Check,
  Columns,
  Crumbs,
  Empty,
  Frame,
  Hatch,
  Note,
  SafetyTag,
  SectionHeader,
  Size,
  Tag,
} from './parts'
import type { Action } from './reducer'
import { Tiles, edges, tileFill } from './tiles'

type Props = {
  state: State
  dispatch: Dispatch<Action>
}

function Pair({ children }: { children: ReactNode }) {
  return <div className="grid shrink-0 gap-7 @3xl/app:grid-cols-2 [&>*]:min-w-0">{children}</div>
}

function Hero({ state }: { state: State }) {
  const { safe, review } = reclaim(state)
  const { total, free, used } = disk(state)
  const [value, unit] = splitBytes(safe + review)
  const full = Math.floor((used / total) * 100)
  const segments = [
    { label: 'safe', bytes: safe, fill: 'border-app-line bg-app-accent', dot: 'bg-app-accent' },
    { label: 'review', bytes: review, fill: 'border-app-line bg-app-bar-mid', dot: 'bg-app-bar-mid' },
    {
      label: 'other files',
      bytes: used - safe - review,
      fill: 'border-app-line bg-app-bar-rest',
      dot: 'bg-app-bar-rest',
    },
    {
      label: 'free',
      bytes: free,
      fill: 'border-app-line bg-app-panel',
      dot: 'border border-app-faint',
    },
  ]
  return (
    <div className="flex shrink-0 flex-col gap-6">
      <div className="flex flex-wrap justify-between gap-x-6 gap-y-3">
        <div className="flex flex-col gap-1.5">
          <span className="font-mono text-app-caption text-app-faint uppercase">
            Space you can reclaim on this computer
          </span>
          <span className="flex items-end gap-2 font-display text-app-display leading-[1.15] font-light text-app-accent tabular-nums">
            {value}
            <span className="pb-1.5 text-app-unit text-app-muted">{unit}</span>
          </span>
          <span className="flex flex-wrap gap-x-4 text-app-body text-app-muted">
            <span>
              <span className="font-medium text-app-fg">{formatBytes(safe)}</span> safe
            </span>
            <span>
              <span className="font-medium text-app-review">{formatBytes(review)}</span> to review
            </span>
          </span>
        </div>
        <div className="flex flex-col gap-1 pt-2 font-mono text-app-caption text-app-muted @2xl/app:items-end">
          <span className="flex items-center gap-2">
            <Icon name="system" />
            {full}% full
          </span>
          <span>
            <span className={full >= 92 ? 'text-app-danger' : 'text-app-review'}>{formatBytes(used)}</span> /{' '}
            {formatBytes(total)} used
          </span>
          <span>{formatBytes(free)} available</span>
        </div>
      </div>
      <div className="flex flex-col gap-1">
        <div className="flex h-6.75 gap-0.75">
          {segments.map((segment) => (
            <span
              key={segment.label}
              title={`${segment.label}: ${formatBytes(segment.bytes)}`}
              className={clsx(
                'min-w-2 rounded-app-check border transition-[width,border-color] duration-150 ease-out hover:border-app-accent',
                segment.fill,
              )}
              style={{ width: `${(segment.bytes / total) * 100}%` }}
            />
          ))}
        </div>
        <div aria-hidden="true" className="relative h-4 font-mono text-app-tiny text-app-faint">
          {diskTicks(total).map(({ at, label }, index) => (
            <span
              key={label}
              className={clsx(
                'absolute top-0 flex-col gap-0.5',
                index % 2 === 1 ? 'hidden @2xl/app:flex' : 'flex',
              )}
              style={{ left: `${at * 100}%` }}
            >
              <span className="h-1 w-px bg-app-line" />
              {label}
            </span>
          ))}
          <span className="absolute top-0 right-0 hidden flex-col items-end gap-0.5 @2xl/app:flex">
            <span className="h-1 w-px bg-app-line" />
            {formatBytes(total)}
          </span>
        </div>
        <div className="flex flex-wrap gap-x-6 gap-y-1.5 pt-2 text-app-caption text-app-muted">
          {segments.map((segment) => (
            <span key={segment.label} className="flex items-center gap-2">
              <span className={`size-1.5 ${segment.dot}`} />
              {segment.label}
              <span className="font-mono">{formatBytes(segment.bytes)}</span>
            </span>
          ))}
        </div>
      </div>
    </div>
  )
}

function Wins({ state, dispatch }: Props) {
  const wins = safeWins(state)
  return (
    <Frame>
      <div className="flex items-center justify-between gap-2 px-3 py-3">
        <span className="font-display text-app-title font-light">Biggest safe wins</span>
        <Note>{plural(wins.length, 'item')}</Note>
      </div>
      {wins.slice(0, 5).map((item) => (
        <button
          key={item.id}
          type="button"
          title={item.path}
          onClick={() => {
            dispatch({ type: 'go', view: item.section })
            dispatch({ type: 'cursor', id: item.id })
          }}
          className="flex h-10.25 w-full items-center gap-2.5 border-t border-app-line px-3 text-left hover:bg-app-row focus-visible:text-app-accent"
        >
          <Icon name={viewInfo(item.section).icon} className="size-3.5 text-app-faint" />
          <span className="flex min-w-0 flex-1 flex-col">
            <span className="truncate text-app-body leading-tight font-medium">{item.path}</span>
            <span className="truncate font-mono text-app-tiny text-app-faint">
              {viewInfo(item.section).label} · {item.rule}
            </span>
          </span>
          <span className="font-mono text-app-caption">{formatBytes(item.bytes)}</span>
        </button>
      ))}
      {wins.length === 0 ? (
        <Empty>
          {state.scan ? 'No safe items found yet, the scan is still running' : 'No safe items in this scan'}
        </Empty>
      ) : null}
      <div className="flex items-center justify-between gap-2 border-t border-app-line px-3 py-2.5">
        <Button
          kind="primary"
          icon="check"
          disabled={wins.length === 0 || state.cleaning !== null}
          onClick={() => dispatch({ type: 'select-wins' })}
        >
          Select safe wins
        </Button>
        <Size>{formatBytes(sum(wins))}</Size>
      </div>
    </Frame>
  )
}

function Sections({ state, dispatch }: Props) {
  const listed = views
    .map((view) => ({ view, bytes: viewBytes(state, view.id) }))
    .filter(({ bytes }) => bytes > 0)
    .toSorted((a, b) => b.bytes - a.bytes)
  const largest = listed[0]?.bytes ?? 1
  return (
    <div>
      <SectionHeader title="Where the space is">
        <Note>{plural(listed.length, 'section')}</Note>
      </SectionHeader>
      {listed.map(({ view, bytes }) => (
        <BarRow
          key={view.id}
          label={`${view.label} · ${view.reach}`}
          value={formatBytes(bytes)}
          share={bytes / largest}
          onClick={() => dispatch({ type: 'go', view: view.id })}
        />
      ))}
      {listed.length === 0 ? <Empty>Nothing to clean up found</Empty> : null}
    </div>
  )
}

function Folders({ state, dispatch }: Props) {
  const folders = explorerTree(state).children.slice(0, 6)
  return (
    <div>
      <SectionHeader title="Largest folders">
        <Button kind="ghost" onClick={() => dispatch({ type: 'go', view: 'explorer' })}>
          Explore
          <Icon name="arrow" className="size-3" />
        </Button>
      </SectionHeader>
      {folders.map((folder) => (
        <button
          key={folder.path}
          type="button"
          onClick={() => {
            dispatch({ type: 'go', view: 'explorer' })
            dispatch({ type: 'explorer-back', depth: 0 })
            dispatch({ type: 'explorer-open', path: folder.path })
          }}
          className="flex h-7.75 w-full items-center gap-2 border-t border-app-line px-1 text-left text-app-muted hover:text-app-fg focus-visible:text-app-accent"
        >
          <Icon name="folder" />
          <span className="min-w-0 flex-1 truncate font-mono text-app-caption">{folder.path}</span>
          <span className="font-mono text-app-caption">{formatBytes(folder.bytes)}</span>
          <Icon name="arrow" className="size-3" />
        </button>
      ))}
    </div>
  )
}

function Removed({ state }: { state: State }) {
  const latest = state.runs[0]
  const total = sum(state.runs)
  if (!latest) {
    return (
      <div>
        <SectionHeader title="Space removed">
          <Size>0 B / 12 MONTHS</Size>
        </SectionHeader>
        <Empty>No cleanups recorded yet</Empty>
      </div>
    )
  }
  const now = new Date(latest.at)
  const buckets: Bucket[] = Array.from({ length: 12 }, (_, index) => {
    const month = new Date(now.getFullYear(), now.getMonth() - 11 + index, 1)
    const current = index === 11
    return {
      label: month.toLocaleString('en-US', { month: 'short' }),
      bytes: current ? total : 0,
      count: current ? state.runs.length : 0,
    }
  })
  return (
    <div>
      <SectionHeader title="Space removed">
        <Size>{formatBytes(total)} / 12 MONTHS</Size>
      </SectionHeader>
      <Columns buckets={buckets} measure="bytes" />
    </div>
  )
}

function Bars({ title, note, buckets }: { title: string; note: string; buckets: Bucket[] }) {
  const largest = buckets[0]?.bytes ?? 1
  return (
    <div>
      <SectionHeader title={title}>
        <Note>{note}</Note>
      </SectionHeader>
      {buckets.slice(0, 6).map((bucket) => (
        <BarRow
          key={bucket.label}
          label={bucket.label}
          value={formatBytes(bucket.bytes)}
          share={bucket.bytes / largest}
        />
      ))}
    </div>
  )
}

const ages = ['1 week', '1 month', '3 months', '6 months', '1 year', 'older']

function Artifacts({ state }: { state: State }) {
  const items = sectionItems(state, 'artifacts')
  const bytes = sum(items)
  const ecosystems = groupBytes(items, (item) => item.ecosystem ?? 'other')
  const kinds = groupBytes(items, (item) => item.category)
  const projects = groupBytes(items, (item) => projectOf(item.path.slice(2)))
  const caches = groupBytes(
    [...sectionItems(state, 'caches'), ...sectionItems(state, 'app-caches')],
    (item) => item.rule,
  )
  return (
    <>
      <Pair>
        <div>
          <SectionHeader title="Idle since">
            <Size>{formatBytes(bytes)}</Size>
          </SectionHeader>
          <Columns
            measure="bytes"
            buckets={ages.map((label, index) => ({
              label,
              bytes: index === 0 ? bytes : 0,
              count: index === 0 ? items.length : 0,
            }))}
          />
        </div>
        <div>
          <SectionHeader title="Artifact sizes">
            <Note>{plural(items.length, 'item')}</Note>
          </SectionHeader>
          <Columns measure="count" buckets={sizeBuckets(items)} />
        </div>
      </Pair>
      <Pair>
        <Bars title="By ecosystem" note={plural(ecosystems.length, 'ecosystem')} buckets={ecosystems} />
        <Bars title="By kind" note={plural(kinds.length, 'kind')} buckets={kinds} />
      </Pair>
      <Pair>
        <Bars title="Largest projects" note={plural(projects.length, 'project')} buckets={projects} />
        <Bars title="Largest caches" note={plural(caches.length, 'cache')} buckets={caches} />
      </Pair>
    </>
  )
}

export function Summary({ state, dispatch }: Props) {
  return (
    <div
      data-scroll
      className="desktop-scroll flex min-h-0 flex-1 animate-app-in flex-col gap-6 overflow-x-hidden px-4 py-6 group-not-focus-within/app:overflow-y-hidden group-focus-within/app:overflow-y-auto @2xl/app:px-7"
    >
      <Hero state={state} />
      <Hatch>01 / Reclaim</Hatch>
      <Pair>
        <Wins state={state} dispatch={dispatch} />
        <Sections state={state} dispatch={dispatch} />
      </Pair>
      <Hatch>02 / Disk activity</Hatch>
      <Pair>
        <Folders state={state} dispatch={dispatch} />
        <Removed state={state} />
      </Pair>
      <Hatch>03 / Project artifacts</Hatch>
      <Artifacts state={state} />
    </div>
  )
}

export function Projects({ state, dispatch }: Props) {
  const items = sectionItems(state, 'artifacts')
  const projects = groupBytes(items, (item) => projectOf(item.path))
  const safeBytes = sum(items.filter((item) => item.safety === 'safe'))
  return (
    <div
      data-scroll
      className="desktop-scroll flex min-h-0 flex-1 animate-app-in flex-col gap-4 overflow-x-hidden px-4 py-6 group-not-focus-within/app:overflow-y-hidden group-focus-within/app:overflow-y-auto @2xl/app:px-7"
    >
      <span className="text-app-small text-app-muted">
        {plural(projects.length, 'project')} · {formatBytes(safeBytes)} safe to clean
      </span>
      {projects.length === 0 ? <Empty>No projects found in this scan</Empty> : null}
      {projects.map((project) => {
        const rows = items.filter((item) => projectOf(item.path) === project.label)
        const safe = sum(rows.filter((item) => item.safety === 'safe'))
        const review = project.bytes - safe
        return (
          <div
            key={project.label}
            className="flex shrink-0 flex-col gap-2 rounded-app border border-app-line bg-app-panel p-4 @2xl/app:p-5.5"
          >
            <div className="flex flex-wrap items-center gap-2 text-app-body">
              <span className="truncate font-semibold">{project.label}</span>
              {[...new Set(rows.map((item) => item.ecosystem))].map((name) => (
                <Tag key={name}>{name}</Tag>
              ))}
              {review > 0 ? <Tag tone="review">{formatBytes(review)} review</Tag> : null}
              <span className="ml-auto font-mono text-app-caption">{formatBytes(project.bytes)}</span>
              <Button
                kind={safe > 0 ? 'danger' : 'secondary'}
                disabled={safe === 0 || state.cleaning !== null}
                onClick={() => dispatch({ type: 'delete-project', project: project.label })}
              >
                {safe > 0 ? `Delete safe · ${formatBytes(safe)}` : 'No safe items'}
              </Button>
            </div>
            <div className="flex flex-col gap-0.5">
              {rows.map((item) => {
                const deleting = state.cleaning?.ids.includes(item.id) ?? false
                const checked = state.selection.includes(item.id)
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={checked}
                    onClick={() => dispatch({ type: 'toggle', id: item.id })}
                    className={clsx(
                      'flex h-9 items-center gap-2 rounded-app px-1.5 text-left text-app-body transition-opacity duration-150 hover:bg-app-hover focus-visible:bg-app-hover focus-visible:text-app-accent',
                      deleting && 'opacity-40',
                    )}
                  >
                    <Check checked={checked} deleting={deleting} />
                    <span className="min-w-0 flex-1 truncate">
                      {item.path.slice(project.label.length + 1)}
                    </span>
                    <span className="hidden text-app-small text-app-faint @2xl/app:inline">{item.rule}</span>
                    <SafetyTag safety={item.safety} />
                    <span className="w-18 text-right font-mono text-app-caption">
                      {formatBytes(item.bytes)}
                    </span>
                  </button>
                )
              })}
            </div>
          </div>
        )
      })}
    </div>
  )
}

type SpaceMapProps = Props & {
  onMeasure: (box: Box) => void
}

export function SpaceMap({ state, dispatch, onMeasure }: SpaceMapProps) {
  const trail = trailOf(mapTree(state), state.map)
  const level = trail.at(-1)
  const measure = useCallback((box: Box) => onMeasure(box), [onMeasure])
  if (!level || level.children.length === 0) {
    return <Empty>No reclaimable items found</Empty>
  }
  const known = level.children.some((child) => child.path === state.mapFocus)
  const focus = known ? state.mapFocus : (level.children[0]?.path ?? null)
  const inside = [...sectionItems(state, 'artifacts'), ...sectionItems(state, 'caches')].filter(
    (item) => item.path.startsWith(level.path) && state.selection.includes(item.id),
  )
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 p-4">
      <div className="flex items-center gap-3 text-app-body">
        <Crumbs
          label="Folders in the space map"
          trail={trail.map((node) => node.name)}
          onOpen={(depth) => dispatch({ type: 'map-back', depth })}
        />
        <span className="hidden shrink-0 text-app-muted @xl/app:inline">
          {formatBytes(sum(inside))} selected of {formatBytes(level.bytes)}, {plural(level.items, 'item')}
        </span>
      </div>
      <Tiles
        nodes={level.children}
        level={level.path}
        focus={focus}
        selection={state.selection}
        look="map"
        onMeasure={measure}
        onOpen={(node, event) => {
          if (node.item && (event.ctrlKey || event.metaKey || event.shiftKey)) {
            dispatch({ type: 'toggle', id: node.item.id })
            dispatch({ type: 'map-focus', path: node.path })
            return
          }
          dispatch({ type: 'map-open', path: node.path })
        }}
      />
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-app-caption text-app-faint">
        {categories.map((category) => (
          <span key={category} className="flex items-center gap-1.5">
            <span className={`size-2.5 ${tileFill(category)}`}>
              <span className={`block h-0.5 ${edges[category]}`} />
            </span>
            {category}
          </span>
        ))}
        <span className="flex items-center gap-1.5">
          <span className="size-2.5 border border-app-line-strong bg-app-folder" />
          folder
        </span>
        <span className="ml-auto hidden @4xl/app:inline">
          Click a folder to open it. Ctrl+click or Space selects an item. Backspace goes back.
        </span>
      </div>
    </div>
  )
}
