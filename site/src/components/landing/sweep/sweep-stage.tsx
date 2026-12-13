'use client'

import Image from 'next/image'
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from 'react'
import { rubbish } from '@/content/tour'
import type { Dropped } from './scene'

type Props = {
  children: ReactNode
}

type Label = Dropped & { id: number }

const reducedMotionQuery = '(prefers-reduced-motion: reduce)'

function subscribeReducedMotion(onChange: () => void) {
  const query = window.matchMedia(reducedMotionQuery)
  query.addEventListener('change', onChange)
  return () => query.removeEventListener('change', onChange)
}

function readReducedMotion() {
  return window.matchMedia(reducedMotionQuery).matches
}

function serverReducedMotion() {
  return false
}

let cachedWebGL: boolean | null = null

function subscribeNoop() {
  return () => {}
}

const softwareRendererPattern = /swiftshader|llvmpipe|softpipe|software|microsoft basic render|subzero/i

function readHardwareWebGL() {
  if (cachedWebGL !== null) return cachedWebGL
  const connection = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection
  if (connection?.saveData) {
    cachedWebGL = false
    return false
  }
  try {
    const probe = document.createElement('canvas')
    const options: WebGLContextAttributes = { failIfMajorPerformanceCaveat: true }
    const context = probe.getContext('webgl2', options) ?? probe.getContext('webgl', options)
    if (!context) {
      cachedWebGL = false
      return false
    }
    const debug = context.getExtension('WEBGL_debug_renderer_info')
    const renderer = debug ? String(context.getParameter(debug.UNMASKED_RENDERER_WEBGL) ?? '') : ''
    const hardware = !softwareRendererPattern.test(renderer)
    context.getExtension('WEBGL_lose_context')?.loseContext()
    cachedWebGL = hardware
    return hardware
  } catch {
    cachedWebGL = false
    return false
  }
}

function serverHardwareWebGL() {
  return true
}

export function SweepStage({ children }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const ledgeRef = useRef<HTMLDivElement>(null)
  const pausedRef = useRef(false)
  const [labels, setLabels] = useState<Label[]>([])
  const [ready, setReady] = useState(false)
  const [failed, setFailed] = useState(false)
  const [paused, setPaused] = useState(false)
  const reduced = useSyncExternalStore(subscribeReducedMotion, readReducedMotion, serverReducedMotion)
  const webgl = useSyncExternalStore(subscribeNoop, readHardwareWebGL, serverHardwareWebGL)
  const animated = ready && !failed && !reduced && webgl

  useEffect(() => {
    pausedRef.current = paused
  }, [paused])

  useEffect(() => {
    if (reduced || !webgl) return
    let stop: (() => void) | null = null
    let cancelled = false
    let count = 0
    let scheduledId: number | null = null

    function ledge() {
      const stage = canvasRef.current?.getBoundingClientRect()
      const windowRect = ledgeRef.current?.getBoundingClientRect()
      if (!stage || !windowRect) return { left: 0, right: 0, top: 0 }
      return {
        left: windowRect.left - stage.left,
        right: windowRect.right - stage.left,
        top: windowRect.top - stage.top,
      }
    }

    function onDrop(dropped: Dropped) {
      count += 1
      const label = { ...dropped, id: count }
      setLabels((current) => [...current.slice(-5), label])
    }

    async function start() {
      const { startSweep } = await import('./scene')
      const canvas = canvasRef.current
      if (cancelled || !canvas) return
      stop = startSweep({ canvas, ledge, rubbish, onDrop, isPaused: () => pausedRef.current })
      setReady(true)
    }

    const hasIdleCallback =
      typeof window.requestIdleCallback === 'function' && typeof window.cancelIdleCallback === 'function'

    function scheduleStart() {
      if (cancelled) return
      scheduledId = hasIdleCallback
        ? window.requestIdleCallback(() => void start().catch(() => setFailed(true)), { timeout: 1200 })
        : window.setTimeout(() => void start().catch(() => setFailed(true)), 400)
    }

    if (document.readyState === 'complete') {
      scheduleStart()
    } else {
      window.addEventListener('load', scheduleStart, { once: true })
    }

    return () => {
      cancelled = true
      window.removeEventListener('load', scheduleStart)
      if (scheduledId !== null) {
        if (hasIdleCallback) {
          window.cancelIdleCallback(scheduledId)
        } else {
          window.clearTimeout(scheduledId)
        }
      }
      stop?.()
    }
  }, [reduced, webgl])

  return (
    <div className="relative pt-44 md:pt-52">
      <div className="wrap">
        <div ref={ledgeRef} className="relative mx-auto w-full max-w-hero">
          {failed || reduced || !webgl ? (
            <Image
              src="/brand/kuizer-happy.webp"
              alt=""
              width={180}
              height={180}
              className="absolute bottom-full left-1/2 -mb-4 -translate-x-1/2"
            />
          ) : null}
          {animated ? (
            <button
              type="button"
              onClick={() => setPaused((current) => !current)}
              aria-label={paused ? 'Play broom animation' : 'Pause broom animation'}
              className="press absolute -top-9 right-0 z-20 inline-flex min-h-7 items-center gap-1.5 border border-line-control bg-bg/85 px-2.5 font-mono text-micro text-muted backdrop-blur-sm hover:text-fg"
            >
              {paused ? 'Play' : 'Pause'}
            </button>
          ) : null}
          {children}
        </div>
      </div>
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-0 -top-28 z-10 h-192 overflow-hidden"
      >
        <canvas
          ref={canvasRef}
          className={`absolute inset-0 size-full transition-opacity duration-300 ${animated ? 'opacity-100' : 'opacity-0'}`}
        />
        {labels.map((label) => (
          <span
            key={label.id}
            onAnimationEnd={() => setLabels((current) => current.filter(({ id }) => id !== label.id))}
            className="absolute hidden animate-swept flex-col font-mono text-caption-plain whitespace-nowrap text-muted xl:flex"
            style={{
              top: 170 + (label.id % 3) * 44,
              ...(label.side === 'left'
                ? { right: `calc(100% - ${label.x - 48}px)`, textAlign: 'right' }
                : { left: label.x + 48 }),
            }}
          >
            {label.name}
            <span className="text-brand">-{label.size}</span>
          </span>
        ))}
      </div>
    </div>
  )
}
