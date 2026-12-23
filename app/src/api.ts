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

export const api = {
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
