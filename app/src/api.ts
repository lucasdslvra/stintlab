import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'

// Ces types suivent les structures Rust de src-tauri/src/engine.rs, core et storage.

export type Connection = 'waiting' | 'menu' | 'replay' | 'pause' | 'live'
export type SessionKind =
  | 'unknown' | 'practice' | 'qualify' | 'race' | 'hotlap' | 'time_attack' | 'drift' | 'drag'
export type LapStatus =
  | 'valid' | 'warm_up' | 'out_lap' | 'in_lap' | 'standing_start' | 'off_track' | 'partial' | 'slow'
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
  /** Tours de chauffe prévus après une sortie des stands. */
  warm_up: number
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
  /** Nom de la gomme montée, tel que la voiture le donne. Vide si inconnu. */
  compound: string
  air_temp: number
  road_temp: number
  grip: number
  wind_speed: number
}

export interface Snapshot {
  connection: Connection
  demo: boolean
  game_found: boolean
  /** Setup déclaré pour le stint en cours. */
  setup: string | null
  session: {
    /** Dossiers de la voiture et de sa livrée. */
    car: string
    skin: string
    car_name: string
    track_name: string
    kind: SessionKind
    max_rpm: number
  } | null
  stint: Stint
  live: Live | null
  map_version: number
  error: string | null
  /** `null` hors course. */
  race: Race | null
  /** Dernière phrase de l'assistant vocal. */
  said: Said | null
  assistant_on: boolean
}

export interface Said {
  id: string
  text: string
  lap: number
}

export type Talk = 'auto' | 'essential' | 'normal' | 'full'
export type Family = 'session' | 'lap' | 'fuel' | 'weather' | 'tyres' | 'race' | 'spotter' | 'flags' | 'trial' | 'driving' | 'balance' | 'stand' | 'cheer' | 'app'

export type Question =
  | 'summary' | 'last_lap' | 'best_lap' | 'losing' | 'tyres' | 'fuel' | 'finish' | 'left' | 'place' | 'gaps'
  | 'stop' | 'window' | 'brakes' | 'track' | 'trial' | 'repeat' | 'hush' | 'mark'

/** Une question que le pilote peut poser, avec une réponse d'exemple. */
export interface Topic {
  question: Question
  id: string
  example: string
}

export interface WheelButton {
  /** Constructeur et modèle du volant ou du boîtier, `keyboard` pour une touche F13 à F24. */
  device: string
  /** À partir de 1. La croix va de 1000, en haut, à 1003, à gauche. Une touche, de 13 à 24. */
  number: number
}

/** Où en est l'extension Stream Deck. */
export interface StreamDeck {
  state: 'no_software' | 'missing' | 'outdated' | 'installed'
  /** Ses touches suivent StintLab en ce moment. */
  connected: boolean
}

export interface Binding {
  button: WheelButton
  question: Question
}

export interface Assistant {
  on: boolean
  talk: Talk
  /** Familles à ne pas entendre. */
  muted: Family[]
  /** Dit aussi ce qui dépend d'un signal du jeu à confirmer en piste. */
  unproven: boolean
  /** Sans choix, la première voix disponible. */
  voice: string | null
  rate: number
  volume: number
  /** La voix passe dans une radio de stand. */
  radio: boolean
  buttons: Binding[]
}

export interface VoiceInfo {
  id: string
  name: string
  natural: boolean
}

/** Les voix naturelles, à télécharger. */
export interface VoicePack {
  installed: boolean
  /** Téléchargement en cours, de 0 à 100. */
  percent: number | null
}


export interface RaceCar {
  id: number
  place: number
  /** Avance sur moi en ms, négative si elle est derrière. `null` au-delà de deux tours. */
  gap_ms: number | null
  laps_ahead: number
  /** Tours depuis son dernier arrêt, `null` si on ne l'a pas suivie depuis le départ. */
  age: number | null
  stops: number
  pace_ms: number | null
  in_pit: boolean
  /** `age` est mesuré. Sinon, on suppose que son arrêt a changé les pneus. */
  age_sure: boolean
  /** Essence à bord en litres. Comme la suite, inconnue sans CSP et en ligne. */
  fuel: number | null
  /** Dernier tour qu'elle peut finir sans ravitailler. */
  fuel_until: number | null
  /** Du pneu le plus usé, de 0 neuf à 1 fini. */
  wear: number | null
  /** Type de pneus, vide s'il est inconnu. */
  tyres: string
}

export interface Race {
  laps: number
  /** Partie faite du tour en cours, de 0 à 1. */
  pos: number
  /** Temps de course écoulé, `null` si le départ a été manqué. */
  ms: number | null
  age: number | null
  stops: number
  pace_ms: number | null
  /** Longueur annoncée par le jeu, 0 si la course n'est pas en tours. */
  race_laps: number
  /** Usure de mon pneu le plus usé, de 0 à 1. */
  wear: number | null
  /** Les autres voitures sont visibles. */
  seeing: boolean
  cars: RaceCar[]
}

/** Le module à ajouter au jeu pour voir les autres voitures. */
export interface Spotter {
  /** Absent si le jeu est introuvable. */
  state: 'missing' | 'installed' | 'outdated' | 'foreign' | null
  /** Il voit les voitures en ce moment. */
  seeing: boolean
}

export interface Phrase {
  id: string
  family: Family
  level: Exclude<Talk, 'auto'>
  /** Faux si elle dépend d'un signal du jeu à confirmer en piste. */
  proven: boolean
  text: string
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
  note: string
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

export interface Pass {
  min_speed: number
  time_ms: number
  loss_ms: number
  /** Début du freinage, en mètres avant le point le plus lent. */
  brake_m: number | null
  /** Remise des gaz, en mètres après le point le plus lent. */
  throttle_m: number | null
}

export interface Slip {
  kind: 'lock' | 'spin'
  axle: Axle
  /** Nombre de tours touchés, et durée moyenne dans ces tours. */
  laps: number
  ms: number
  /** Les deux roues de l'essieu à la fois, pas seulement une. */
  both: boolean
}

export interface Ideal {
  time_ms: number
  gain_ms: number
  sectors: { time_ms: number; lap: number; gain_ms: number; corners: number[] }[]
}

export interface Gearing {
  max_rpm: number
  gears: { gear: number; top_speed: number; top_rpm: number; next_rpm: number | null; limiter_ms: number }[]
  /** `null` si le régime maxi annoncé par le jeu ne colle pas aux mesures. */
  top: 'fine' | 'too_short' | 'too_long' | null
}

export interface Corner {
  number: number
  name: string | null
  side: 'left' | 'right'
  apex: number
  passes: Pass[]
  loss_ms: number
  /** `start` peut être négatif et `end` dépasser 1 autour de la ligne. */
  phases: { phase: Phase; start: number; end: number; excess: number | null }[]
  defect: Defect | null
  slips: Slip[]
}

/** Un passage hors piste, de 0 à 1 sur le tour. `to` est avant `from` si la voiture a reculé. */
export interface Excursion {
  from: number
  to: number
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
  off: Excursion[]
}

/** Un tour écarté, à montrer seulement. */
export interface OtherLap extends LapTrace {
  status: LapStatus
}

export type BalanceKind = 'slow' | 'medium' | 'fast' | 'entry' | 'exit'

export interface Suspension {
  /** Course utilisée en mm, puis part du temps dans chaque plage de l'amortisseur. */
  wheels: {
    used: number
    fast_rebound: number
    slow_rebound: number
    slow_bump: number
    fast_bump: number
  }[]
  /** Hauteur de caisse la plus basse, avant et arrière, en mm. */
  lowest: [front: number, rear: number]
}

/** Le châssis touche le sol, ou une suspension arrive en butée. */
export interface Contact {
  kind: 'floor' | 'stop'
  axle: Axle
  /** `null` en dehors des virages. */
  corner: number | null
  laps: number
  ms: number
}

export interface Weather {
  air_temp: number
  road_temp: number
  /** De 0 à 1. 0 si inconnue, le vent l'est alors aussi. */
  grip: number
  /** En km/h. */
  wind: number
}

export interface Analysis extends Weather {
  length: number
  path: { x: number; z: number }[]
  laps: LapTrace[]
  /** Les tours écartés : ils ne comptent dans aucune mesure. */
  others: OtherLap[]
  corners: Corner[]
  balance: { kind: BalanceKind; excess: number | null }[]
  tyres: {
    pressure: number
    core: number
    inner: number
    middle: number
    outer: number
    /** Baisse de l'état du pneu depuis son meilleur moment du stint, en points. */
    worn: number | null
    /** Pression gagnée entre les deux derniers tours, en psi. */
    rising: number | null
  }[]
  /** Absent si le jeu ne donne pas le débattement. */
  suspension: Suspension | null
  /** `*_known` est faux si la mesure manque ou n'est pas crédible. */
  contacts: { floor_known: boolean; stop_known: boolean; found: Contact[] }
  balance_known: boolean
  /** Absent avec un seul tour. */
  ideal: Ideal | null
  fuel_start: number
  fuel_per_lap: number
}

/** Un endroit que le pilote a marqué en roulant. */
export interface Mark {
  /** Heure de l'appui, en ms depuis 1970. */
  id: number
  /** `null` si le tour n'a pas été bouclé. */
  lap: number | null
  /** Place sur le tour, de 0 à 1. */
  pos: number
}

export interface StintAnalysis {
  stint_id: number | null
  car_name: string
  track_name: string
  analysis: Analysis | null
  feelings: Partial<Record<number, Feeling>>
  /** Dans l'ordre où ils ont été posés. */
  marks: Mark[]
  setup: SetupRef | null
  ideal_pressure: IdealPressure | null
  /** Le meilleur conseil d'abord. */
  advice: Advice[]
  gearing: Gearing | null
  /** `null` si les limites de la voiture sont inconnues. */
  gears_adjustable: boolean | null
  /** Réservoir en litres, 0 si inconnu. */
  tank: number
}

export type Kind =
  | 'compound' | 'pressure' | 'camber' | 'toe' | 'anti_roll' | 'spring' | 'ride_height' | 'packer'
  | 'bump_stop' | 'slow_bump' | 'fast_bump' | 'slow_rebound' | 'fast_rebound' | 'diff_power'
  | 'diff_coast' | 'diff_preload' | 'wing' | 'brake_bias' | 'brake_power' | 'fuel' | 'gear'
  | 'final_gear' | 'abs' | 'traction_control' | 'engine_limiter' | 'other'
export type Axle = 'front' | 'rear'

export interface Setting {
  id: string
  kind: Kind
  axle: Axle | null
  side: 'left' | 'right' | null
  label: string | null
  /** Dans l'unité du fichier de setup. */
  value: number
  range: { min: number; max: number; step: number } | null
  scale: { offset: number; factor: number } | null
  clicks: boolean
  choices: string[]
}

/** Un réglage que la voiture cite, mais qu'on ne peut pas changer ici. */
export interface LockedSetting {
  id: string
  kind: Kind
  axle: Axle | null
  label: string | null
  why: 'no_limits' | 'not_in_setup' | 'one_choice'
}

export interface IdealPressure {
  front: number
  rear: number
}

export interface Setup {
  settings: Setting[]
  locked: LockedSetting[]
  limits_known: boolean
  ideal_pressure: IdealPressure | null
}

export interface SetupRef {
  track: string
  name: string
}

export interface Garage {
  car_name: string
  track_name: string
  track: string
  files: (SetupRef & { modified: number })[]
  active: SetupRef | null
}

export interface Move {
  kind: Kind
  axle: Axle | null
  up: boolean
}

export type Reason =
  | { type: 'slide'; behaviour: Behaviour; phase: Phase }
  | { type: 'pressure'; hot: number; ideal: number }
  | { type: 'camber'; spread: number }
  | { type: 'feeling'; feeling: Feeling }
  | { type: 'slip'; kind: Slip['kind']; axle: Axle }
  | { type: 'contact'; kind: Contact['kind']; axle: Axle }

export interface Advice {
  move: Move
  reason: Reason
  corners: number[]
  /** Vide si les limites de la voiture sont inconnues : à faire dans le jeu. */
  changes: { id: string; from: number; to: number }[]
  confidence: Defect['confidence']
  tried: boolean
}

export interface StintRow extends Weather {
  id: number
  started_at: number
  setup_track: string | null
  setup_name: string | null
  valid_laps: number
  best_ms: number
  mean_ms: number
}

/** Un stint et les réglages de la voiture à ce moment-là. */
export interface Trial extends StintRow {
  /** Vide si le setup est inconnu. */
  values: Record<string, number>
}

interface ComparedStint {
  stint_id: number
  file: SetupRef | null
  /** Le contenu du setup pendant ce stint. */
  setup: Setup | null
}

export interface StintComparison {
  before: ComparedStint
  after: ComparedStint
  /** Les deux analyses ont les mêmes virages, dans le même ordre. */
  comparison: { before: Analysis; after: Analysis } | null
}

export interface Settings {
  game_dir: string | null
  setups_dir: string
  setups_found: boolean
  target: number
  warm_up: number
  /** Un bip quand les tours valides sont atteints. */
  sound: boolean
  /** Place prise par l'historique, en octets. */
  used: number
}

export interface PitPlan {
  /** `after` : tours bouclés au moment de s'arrêter. */
  stops: { after: number; tyres: boolean; /** Temps perdu par l'arrêt. */ lost_ms: number }[]
  /** Arrêts déjà faits quand ce plan a été calculé. */
  done: number
  /** Consommation prévue, en litres par tour. */
  per_lap: number
  /** Temps perdu par tour de pneus, 0 s'il est inconnu : pas d'undercut annoncé. */
  wear_ms: number
  /** Temps perdu au premier tour en pneus froids. */
  cold_ms: number
  /** Coût habituel d'un arrêt. */
  usual_ms: number
}

export const api = {
  /** Sans numéro, analyse le stint en cours. */
  analyse: (stint: number | null) => invoke<StintAnalysis | null>('analyse', { stint }),
  setFeeling: (stint: number | null, corner: number, value: Feeling | null) =>
    invoke<void>('set_feeling', { stint, corner, value }),
  deleteMark: (stint: number | null, id: number) => invoke<void>('delete_mark', { stint, id }),
  snapshot: () => invoke<Snapshot>('snapshot'),
  trackMap: () => invoke<TrackMap>('track_map'),
  stint: (action: StintAction) => invoke<Snapshot>('stint', { action }),
  setDemo: (on: boolean) => invoke<Snapshot>('set_demo', { on }),
  setGameDir: (path: string) => invoke<Snapshot>('set_game_dir', { path }),
  sessions: () => invoke<SessionRow[]>('sessions'),
  setNote: (session: number, note: string) => invoke<void>('set_note', { session, note }),
  deleteSession: (session: number) => invoke<void>('delete_session', { session }),
  garage: () => invoke<Garage>('garage'),
  setup: (setup: SetupRef) => invoke<Setup>('setup', { setup }),
  useSetup: (setup: SetupRef) => invoke<void>('use_setup', { setup }),
  createSetup: (base: SetupRef, name: string, changes: [id: string, value: number][]) =>
    invoke<SetupRef>('create_setup', { base, name, changes }),
  importSetup: (path: string) => invoke<SetupRef>('import_setup', { path }),
  exportSetup: (setup: SetupRef, path: string) => invoke<void>('export_setup', { setup, path }),
  deleteSetup: (setup: SetupRef) => invoke<void>('delete_setup', { setup }),
  /** Stints de la voiture et du circuit en cours, le plus récent d'abord. */
  stints: () => invoke<StintRow[]>('stints'),
  trials: () => invoke<Trial[]>('trials'),
  compare: (before: number, after: number) =>
    invoke<StintComparison>('compare', { before, after }),
  setTried: (moves: Move[], on: boolean) => invoke<void>('set_tried', { moves, on }),
  settings: () => invoke<Settings>('settings'),
  /** Voitures installées, et celles dont les limites de réglage sont lisibles. */
  cars: () => invoke<[installed: number, readable: number] | null>('cars'),
  /** Le modèle 3D de la voiture et sa livrée, à la suite. Vide s'il est introuvable. */
  carModel: () => invoke<ArrayBuffer>('car_model'),
  setSetupsDir: (path: string) => invoke<Settings>('set_setups_dir', { path }),
  setTarget: (laps: number) => invoke<Settings>('set_target', { laps }),
  setWarmUp: (laps: number) => invoke<Settings>('set_warm_up', { laps }),
  setSound: (on: boolean) => invoke<Settings>('set_sound', { on }),
  backup: (path: string) => invoke<void>('backup', { path }),
  /** Rend le nombre de séances ajoutées. */
  restore: (path: string) => invoke<number>('restore', { path }),
  clean: (days: number) => invoke<Settings>('clean', { days }),
  assistant: () => invoke<Assistant>('assistant'),
  setAssistant: (assistant: Assistant) => invoke<Assistant>('set_assistant', { assistant }),
  /** Voix françaises utilisables, la meilleure d'abord. */
  voices: () => invoke<VoiceInfo[]>('voices'),
  voicePack: () => invoke<VoicePack>('voice_pack'),
  downloadVoices: () => invoke<VoicePack>('download_voices'),
  lines: () => invoke<Phrase[]>('lines'),
  questions: () => invoke<Topic[]>('questions'),
  /** Le bouton du volant que le pilote vient d'enfoncer. À rappeler jusqu'à l'avoir. */
  catchButton: () => invoke<WheelButton | null>('catch_button'),
  tryLine: (id: string) => invoke<void>('try_line', { id }),
  /** Arrêts que l'assistant annonce pour cette voiture sur ce circuit. */
  racePlan: () => invoke<PitPlan | null>('race_plan'),
  setRacePlan: (plan: PitPlan | null) => invoke<void>('set_race_plan', { plan }),
  spotter: () => invoke<Spotter>('spotter'),
  setSpotter: (on: boolean) => invoke<Spotter>('set_spotter', { on }),
  streamDeck: () => invoke<StreamDeck>('stream_deck'),
  installStreamDeck: () => invoke<void>('install_stream_deck'),
  /** Tout ce que l'assistant a dit, le plus récent d'abord. */
  said: () => invoke<Said[]>('said'),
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

/** Suit le téléchargement des voix, même lancé avant l'ouverture de l'écran. */
export function useVoicePack(): VoicePack | null {
  const [pack, setPack] = useState<VoicePack | null>(null)
  useEffect(() => {
    void api.voicePack().then(setPack)
    const stop = listen<VoicePack>('voice-pack', (e) => setPack(e.payload))
    return () => void stop.then((off) => off())
  }, [])
  return pack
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
