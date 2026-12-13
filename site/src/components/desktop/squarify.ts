export type Rect = { x: number; y: number; w: number; h: number }
export type Direction = 'left' | 'right' | 'up' | 'down'

function worst(row: number[], sum: number, side: number) {
  const square = side * side
  const total = sum * sum
  return Math.max((square * Math.max(...row)) / total, total / (square * Math.min(...row)))
}

/**
 * @name squarify
 * @description Splits a box into one rectangle per size, with areas in
 * proportion to the sizes and tiles as close to square as possible. A port of
 * the layout the desktop app uses. Pass the sizes largest first.
 *
 * @example
 * squarify([6, 6, 4, 3], 600, 400)
 */
export function squarify(sizes: number[], width: number, height: number): Rect[] {
  const total = sizes.reduce((sum, size) => sum + size, 0)
  if (total <= 0 || width <= 0 || height <= 0) return sizes.map(() => ({ x: 0, y: 0, w: 0, h: 0 }))
  const areas = sizes.map((size) => (size * width * height) / total)
  const rects: Rect[] = []
  let box: Rect = { x: 0, y: 0, w: width, h: height }
  let start = 0
  while (start < areas.length) {
    const side = Math.min(box.w, box.h)
    let end = start + 1
    let sum = areas[start] ?? 0
    while (end < areas.length) {
      const next = sum + (areas[end] ?? 0)
      if (worst(areas.slice(start, end + 1), next, side) > worst(areas.slice(start, end), sum, side)) break
      sum = next
      end += 1
    }
    const row = areas.slice(start, end)
    const wide = box.w >= box.h
    const depth = sum / (wide ? box.h : box.w)
    let offset = 0
    for (const area of row) {
      const length = area / depth
      rects.push(
        wide
          ? { x: box.x, y: box.y + offset, w: depth, h: length }
          : { x: box.x + offset, y: box.y, w: length, h: depth },
      )
      offset += length
    }
    box = wide
      ? { x: box.x + depth, y: box.y, w: box.w - depth, h: box.h }
      : { x: box.x, y: box.y + depth, w: box.w, h: box.h - depth }
    start = end
  }
  return rects
}

const edge = 0.5

function ahead(from: Rect, to: Rect, direction: Direction) {
  if (direction === 'right') return to.x >= from.x + from.w - edge
  if (direction === 'left') return to.x + to.w <= from.x + edge
  if (direction === 'down') return to.y >= from.y + from.h - edge
  return to.y + to.h <= from.y + edge
}

/**
 * @name neighbor
 * @description The index of the closest tile in a direction, measured from
 * center to center with sideways distance counted double, or null at the edge.
 *
 * @example
 * neighbor(rects, 0, 'right')
 */
export function neighbor(rects: Rect[], at: number, direction: Direction): number | null {
  const from = rects[at]
  if (!from) return null
  const sideways = direction === 'left' || direction === 'right'
  let best: number | null = null
  let shortest = Number.POSITIVE_INFINITY
  for (const [index, to] of rects.entries()) {
    if (index === at || !ahead(from, to, direction)) continue
    const dx = Math.abs(to.x + to.w / 2 - from.x - from.w / 2)
    const dy = Math.abs(to.y + to.h / 2 - from.y - from.h / 2)
    const distance = sideways ? dx + dy * 2 : dy + dx * 2
    if (distance >= shortest) continue
    shortest = distance
    best = index
  }
  return best
}
