import * as THREE from 'three'

const depth = 0.74
const headRadius = 1.04
const headEdge = 0.16
const headHeight = 1.3

export type Look = { across: number; up: number }

export type Broom = {
  root: THREE.Group
  curl: { value: number }
  look: (gaze: Look) => void
  face: (openness: number, happy: boolean) => void
}

type Stop = readonly [number, string]

type Ring = { height: number; radius: number }

function surface(color: string | null, roughness: number, clearcoat: number) {
  return new THREE.MeshPhysicalMaterial({
    color: color ?? '#ffffff',
    vertexColors: color === null,
    roughness,
    clearcoat,
    clearcoatRoughness: 0.28,
    sheen: 0.15,
    sheenRoughness: 0.5,
    sheenColor: new THREE.Color('#ffb27a'),
  })
}

function mix(stops: readonly Stop[], at: number) {
  const place = Math.min(1, Math.max(0, at))
  const end = Math.max(
    1,
    stops.findIndex(([limit]) => place <= limit),
  )
  const [low, from] = stops[end - 1] ?? [0, '#ffffff']
  const [high, to] = stops[end] ?? [1, '#ffffff']
  return new THREE.Color(from).lerp(new THREE.Color(to), (place - low) / (high - low))
}

function paint(geometry: THREE.BufferGeometry, stops: readonly Stop[], place: (height: number) => number) {
  const position = geometry.getAttribute('position')
  const colors = new Float32Array(position.count * 3)
  for (let index = 0; index < position.count; index++) {
    mix(stops, place(position.getY(index))).toArray(colors, index * 3)
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3))
}

function lathe(profile: Ring[], squash = 1) {
  const points = profile.map(({ height, radius }) => new THREE.Vector2(Math.max(radius, 1e-4), height))
  const geometry = new THREE.LatheGeometry(points, 72)
  geometry.scale(1, 1, squash)
  geometry.computeVertexNormals()
  return geometry
}

function makeHead() {
  const inner = headRadius - 0.2
  const profile: Ring[] = [{ height: 0, radius: 0 }]
  for (let step = 0; step <= 10; step++) {
    const angle = (Math.PI / 2) * (step / 10)
    profile.push({ height: headEdge * (1 - Math.cos(angle)), radius: inner + 0.2 * Math.sin(angle) })
  }
  for (let step = 1; step <= 44; step++) {
    const rise = Math.sin((Math.PI / 2) * (step / 44))
    profile.push({
      height: headEdge + headHeight * rise,
      radius: headRadius * Math.sqrt(Math.max(0, 1 - rise ** 2.35)),
    })
  }
  const geometry = lathe(profile, depth)
  const stops = [
    [0, '#ffa95c'],
    [0.45, '#f07a45'],
    [1, '#d24e28'],
  ] as const
  paint(geometry, stops, (height) => height / 1.48)
  const head = new THREE.Mesh(geometry, surface(null, 0.42, 0.3))
  head.castShadow = true
  return head
}

function makeHandle() {
  const radius = 0.215
  const profile: Ring[] = [{ height: 1.3, radius }]
  for (let step = 0; step <= 14; step++) {
    const angle = (Math.PI / 2) * (step / 14)
    profile.push({ height: 2 + radius * Math.sin(angle), radius: radius * Math.cos(angle) })
  }
  return new THREE.Mesh(lathe(profile), surface('#a48dfb', 0.32, 0.5))
}

type Tuft = { angle: number; ring: number; width: number; length: number; flare: number }

type Strands = { position: number[]; color: number[]; bend: number[]; index: number[] }

function addTuft(strands: Strands, { angle, ring, width, length, flare }: Tuft) {
  const cos = Math.cos(angle)
  const sin = Math.sin(angle)
  const top = new THREE.Vector3(cos * ring, 0.16, sin * ring * depth)
  const tip = new THREE.Vector3(cos * (ring + flare), -length, sin * (ring + flare) * depth)
  const axis = tip.clone().sub(top)
  const span = axis.length()
  axis.normalize()
  const side = new THREE.Vector3(-sin, 0, cos)
  const front = axis.clone().cross(side).normalize()
  const reach = length + width
  const around = 20
  const sections: Array<[number, number]> = []
  for (let step = 0; step <= 14; step++) {
    sections.push([(step / 14) * span, width * (0.82 + (0.18 * step) / 14)])
  }
  for (let step = 1; step <= 8; step++) {
    const turn = (Math.PI / 2) * (step / 8)
    sections.push([span + width * Math.sin(turn), width * Math.cos(turn)])
  }
  const first = strands.position.length / 3
  const stops = [
    [0, '#ffe6a8'],
    [0.45, '#ffc766'],
    [1, '#f3923a'],
  ] as const
  for (const [distance, radius] of sections) {
    for (let step = 0; step < around; step++) {
      const turn = (2 * Math.PI * step) / around
      const point = top
        .clone()
        .addScaledVector(axis, distance)
        .addScaledVector(side, radius * Math.cos(turn))
        .addScaledVector(front, 0.8 * radius * Math.sin(turn))
      strands.position.push(point.x, point.y, point.z)
      mix(stops, (point.y + reach) / (reach + 0.1)).toArray(strands.color, strands.color.length)
      strands.bend.push(top.x + (axis.x * (top.y - point.y)) / -axis.y, reach)
    }
  }
  for (let section = 0; section < sections.length - 1; section++) {
    for (let step = 0; step < around; step++) {
      const a = first + section * around + step
      const b = first + section * around + ((step + 1) % around)
      strands.index.push(a, b, a + around, b, b + around, a + around)
    }
  }
}

const bendShader = `
attribute vec2 bend;
uniform float curl;
vec4 bendAlong(vec3 point) {
  float below = max(0.0, 0.1 - point.y);
  float amount = abs(curl) < 0.001 ? 0.001 : curl;
  float turn = amount * below / bend.y;
  float radius = bend.y / amount;
  float offset = point.x - bend.x;
  vec2 curled = vec2(bend.x + radius * (1.0 - cos(turn)) + offset * cos(turn), 0.1 - radius * sin(turn) + offset * sin(turn));
  return vec4(below > 0.0 ? curled : point.xy, point.z, below > 0.0 ? turn : 0.0);
}
`

function makeBristles(curl: { value: number }) {
  const strands: Strands = { position: [], color: [], bend: [], index: [] }
  for (let index = 0; index < 14; index++) {
    const angle = (2 * Math.PI * (index + 0.5)) / 14
    addTuft(strands, {
      angle,
      ring: 0.74,
      width: 0.19,
      length: 0.5 + 0.02 * Math.sin(index * 2.4),
      flare: 0.26,
    })
  }
  for (let index = 0; index < 8; index++) {
    addTuft(strands, { angle: (2 * Math.PI * index) / 8, ring: 0.36, width: 0.2, length: 0.62, flare: 0.05 })
  }
  const geometry = new THREE.BufferGeometry()
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(strands.position, 3))
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(strands.color, 3))
  geometry.setAttribute('bend', new THREE.Float32BufferAttribute(strands.bend, 2))
  geometry.setIndex(strands.index)
  geometry.computeVertexNormals()
  const material = surface(null, 0.55, 0.08)
  material.side = THREE.DoubleSide
  material.onBeforeCompile = (shader) => {
    shader.uniforms.curl = curl
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', `#include <common>\n${bendShader}`)
      .replace(
        '#include <beginnormal_vertex>',
        `#include <beginnormal_vertex>
        float bent = bendAlong(position).w;
        objectNormal.xy = mat2(cos(bent), sin(bent), -sin(bent), cos(bent)) * objectNormal.xy;`,
      )
      .replace('#include <begin_vertex>', 'vec3 transformed = bendAlong(position).xyz;')
  }
  const bristles = new THREE.Mesh(geometry, material)
  bristles.receiveShadow = true
  bristles.frustumCulled = false
  return bristles
}

function ellipsoid(material: THREE.Material, size: readonly [number, number, number]) {
  const ball = new THREE.Mesh(new THREE.SphereGeometry(1, 40, 28), material)
  ball.scale.set(...size)
  return ball
}

function makeEye(side: number) {
  const white = surface('#ffffff', 0.3, 0.4)
  white.sheen = 0
  const black = surface('#1d100d', 0.25, 0.5)
  black.sheen = 0
  const glint = new THREE.MeshBasicMaterial({ color: '#ffffff' })
  const eye = new THREE.Group()
  eye.position.set(0.34 * side, 0.74, depth * 0.945)
  eye.rotation.set(-0.15, 0.27 * side, 0)
  const open = new THREE.Group()
  open.add(ellipsoid(white, [0.215, 0.3, 0.075]))
  const pupil = new THREE.Group()
  pupil.add(ellipsoid(black, [0.13, 0.18, 0.04]))
  const large = ellipsoid(glint, [0.04, 0.047, 0.018])
  large.position.set(0.045, 0.07, 0.038)
  const small = ellipsoid(glint, [0.018, 0.02, 0.012])
  small.position.set(-0.04, -0.07, 0.032)
  pupil.add(large, small)
  open.add(pupil)
  const arc = new THREE.CatmullRomCurve3(
    Array.from({ length: 13 }, (_, index) => {
      const angle = (Math.PI * index) / 12
      return new THREE.Vector3(0.17 * Math.cos(angle), 0.17 * Math.sin(angle) - 0.07, 0.045)
    }),
  )
  const smile = new THREE.Group()
  smile.add(new THREE.Mesh(new THREE.TubeGeometry(arc, 32, 0.05, 12), white))
  for (const end of [-1, 1]) {
    const cap = ellipsoid(white, [0.05, 0.05, 0.05])
    cap.position.set(0.17 * end, -0.07, 0.045)
    smile.add(cap)
  }
  eye.add(open, smile)
  return { eye, open, pupil, smile }
}

/**
 * @name makeBroom
 * @description Builds the kuizer broom with the same shapes as the Blender
 * model in `packaging/mascot/mascot.py`. The origin is the bottom of the head
 * and the bristles end 0.7 below it.
 *
 * @example
 * const broom = makeBroom()
 * scene.add(broom.root)
 */
export function makeBroom(): Broom {
  const curl = { value: 0 }
  const root = new THREE.Group()
  const eyes = [makeEye(-1), makeEye(1)]
  root.add(makeHead(), makeHandle(), makeBristles(curl), ...eyes.map(({ eye }) => eye))

  function look({ across, up }: Look) {
    for (const { pupil } of eyes) {
      pupil.position.set(across * 0.07, up * 0.1 - 0.02, 0.05 - 0.01 * Math.abs(across))
    }
  }

  function face(openness: number, happy: boolean) {
    for (const { open, smile } of eyes) {
      open.visible = !happy
      smile.visible = happy
      open.scale.y = Math.max(0.06, openness)
    }
  }

  look({ across: 0, up: 0 })
  face(1, false)
  return { root, curl, look, face }
}
