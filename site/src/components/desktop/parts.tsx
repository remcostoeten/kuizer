import { clsx } from 'clsx'
import type { ReactNode } from 'react'
import type { Safety } from '@/content/desktop'
import { formatBytes } from '@/shared/helpers/bytes'
import { Icon, type IconName } from './icons'
import type { Bucket } from './model'

type ButtonKind = 'primary' | 'secondary' | 'ghost' | 'danger'

const buttonKinds: Record<ButtonKind, string> = {
  primary:
    'border-app-action-line bg-app-selected px-2.5 text-app-accent hover:bg-app-selected-hover focus-visible:bg-app-selected-hover',
  secondary:
    'border-app-line bg-app-control px-2.5 text-app-fg hover:bg-app-hover active:bg-app-pressed focus-visible:text-app-accent',
  ghost:
    'border-transparent px-1.5 text-app-muted hover:bg-app-control hover:text-app-fg focus-visible:text-app-accent',
  danger:
    'border-app-danger-line bg-app-danger-soft px-2.5 text-app-danger hover:bg-app-danger-hover focus-visible:bg-app-danger-hover',
}

type ButtonProps = {
  kind?: ButtonKind
  icon?: IconName
  className?: string
  disabled?: boolean
  label?: string
  onClick: () => void
  children: ReactNode
}

export function Button({
  kind = 'secondary',
  icon,
  className = 'flex',
  disabled,
  label,
  onClick,
  children,
}: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled}
      aria-label={label}
      onClick={onClick}
      className={clsx(
        'h-6.75 shrink-0 items-center gap-1.5 rounded-app border text-app-small font-medium whitespace-nowrap transition-colors duration-100 disabled:pointer-events-none disabled:opacity-40',
        buttonKinds[kind],
        className,
      )}
    >
      {icon ? <Icon name={icon} className="size-3" /> : null}
      {children}
    </button>
  )
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-4 min-w-4 shrink-0 items-center justify-center rounded-app-tag border border-app-line bg-app-key px-1 font-mono text-app-tiny leading-none text-app-muted">
      {children}
    </kbd>
  )
}

type TagProps = {
  tone?: 'neutral' | 'review'
  children: ReactNode
}

export function Tag({ tone = 'neutral', children }: TagProps) {
  return (
    <span
      className={clsx(
        'inline-flex h-4 shrink-0 items-center rounded-app-tag border border-app-line bg-app-key px-1.25 font-mono text-app-tiny leading-none whitespace-nowrap',
        tone === 'review' ? 'text-app-review' : 'text-app-muted',
      )}
    >
      {children}
    </span>
  )
}

export function SafetyTag({ safety }: { safety: Safety }) {
  return <Tag tone={safety === 'review' ? 'review' : 'neutral'}>{safety}</Tag>
}

type Segment = {
  label: string
  active: boolean
  onClick: () => void
}

type SegmentsProps = {
  label: string
  items: Segment[]
  className?: string
}

export function Segments({ label, items, className }: SegmentsProps) {
  return (
    <fieldset
      aria-label={label}
      className={clsx(
        'flex min-w-0 shrink-0 gap-px overflow-hidden rounded-app border border-app-line bg-app-line',
        className,
      )}
    >
      {items.map((item) => (
        <button
          key={item.label}
          type="button"
          aria-pressed={item.active}
          onClick={item.onClick}
          className={clsx(
            'h-6.5 px-2.5 text-app-small font-medium whitespace-nowrap transition-colors duration-100 focus-visible:text-app-accent',
            item.active
              ? 'bg-app-hover text-app-fg'
              : 'bg-app-bg text-app-muted hover:bg-app-control hover:text-app-fg',
          )}
        >
          {item.label}
        </button>
      ))}
    </fieldset>
  )
}

export function Check({ checked, deleting = false }: { checked: boolean; deleting?: boolean }) {
  return (
    <span
      aria-hidden="true"
      className={clsx(
        'flex size-3 shrink-0 items-center justify-center rounded-app-check border transition-colors duration-100',
        deleting && 'border-app-danger',
        !deleting && checked && 'border-app-accent bg-app-accent text-app-on-accent',
        !deleting && !checked && 'border-app-faint',
      )}
    >
      {deleting ? (
        <span className="h-0.5 w-1.25 rounded-dot bg-app-danger" />
      ) : checked ? (
        <Icon name="check" className="size-2.5" />
      ) : null}
    </span>
  )
}

export function Size({ children }: { children: ReactNode }) {
  return <span className="shrink-0 font-mono text-app-tiny text-app-faint">{children}</span>
}

export function Note({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <span className={clsx('shrink-0 font-mono text-app-tiny text-app-faint uppercase', className)}>
      {children}
    </span>
  )
}

export function Title({ children }: { children: ReactNode }) {
  return <span className="font-display text-app-title font-light text-app-fg">{children}</span>
}

export function SectionHeader({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-2 py-3">
      <Title>{title}</Title>
      {children}
    </div>
  )
}

export function Empty({ children }: { children: ReactNode }) {
  return <p className="p-5.5 text-app-body text-app-faint">{children}</p>
}

export function EmptyPage({ children }: { children: ReactNode }) {
  return (
    <div className="flex min-h-0 flex-1 animate-app-in items-center justify-center text-center">
      <Empty>{children}</Empty>
    </div>
  )
}

const crosses = ['-top-1.75 -left-1', '-top-1.75 -right-1', '-bottom-1.75 -left-1', '-right-1 -bottom-1.75']

export function Frame({ children }: { children: ReactNode }) {
  return (
    <div className="relative min-w-0 rounded-app-dialog border border-app-line p-0.75">
      <div className="rounded-app-tag border border-app-line bg-app-panel">{children}</div>
      {crosses.map((corner) => (
        <span
          key={corner}
          aria-hidden="true"
          className={`absolute ${corner} font-mono text-app-body leading-none text-app-faint`}
        >
          +
        </span>
      ))}
    </div>
  )
}

export function Hatch({ children }: { children: ReactNode }) {
  return (
    <div
      aria-hidden="true"
      className="desktop-hatch -mx-7 flex h-6 shrink-0 items-center justify-end border-y border-app-line pr-4"
    >
      <Note className="bg-app-bg px-2">{children}</Note>
    </div>
  )
}

type BarRowProps = {
  label: string
  value: string
  share: number
  onClick?: () => void
}

export function BarRow({ label, value, share, onClick }: BarRowProps) {
  const content = (
    <>
      <span className="min-w-0 flex-[1.3] truncate text-left">{label}</span>
      <span className="h-0.75 min-w-0 flex-1 bg-app-track">
        <span
          className="block h-full min-w-0.5 bg-app-bar-mid transition-[width,background-color] duration-150 ease-out group-hover:bg-app-accent"
          style={{ width: `${share * 100}%` }}
        />
      </span>
      <span className="min-w-14.5 text-right font-mono text-app-caption">{value}</span>
    </>
  )
  const look =
    'group flex h-7 w-full items-center gap-3 border-b border-app-line text-app-small text-app-muted hover:text-app-fg'
  if (!onClick) return <div className={look}>{content}</div>
  return (
    <button type="button" onClick={onClick} className={`${look} focus-visible:text-app-accent`}>
      {content}
    </button>
  )
}

type StatProps = {
  label: string
  value: string
  children: ReactNode
}

export function Stat({ label, value, children }: StatProps) {
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-0.5 border-l border-app-line-strong py-1 pl-4">
      <span className="truncate text-app-small text-app-muted">{label}</span>
      <span className="font-display text-app-heading font-light whitespace-nowrap">{value}</span>
      <span className="truncate text-app-small text-app-faint">{children}</span>
    </div>
  )
}

type ColumnsProps = {
  buckets: Bucket[]
  measure: 'bytes' | 'count'
}

export function Columns({ buckets, measure }: ColumnsProps) {
  const largest = Math.max(...buckets.map((bucket) => bucket[measure]), 1)
  return (
    <div className="flex gap-2">
      {buckets.map((bucket) => (
        <div
          key={bucket.label}
          title={`${bucket.label}: ${formatBytes(bucket.bytes)}`}
          className="group flex min-w-0 flex-1 flex-col gap-1.5"
        >
          <div className="flex h-24 flex-col justify-end border-b border-app-line">
            <div
              className={clsx(
                'min-h-0.5 transition-[height,background-color] duration-150 ease-out group-hover:bg-app-accent',
                bucket[measure] > 0 ? 'bg-app-bar-mid' : 'bg-app-line',
              )}
              style={{ height: `${(bucket[measure] / largest) * 100}%` }}
            />
          </div>
          <span className="truncate font-mono text-app-tiny text-app-faint uppercase">{bucket.label}</span>
        </div>
      ))}
    </div>
  )
}

export function PathText({ path, className }: { path: string; className?: string }) {
  const cut = path.lastIndexOf('/') + 1
  return (
    <span title={path} className={clsx('flex min-w-0 overflow-hidden', className)}>
      <span className="min-w-0 truncate text-app-faint">{path.slice(0, cut)}</span>
      <span className="max-w-full shrink-0 truncate text-app-fg">{path.slice(cut)}</span>
    </span>
  )
}

type CrumbsProps = {
  label: string
  trail: string[]
  onOpen: (depth: number) => void
}

export function Crumbs({ label, trail, onOpen }: CrumbsProps) {
  return (
    <nav aria-label={label} className="flex min-w-0 flex-1 items-center gap-0.5 overflow-hidden">
      {trail.map((name, depth) => (
        <span key={`${depth}-${name}`} className="flex min-w-0 items-center gap-0.5">
          {depth > 0 ? <span className="text-app-faint">/</span> : null}
          {depth === trail.length - 1 ? (
            <span aria-current="page" className="truncate px-1 text-app-fg">
              {name}
            </span>
          ) : (
            <button
              type="button"
              onClick={() => onOpen(depth)}
              className="truncate rounded-app px-1 text-app-muted hover:bg-app-hover hover:text-app-fg focus-visible:text-app-accent"
            >
              {name}
            </button>
          )}
        </span>
      ))}
    </nav>
  )
}
