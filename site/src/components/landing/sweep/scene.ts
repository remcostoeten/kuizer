import * as THREE from 'three'
import { RoundedBoxGeometry } from 'three/examples/jsm/geometries/RoundedBoxGeometry.js'
import { makeBroom } from './broom'

export type Rubbish = { name: string; size: string }

export type Dropped = Rubbish & { x: number; side: 'left' | 'right' }

type Options = {
  canvas: HTMLCanvasElement
  ledge: () => { left: number; right: number; top: number }
  rubbish: Rubbish[]
  onDrop: (dropped: Dropped) => void
  isPaused?: () => boolean
}

type Cube = {
  mesh: THREE.Mesh
  item: Rubbish
  half: number
  x: number
  y: number
  vx: number
  vy: number
  angle: number
  spin: number
  off: boolean
  wait: number
}

const bristleReach = 0.77
const broomHalf = 1.02
const gravity = 17
const elevation = 0.13
const colors = ['#a48dfb', '#ffc12e', '#e9683a']

function clamp(value: number, low: number, high: number) {
  return Math.min(high, Math.max(low, value))
}

function approach(from: number, to: number, rate: number, delta: number) {
  return to + (from - to) * Math.exp(-rate * delta)
}

function studio(renderer: THREE.WebGLRenderer) {
  const room = new THREE.Scene()
  room.background = new THREE.Color(0.5, 0.47, 0.45)
  const panels: Array<[THREE.Vector3Tuple, number, THREE.ColorRepresentation, number]> = [
    [[3.2, 4.6, 4], 3, '#fff0dc', 9],
    [[-4.5, 1.5, 3], 4, '#ffd8c8', 2.2],
    [[1.5, 3.5, -4], 3, '#ffe2c0', 8],
    [[-3.5, 2.5, -3], 2.4, '#cbbcff', 9],
  ]
  for (const [position, size, color, strength] of panels) {
    const material = new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide })
    material.color.multiplyScalar(strength)
    const panel = new THREE.Mesh(new THREE.PlaneGeometry(size, size), material)
    panel.position.set(...position)
    panel.lookAt(0, 0.5, 0)
    room.add(panel)
  }
  const generator = new THREE.PMREMGenerator(renderer)
  const map = generator.fromScene(room, 0.03).texture
  generator.dispose()
  return map
}

function shade() {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 128
  const context = canvas.getContext('2d')
  if (context) {
    const gradient = context.createRadialGradient(64, 64, 0, 64, 64, 64)
    gradient.addColorStop(0, 'rgba(0,0,0,.5)')
    gradient.addColorStop(0.5, 'rgba(0,0,0,.22)')
    gradient.addColorStop(1, 'rgba(0,0,0,0)')
    context.fillStyle = gradient
    context.fillRect(0, 0, 128, 128)
  }
  const material = new THREE.MeshBasicMaterial({
    map: new THREE.CanvasTexture(canvas),
    transparent: true,
    depthWrite: false,
  })
  const plane = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), material)
  plane.rotation.x = -Math.PI / 2
  return plane
}

/**
 * @name startSweep
 * @description Runs the broom on the top edge of a window. It patrols the edge
 * and follows the pointer while that is near, and pushes cubes off both ends.
 * `ledge` returns the edge in canvas pixels. The result stops the scene.
 *
 * @example
 * const stop = startSweep({ canvas, ledge, rubbish, onDrop })
 */
export function startSweep({ canvas, ledge, rubbish, onDrop, isPaused }: Options) {
  const renderer = new THREE.WebGLRenderer({
    canvas,
    alpha: true,
    antialias: true,
    failIfMajorPerformanceCaveat: true,
    powerPreference: 'low-power',
  })
  renderer.shadowMap.enabled = true
  const scene = new THREE.Scene()
  scene.environment = studio(renderer)
  scene.environmentIntensity = 0.78
  const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 60)

  const sun = new THREE.DirectionalLight('#ffe9cf', 1.7)
  sun.position.set(2.2, 4.6, 4)
  sun.castShadow = true
  sun.shadow.mapSize.set(512, 512)
  sun.shadow.radius = 6
  sun.shadow.bias = -0.002
  sun.shadow.normalBias = 0.04
  Object.assign(sun.shadow.camera, { left: -2.4, right: 2.4, top: 2.6, bottom: -2.4, near: 1, far: 14 })
  scene.add(sun, sun.target)

  const broom = makeBroom()
  const broomShade = shade()
  scene.add(broom.root, broomShade)

  const box = new RoundedBoxGeometry(1, 1, 1, 6, 0.25)
  const paints = colors.map(
    (color) =>
      new THREE.MeshPhysicalMaterial({ color, roughness: 0.34, clearcoat: 0.45, clearcoatRoughness: 0.25 }),
  )

  let scale = 60
  let edge = 8
  let width = 0
  let height = 0
  let next = 0
  let frame = 0
  let last = 0
  let visible = true
  let heading = 1
  let pause = 0
  let phase = 0
  let happyUntil = 0
  let hop = 0
  let blinkAt = 2
  let clock = 0
  let pointer: { x: number; y: number; near: boolean } | null = null
  const body = { x: 0, y: 5, vx: 0, vy: 0, turn: 0, tilt: 0, landed: false }
  const gaze = { across: 0, up: 0 }

  function takeItem() {
    const item = rubbish[next % rubbish.length] ?? { name: 'cache', size: '1 GiB' }
    next += 1
    return item
  }

  function drop(cube: Cube, wait: number) {
    const free = edge - 1.2
    cube.item = takeItem()
    cube.x = (Math.random() * 2 - 1) * free
    cube.y = 4.5 + Math.random() * 1.5
    cube.vx = 0
    cube.vy = 0
    cube.angle = Math.random() * 3
    cube.spin = (Math.random() - 0.5) * 5
    cube.off = false
    cube.wait = wait
  }

  const cubes = Array.from({ length: 7 }, (_, index): Cube => {
    const size = [0.62, 0.46, 0.54, 0.36, 0.5, 0.4, 0.58][index] ?? 0.5
    const mesh = new THREE.Mesh(box, paints[index % paints.length])
    mesh.scale.setScalar(size)
    scene.add(mesh)
    const cube = {
      mesh,
      item: { name: '', size: '' },
      half: size / 2,
      x: 0,
      y: 0,
      vx: 0,
      vy: 0,
      angle: 0,
      spin: 0,
      off: false,
      wait: 0,
    }
    return cube
  })

  function measure() {
    const bounds = canvas.getBoundingClientRect()
    if (bounds.width === 0) return
    const { left, right, top } = ledge()
    width = bounds.width
    height = bounds.height
    scale = clamp(width / 17, 38, 62)
    edge = (right - left) / 2 / scale
    const middle = (left + right) / 2
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2))
    renderer.setSize(width, height, false)
    camera.left = -middle / scale
    camera.right = (width - middle) / scale
    camera.top = top / scale
    camera.bottom = -(height - top) / scale
    camera.position.set(0, Math.sin(elevation) * 20, Math.cos(elevation) * 20)
    camera.lookAt(0, 0, 0)
    camera.updateProjectionMatrix()
  }

  function steer(delta: number) {
    const reach = Math.max(0, edge - 0.55)
    if (pointer?.near) {
      const wish = clamp((pointer.x - body.x) * 5, -6.5, 6.5)
      body.vx = approach(body.vx, wish, 9, delta)
      pause = 0.8
      if (Math.abs(body.vx) > 0.4) heading = Math.sign(body.vx)
    } else if (pause > 0) {
      pause -= delta
      body.vx = approach(body.vx, 0, 8, delta)
    } else {
      body.vx = approach(body.vx, heading * (2.1 + 1.5 * Math.max(0, Math.sin(phase))), 5, delta)
      if (body.x * heading >= reach) {
        heading = -heading
        pause = 0.9
      }
    }
    body.x = clamp(body.x + body.vx * delta, -reach, reach)
  }

  function moveBroom(delta: number) {
    if (!body.landed) {
      body.vy -= gravity * delta
      body.y += body.vy * delta
      if (body.y <= 0) {
        body.y = 0
        body.landed = true
        hop = -0.16
        pause = 0.7
      }
    } else {
      steer(delta)
      if (body.vy !== 0 || body.y > 0) {
        body.vy -= gravity * delta
        body.y = Math.max(0, body.y + body.vy * delta)
        if (body.y === 0) {
          body.vy = 0
          hop = -0.12
        }
      }
    }
    const pace = clamp(body.vx / 4, -1, 1)
    phase += delta * (Math.abs(body.vx) > 0.3 ? 6.5 : 0)
    const stroke = Math.sin(phase) * Math.min(1, Math.abs(pace) * 1.4)
    hop = approach(hop, 0, 9, delta)
    body.turn = approach(body.turn, pace * 0.62, 8, delta)
    body.tilt = approach(body.tilt, -pace * 0.2 - stroke * 0.09, 10, delta)
    broom.curl.value = approach(broom.curl.value, clamp(-pace * 0.85 - stroke * 0.25, -0.95, 0.95), 9, delta)

    const breath = Math.sin(clock * 2.2) * 0.012
    broom.root.position.set(body.x, bristleReach + body.y + Math.abs(body.tilt) * 0.12 + hop * 0.7, 0)
    broom.root.rotation.set(0.02, body.turn, body.tilt)
    broom.root.scale.set(1 - hop * 0.6 - breath, 1 + hop + breath, 1 - hop * 0.6 - breath)
    broomShade.position.set(body.x, 0.01, 0.1)
    broomShade.scale.set(3.1 - body.y * 0.4, 2, 1)
    broomShade.visible = body.y < 4
    sun.position.set(body.x + 2.2, 4.6, 4)
    sun.target.position.set(body.x, 0.6, 0)
  }

  function moveFace(delta: number) {
    const nearest = cubes
      .filter((cube) => !cube.off && cube.wait <= 0)
      .toSorted((a, b) => Math.abs(a.x - body.x) - Math.abs(b.x - body.x))[0]
    let across = 0
    let up = 0
    if (pointer) {
      across = clamp((pointer.x - body.x) / 3.5, -1, 1)
      up = clamp((pointer.y - 1.5) / 3, -1, 1)
    } else if (nearest) {
      across = clamp((nearest.x - body.x) / 2, -1, 1)
      up = clamp((nearest.y - 1.4) / 3, -0.8, 1)
    }
    gaze.across = approach(gaze.across, across - body.turn * 0.5, 10, delta)
    gaze.up = approach(gaze.up, up, 10, delta)
    broom.look(gaze)
    if (clock > blinkAt + 0.16) blinkAt = clock + 1.6 + Math.random() * 3.4
    const blink = clock > blinkAt ? Math.abs((clock - blinkAt) / 0.08 - 1) : 1
    broom.face(blink, clock < happyUntil)
  }

  function leave(cube: Cube) {
    cube.off = true
    const side = cube.x < 0 ? 'left' : 'right'
    const { left, right } = ledge()
    onDrop({ ...cube.item, side, x: side === 'left' ? left : right })
  }

  function hitBroom(cube: Cube) {
    const gap = cube.x - body.x
    const side = Math.sign(gap) || heading
    if (cube.y < body.y + 1.05) {
      const reach = broomHalf + cube.half * 0.7
      if (Math.abs(gap) >= reach || cube.off) return
      cube.x = body.x + side * reach
      const push = body.vx * side
      if (push > 0.2 && cube.vx * side < push) {
        cube.vx = side * (push * 1.15 + Math.random() * 1.3)
        if (cube.y < cube.half + 0.05) cube.vy = 1.2 + Math.random() * (1.2 + push * 0.5)
      }
      return
    }
    const top = body.y + 1.95
    if (Math.abs(gap) < 0.95 && cube.y - cube.half < top - gap * gap * 0.6 && cube.vy < 0) {
      cube.vy = 3 + Math.random() * 1.5
      cube.vx = side * (1.4 + Math.random())
      cube.spin = -side * 5
      hop = -0.1
    }
  }

  function moveCube(cube: Cube, delta: number) {
    if (cube.wait > 0) {
      cube.wait -= delta
      cube.mesh.visible = false
      return
    }
    cube.mesh.visible = true
    cube.vy -= gravity * delta
    cube.x += cube.vx * delta
    cube.y += cube.vy * delta
    cube.angle += cube.spin * delta
    hitBroom(cube)
    if (!cube.off && Math.abs(cube.x) > edge) leave(cube)
    if (!cube.off && cube.y <= cube.half) {
      cube.y = cube.half
      if (cube.vy < -2) {
        cube.vy *= -0.32
      } else {
        cube.vy = 0
        cube.vx = approach(cube.vx, 0, 2.4, delta)
        const flat = Math.round(cube.angle / (Math.PI / 2)) * (Math.PI / 2)
        cube.angle = approach(cube.angle, flat, Math.abs(cube.vx) < 0.8 ? 12 : 0, delta)
      }
      cube.spin = -cube.vx / cube.half
      if (Math.abs(cube.vx) < 0.8) cube.spin = 0
    }
    if (cube.y < camera.bottom - 1) drop(cube, 0.6 + Math.random() * 2.6)
    cube.mesh.position.set(cube.x, cube.y, 0.35)
    cube.mesh.rotation.set(0.08, 0.35, cube.angle)
  }

  function separate() {
    for (const [index, a] of cubes.entries()) {
      for (const b of cubes.slice(index + 1)) {
        if (a.wait > 0 || b.wait > 0 || a.off || b.off) continue
        const gap = b.x - a.x
        const reach = (a.half + b.half) * 1.08
        if (Math.abs(gap) >= reach || Math.abs(b.y - a.y) >= reach) continue
        const push = ((reach - Math.abs(gap)) / 2) * (Math.sign(gap) || 1)
        a.x -= push
        b.x += push
        const shared = (a.vx + b.vx) / 2
        a.vx = approach(a.vx, shared, 10, 0.05)
        b.vx = approach(b.vx, shared, 10, 0.05)
      }
    }
  }

  function tick(now: number) {
    frame = window.requestAnimationFrame(tick)
    if (isPaused?.()) {
      last = 0
      return
    }
    const delta = last === 0 ? 0.016 : Math.min(0.033, (now - last) / 1000)
    last = now
    if (!visible || width === 0) return
    clock += delta
    moveBroom(delta)
    for (const cube of cubes) moveCube(cube, delta)
    separate()
    moveFace(delta)
    renderer.render(scene, camera)
  }

  function place(event: PointerEvent) {
    const bounds = canvas.getBoundingClientRect()
    const { left, right, top } = ledge()
    const x = (event.clientX - bounds.left - (left + right) / 2) / scale
    const y = (top - (event.clientY - bounds.top)) / scale
    return { x, y, near: event.pointerType !== 'touch' && y > -1.2 && y < 3.6 && Math.abs(x) < edge + 1.5 }
  }

  function onPointerMove(event: PointerEvent) {
    pointer = event.pointerType === 'touch' ? null : place(event)
  }

  function onPointerDown(event: PointerEvent) {
    const at = place(event)
    if (Math.abs(at.x - body.x) > 1.1 || at.y < 0 || at.y > 3 || body.y > 0) return
    body.vy = 5.6
    body.y = 0.01
    happyUntil = clock + 1.4
  }

  function onPointerLeave() {
    pointer = null
  }

  measure()
  cubes.forEach((cube, index) => drop(cube, 0.5 + index * 0.22))
  const resize = new ResizeObserver(measure)
  resize.observe(canvas)
  const intersection = new IntersectionObserver(([entry]) => {
    visible = entry?.isIntersecting ?? true
    last = 0
  })
  intersection.observe(canvas)
  window.addEventListener('pointermove', onPointerMove, { passive: true })
  window.addEventListener('pointerdown', onPointerDown, { passive: true })
  document.addEventListener('pointerleave', onPointerLeave)
  frame = window.requestAnimationFrame(tick)

  return () => {
    window.cancelAnimationFrame(frame)
    resize.disconnect()
    intersection.disconnect()
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerdown', onPointerDown)
    document.removeEventListener('pointerleave', onPointerLeave)
    scene.traverse((part) => {
      if (!(part instanceof THREE.Mesh)) return
      part.geometry.dispose()
      for (const material of [part.material].flat()) material.dispose()
    })
    scene.environment?.dispose()
    renderer.dispose()
  }
}
