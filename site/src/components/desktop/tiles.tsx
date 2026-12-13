'use client'

import { clsx } from 'clsx'
import { type MouseEvent, useLayoutEffect, useRef, useState } from 'react'
import type { Category } from '@/content/desktop'
import { formatBytes } from '@/shared/helpers/bytes'
import type { Box } from './keys'
import { type TreeNode, plural } from './model'
import { squarify } from './squarify'

type Props = {
  nodes: TreeNode[]
  level: string
  focus: string | null
  selection: string[]
  look: 'map' | 'explorer'
  onMeasure?: (box: Box) => void
  onOpen: (node: TreeNode, event: MouseEvent) => void
}

const fills: Record<Category, string> = {
  dependencies: 'bg-app-tile-dependencies',
  build: 'bg-app-tile-build',
  cache: 'bg-app-tile-cache',
  temp: 'bg-app-tile-temp',
}

export const edges: Record<Category, string> = {
  dependencies: 'bg-app-edge-dependencies',
  build: 'bg-app-edge-build',
  cache: 'bg-app-edge-cache',
  temp: 'bg-app-edge-temp',
}

export function tileFill(category: Category) {
  return fills[category]
}

export function Tiles({ nodes, level, focus, selection, look, onMeasure, onOpen }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [box, setBox] = useState<Box | null>(null)

  useLayoutEffect(() => {
    const element = ref.current
    if (!element) return
    function measure() {
      if (!element) return
      const next = { w: element.clientWidth, h: element.clientHeight }
      setBox(next)
      onMeasure?.(next)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [onMeasure])

  const rects = box
    ? squarify(
        nodes.map((node) => node.bytes),
        box.w,
        box.h,
      )
    : []

  return (
    <div ref={ref} className="relative min-h-40 min-w-0 flex-1 overflow-hidden">
      <div key={level} className="absolute inset-0 animate-app-zoom">
        {nodes.map((node, index) => {
          const rect = rects[index]
          if (!rect || rect.w < 1 || rect.h < 1) return null
          const focused = node.path === focus
          const category = look === 'map' ? node.item?.category : undefined
          const selected = node.item !== null && selection.includes(node.item.id)
          const opens = node.children.length > 0
          const named = rect.w >= 56 && rect.h >= (look === 'explorer' ? 36 : 24)
          const labelled = rect.w >= 64 && rect.h >= (look === 'explorer' ? 52 : 38)
          return (
            <button
              key={node.path}
              type="button"
              tabIndex={-1}
              aria-label={`${node.name}, ${formatBytes(node.bytes)}${opens ? ', folder' : ''}`}
              aria-pressed={opens ? undefined : selected}
              title={`${node.path}  ${formatBytes(node.bytes)}`}
              onClick={(event) => onOpen(node, event)}
              className="absolute p-0.5 transition-[left,top,width,height] duration-150 ease-out"
              style={{ left: rect.x, top: rect.y, width: rect.w, height: rect.h }}
            >
              <span
                className={clsx(
                  'relative flex size-full flex-col overflow-hidden border text-left',
                  look === 'explorer' ? 'justify-end gap-0.5 rounded-app-check px-2.5 py-2' : 'px-1.5 py-1',
                  selected ? 'bg-app-selected-hover' : category ? fills[category] : 'bg-app-folder',
                  focused
                    ? 'border-app-accent'
                    : selected
                      ? 'border-app-bar-strong'
                      : 'border-app-line-strong hover:border-app-accent',
                )}
              >
                {category ? <span className={`absolute inset-x-0 top-0 h-0.5 ${edges[category]}`} /> : null}
                {named ? <span className="truncate text-app-small text-app-fg">{node.name}</span> : null}
                {labelled ? (
                  <span
                    className={clsx(
                      'truncate text-app-caption text-app-muted',
                      look === 'explorer' && 'font-mono',
                    )}
                  >
                    {formatBytes(node.bytes)}
                  </span>
                ) : null}
                {look === 'map' && opens && labelled && rect.h >= 54 ? (
                  <span className="truncate text-app-caption text-app-faint">
                    {plural(node.items, 'item')}
                  </span>
                ) : null}
              </span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
