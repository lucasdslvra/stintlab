import type { LapTrace } from './api'

/** Place d'une voiture après `ms` de tour, entre 0 et le nombre de points. */
export function placeAt({ time, time_ms }: Pick<LapTrace, 'time' | 'time_ms'>, ms: number): number {
  if (ms >= time_ms) return time.length
  let [low, high] = [0, time.length]
  while (high - low > 1) {
    const middle = (low + high) >> 1
    if (time[middle]! <= ms) low = middle
    else high = middle
  }
  const from = time[low]!
  // Après le dernier point, il reste à rejoindre la ligne.
  const to = time[low + 1] ?? time_ms
  return low + (to > from ? Math.max(0, Math.min(1, (ms - from) / (to - from))) : 0)
}

/** Temps de tour à cette place, en ms. */
export function timeAt({ time, time_ms }: Pick<LapTrace, 'time' | 'time_ms'>, place: number): number {
  const i = Math.floor(place)
  if (i >= time.length) return time_ms
  const from = time[i]!
  return from + ((time[i + 1] ?? time_ms) - from) * (place - i)
}
