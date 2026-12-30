import { useEffect, useState, type ReactNode } from 'react'
import { api, type SessionRow, type Snapshot } from '../api'
import { TitleBar } from '../components/Header'
import { day, num } from '../format'

/** Les jeux prévus ensuite. */
const LATER = ['Assetto Corsa Competizione', 'Le Mans Ultimate', 'Assetto Corsa EVO']

function acStatus({ connection, game_found }: Snapshot): string {
  if (connection !== 'waiting') return 'Le jeu est lancé'
  return game_found ? 'Installé sur ce PC' : 'Dossier du jeu à indiquer'
}

export function Games({ snapshot, onChoose }: { snapshot: Snapshot; onChoose: () => void }) {
  const [cars, setCars] = useState<number | null>(null)
  const [sessions, setSessions] = useState<SessionRow[]>([])
  useEffect(() => {
    // Des repères facultatifs : sans eux, la page marche quand même.
    api.cars().then((c) => setCars(c?.[0] ?? null), () => {})
    api.sessions().then(setSessions, () => {})
  }, [])
  const latest = sessions.reduce((max, s) => Math.max(max, s.started_at), 0)
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <main className="flex min-h-0 flex-1">
        <section className="flex min-w-0 flex-[5] flex-col justify-between gap-5 overflow-y-auto px-9 py-8">
          <div>
            <h1 className="text-[clamp(28px,3.4vw,44px)] leading-[1.1] tracking-[-.01em]">Assetto Corsa</h1>
            <p className="hint mt-1.5">{acStatus(snapshot)}</p>
          </div>
          <Circuit />
          <dl className="flex rounded-[3px] border border-line bg-panel">
            <Fact label="Voitures">{cars === null ? '–' : num(cars)}</Fact>
            <Fact label="Séances">{num(sessions.length)}</Fact>
            <Fact label="Tours valides">{num(sessions.reduce((sum, s) => sum + s.valid_laps, 0))}</Fact>
            <Fact label="Dernière séance">{latest > 0 ? day(latest) : 'Aucune'}</Fact>
          </dl>
          <button onClick={onChoose} className="btn min-h-9 self-start px-7">
            Ouvrir
          </button>
        </section>
        <ul aria-label="Jeux à venir" className="flex min-w-0 flex-[2.4]">
          {LATER.map((name) => (
            <li
              key={name}
              className="flex min-w-0 flex-1 flex-col items-center justify-between border-l border-line bg-panel pt-8 pb-7 text-[#aeb6bd]"
            >
              <span className="rotate-180 text-[22px] leading-none font-medium whitespace-nowrap [writing-mode:vertical-rl]">
                {name}
              </span>
              <span className="flex flex-col items-center gap-2 text-sm text-muted">
                <Lock />
                Bientôt
              </span>
            </li>
          ))}
        </ul>
      </main>
    </div>
  )
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex-[1_1_120px] border-r border-line px-4 py-2 last:border-r-0">
      <dt className="text-sm text-muted">{label}</dt>
      <dd className="text-[16px] font-medium tabular-nums">{children}</dd>
    </div>
  )
}

/** Mugello, pour décorer. Tracé tiré de github.com/bacinger/f1-circuits (licence MIT). */
const MUGELLO =
  'M791 332L812 332L833 332L853 332L874 332L895 332L916 333L937 334L958 336L978 338L999 340L1020 343L1040 346L1061 348L1082 350L1103 353L1123 355L1144 358L1165 359L1186 360L1207 361L1227 361L1248 361L1269 360L1290 360L1311 359L1332 358L1352 357L1373 356L1394 355L1415 354L1436 353L1456 354L1473 358L1489 369L1500 386L1504 405L1500 424L1488 441L1472 453L1453 460L1433 466L1413 471L1393 476L1372 481L1352 486L1334 494L1320 507L1312 525L1308 546L1306 566L1302 587L1294 605L1280 620L1263 629L1249 634L1238 635L1222 632L1202 629L1181 626L1161 622L1140 619L1119 615L1099 612L1078 608L1058 605L1037 601L1017 598L996 594L975 591L955 588L934 584L914 581L895 578L885 578L880 584L867 594L853 609L839 624L824 638L806 648L788 651L772 651L755 647L735 642L715 636L695 630L675 625L655 619L635 614L615 608L595 603L575 597L554 591L534 586L514 580L496 575L484 570L477 564L467 551L457 534L448 516L440 496L432 477L422 459L410 443L394 430L376 421L356 416L336 414L315 415L294 416L273 418L253 419L232 421L211 423L190 424L169 424L149 422L129 416L111 406L95 394L82 378L72 359L66 340L62 319L60 299L60 278L62 257L63 236L65 216L68 195L75 176L86 159L100 144L117 133L134 125L153 120L173 115L193 110L214 105L234 101L254 96L274 91L295 87L315 82L335 77L356 72L376 68L396 63L412 60L421 61L434 68L449 80L460 97L469 116L478 135L489 152L504 165L518 173L530 175L546 174L566 171L587 168L607 165L628 162L649 160L669 157L690 154L711 151L731 148L752 145L773 142L793 139L814 136L835 133L854 131L868 129L877 131L892 137L909 148L921 164L927 183L927 203L919 222L906 237L889 248L869 253L849 253L828 251L808 246L787 241L767 236L747 230L727 227L708 227L688 233L669 241L650 250L636 256L629 260L617 258L598 254L577 250L557 245L537 241L516 236L496 231L476 227L455 222L435 217L415 213L394 208L374 203L354 199L333 194L313 190L293 185L272 180L252 176L232 171L213 167L204 167L202 169L188 174L170 181L154 194L142 210L136 230L136 250L141 269L152 287L167 301L184 312L203 321L223 326L243 329L264 330L285 330L306 330L327 330L348 330L368 330L389 330L410 330L431 331L452 331L473 331L494 331L515 331L535 331L556 331L577 331L598 331L619 331L640 331L661 331L681 331L702 331L723 331L744 331L765 332L786 332Z'

function Circuit() {
  return (
    <svg
      viewBox="0 0 1564 711"
      className="max-h-[440px] min-h-30 w-full flex-1"
      fill="none"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d={MUGELLO} className="stroke-track" strokeWidth="13" />
      <path d="M786 306V358" className="stroke-ink" strokeWidth="5" />
    </svg>
  )
}

function Lock() {
  return (
    <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
      <path d="M4 9h12v8H4zM6.5 9V6a3.5 3.5 0 0 1 7 0v3" />
    </svg>
  )
}
