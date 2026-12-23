import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'

// Ces types suivent les structures Rust de src-tauri/src/engine.rs, core et storage.

export type Connection = 'waiting' | 'menu' | 'replay' | 'pause' | 'live'
export type SessionKind =
  | 'unknown' | 'practice' | 'qualify' | 'race' | 'hotlap' | 'time_attack' | 'drift' | 'drag'
export type LapStatus =
  | 'valid' | 'out_lap' | 'in_lap' | 'standing_start' | 'off_track' | 'partial' | 'slow'
export type StintAction = 'pause' | 'resume' | 'finish' | 'new'

export interface Lap {
  number: number
  time_ms: number
  sectors: number[]
  status: LapStatus
}

export interface Stint {
  state: 'running' | 'paused' | 'done'
  target: number
  valid: number
  laps: Lap[]
  best_ms: number | null
  spread_ms: number | null
  fuel_start: number | null
  current_lap: number
  sectors: number[]
  delta_ms: number | null
}

export interface Tyre {
  pressure: number
  core: number
  inner: number
  middle: number
  outer: number
  life: number
}

export interface Live {
  current_ms: number
  pos: number
  x: number
  z: number
  in_pit: boolean
  speed: number
  gear: number
  rpm: number
  gas: number
  brake: number
  steer: number
  fuel: number
  tyres: [Tyre, Tyre, Tyre, Tyre]
  air_temp: number
  road_temp: number
  grip: number
  wind_speed: number
}

export interface Snapshot {
  connection: Connection
  demo: boolean
  game_found: boolean
  session: { car_name: string; track_name: string; kind: SessionKind; max_rpm: number } | null
  stint: Stint
  live: Live | null
  map_version: number
  error: string | null
}

export interface Section {
  name: string
  start: number
  end: number
}

export interface TrackMap {
  outline: { x: number; z: number }[]
  sections: Section[]
}

export interface SessionRow {
  id: number
  car_name: string
  track_name: string
  kind: SessionKind
  started_at: number
  laps: number
  valid_laps: number
  best_ms: number | null
}

export interface LapRow extends Lap {
  id: number
  stint_id: number
}

export type Phase = 'braking' | 'entry' | 'middle' | 'exit'
export type Behaviour = 'understeer' | 'oversteer'
export type Feeling = 'front_slides' | 'rear_slides' | 'locks_up' | 'spins' | 'nothing'

export interface Defect {
  behaviour: Behaviour
  phase: Phase
  excess: number
  laps: number
  origin: 'setup' | 'driver' | 'unknown'
  confidence: 'low' | 'medium' | 'high'
}

export interface Corner {
  number: number
  name: string | null
  side: 'left' | 'right'
  apex: number
  passes: { min_speed: number; time_ms: number; loss_ms: number }[]
  loss_ms: number
  /** `start` peut être négatif et `end` dépasser 1 autour de la ligne. */
  phases: { phase: Phase; start: number; end: number; excess: number | null }[]
  defect: Defect | null
}

export interface LapTrace {
  number: number
  time_ms: number
  time: number[]
  speed: number[]
  gas: number[]
  brake: number[]
  steer: number[]
  gear: number[]
  rpm: number[]
  g_lat: number[]
}

export interface Analysis {
  length: number
  path: { x: number; z: number }[]
  laps: LapTrace[]
  corners: Corner[]
  balance: { kind: 'slow' | 'medium' | 'fast' | 'entry' | 'exit'; excess: number | null }[]
  tyres: { pressure: number; core: number; inner: number; middle: number; outer: number }[]
  balance_known: boolean
}

export interface StintAnalysis {
  stint_id: number | null
  car_name: string
  track_name: string
  analysis: Analysis | null
  feelings: Partial<Record<number, Feeling>>
}

export const api = {
  /** Sans numéro, analyse le stint en cours. */
  analyse: (stint: number | null) => invoke<StintAnalysis | null>('analyse', { stint }),
  setFeeling: (stint: number | null, corner: number, value: Feeling | null) =>
    invoke<void>('set_feeling', { stint, corner, value }),
  snapshot: () => invoke<Snapshot>('snapshot'),
  trackMap: () => invoke<TrackMap>('track_map'),
  stint: (action: StintAction) => invoke<Snapshot>('stint', { action }),
  setDemo: (on: boolean) => invoke<Snapshot>('set_demo', { on }),
  setGameDir: (path: string) => invoke<Snapshot>('set_game_dir', { path }),
  sessions: () => invoke<SessionRow[]>('sessions'),
  laps: (session: number) => invoke<LapRow[]>('laps', { session }),
}

/** État de l'app, rafraîchi une vingtaine de fois par seconde. */
export function useSnapshot(): Snapshot | null {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null)
  useEffect(() => {
    void api.snapshot().then(setSnapshot)
    const stop = listen<Snapshot>('snapshot', (e) => setSnapshot(e.payload))
    return () => void stop.then((off) => off())
  }, [])
  return snapshot
}

const NO_MAP: TrackMap = { outline: [], sections: [] }

export function useTrackMap(version: number): TrackMap {
  const [map, setMap] = useState(NO_MAP)
  useEffect(() => {
    let current = true
    void api.trackMap().then((m) => current && setMap(m))
    return () => {
      current = false
    }
  }, [version])
  return map
}
