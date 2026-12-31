# StintLab

App Windows d'aide au setup voiture par télémétrie. Elle lit ce que fait la
voiture en piste, repère ce qui ne va pas et propose un ou deux réglages
expliqués. Elle fonctionne sans connexion et sans service payant. Elle va en
ligne seulement pour chercher ses mises à jour et, si le pilote le demande,
télécharger les voix naturelles.

La V1 vise Assetto Corsa. La V2 ajoute un assistant vocal. ACC, Le Mans Ultimate
et AC EVO viendront en V3.

## Où en est la V1

- [x] Choix du jeu au démarrage
- [x] Détection du jeu, de la voiture et du circuit
- [x] Télémétrie en direct, découpage des tours et des secteurs
- [x] Tours ratés écartés, régularité du stint
- [x] Sessions enregistrées sur le PC, historique
- [x] Analyse virage par virage, courbes, pneus, ressenti
- [x] Tours non valides visibles, avec les sorties de piste en rouge
- [x] Lecture des setups et des limites de chaque voiture, conseils expliqués
- [x] Réglage à la main, nouveau fichier de setup à chaque essai
- [x] Comparaison avant / après, garder ou revenir
- [x] Déclinaison qualif et course, import et export des setups
- [x] Unités, signal sonore, sauvegarde de l'historique
- [x] Setup ou pilotage, assistant de freinage, roues bloquées ou qui patinent
- [x] Tour idéal, tour fantôme, étagement de la boîte
- [x] Confiance de chaque conseil, aide sur chaque réglage, zone la plus rapide
- [x] Essai A/B/A, plan de la sortie, setup selon la température de piste
- [x] Stratégie de course : arrêts, essence, pneus et pilotes selon la durée et le règlement
- [x] Undercut et overcut sur les voitures devant et derrière, en direct pendant la course
- [x] Voiture qui talonne : châssis au sol, suspension en butée
- [x] Pression réglable et à mettre au stand, pneu par pneu
- [x] Voiture en 3D : celle du jeu si son modèle est lisible, sinon une voiture générique
- [x] Réglages adaptés à chaque voiture, mods compris
- [x] Comparaisons limitées aux conditions de piste proches
- [x] Mises à jour signées, installées en un clic
- [ ] Vérifications en piste avec le vrai jeu

## Où en est la V2

Un assistant vocal parle au pilote pendant qu'il roule, avec une voix de
synthèse calculée sur le PC, sans connexion ni service payant. Il dit une phrase à la fois, seulement
quand elle tient avant le prochain freinage.

- [x] Choix du bon moment, priorités, niveaux, familles à couper
- [x] Voix naturelles à télécharger, ou celles de Windows, avec un effet radio
- [x] Séance, chronos et secteurs, essence, conditions, essai de setup
- [x] Pilotage et comportement de la voiture, virage par virage
- [x] Bilan et conseils de réglage à l'arrêt au stand
- [x] Verdict vocal d'un essai de setup, pendant le stint puis au stand
- [x] Arrêts au stand pendant la course, selon l'essence ou l'onglet Stratégie
- [x] Undercut, overcut et arrêts des adversaires, avec l'usure des pneus et le module du jeu
- [x] Pneus et course
- [x] Drapeaux, pénalités et dégâts, coupés tant qu'ils ne sont pas confirmés en piste
- [x] Spotter : voitures autour, écarts, avec un module facultatif ajouté au jeu
- [x] Questions posées avec les boutons du volant : essence, pneus, écarts, temps perdu
- [x] Numéros de virages fixes, d'après le tracé du circuit
- [x] Repères posés en roulant, enregistrés avec leur tour et visibles dans Analyser
- [x] Extension Stream Deck : une touche par question, avec les valeurs en direct
- [x] Fenêtre d'arrêt pour l'undercut ou l'overcut, à la demande
- [x] Questions posées avec les touches F13 à F24, pour Macro Deck et les autres boîtiers
- [ ] Vérifications en piste avec le vrai jeu

## Organisation

| Dossier | Rôle |
|---|---|
| `core/` | Modèle commun à tous les jeux : image de télémétrie, tour, stint |
| `connectors/ac/` | Mémoire partagée et fichiers d'Assetto Corsa |
| `connectors/wheel/` | Boutons du volant et touches F13 à F24, même quand le jeu est au premier plan |
| `connectors/streamdeck/` | Extension Stream Deck, et son lien avec l'app |
| `engine/` | Analyse : virages, temps perdu, sous-virage et survirage, conseils |
| `coach/` | Assistant vocal : quoi dire, et quand |
| `voice/` | Voix naturelles et voix de Windows, effet radio |
| `storage/` | Base SQLite et télémétrie compressée, un fichier par tour |
| `app/src/` | Interface React |
| `app/src-tauri/` | App Tauri, qui relie le tout |

Aucun fichier du jeu n'est modifié. Pour voir les adversaires, et seulement si le
pilote le demande, StintLab ajoute son module dans `apps\python\StintLabSpotter` et
`apps\lua\StintLabSpotter`. Le premier montre où sont les autres voitures, le second,
avec Custom Shaders Patch, leur essence et leurs pneus. Rien n'est envoyé ailleurs. Dans `Documents\Assetto Corsa\setups`,
StintLab crée de nouveaux fichiers sans jamais en remplacer un, et supprime
seulement à la demande, vers la corbeille. Son historique est dans
`%LOCALAPPDATA%\fr.lucasdslvra.stintlab`.

L'extension Stream Deck est contenue dans l'app et s'installe depuis les
paramètres de l'assistant. Il faut le logiciel Stream Deck 7.1 ou plus récent.
Elle parle à StintLab par un port fermé au réseau et protégé par un mot de passe,
neufs à chaque lancement. Après l'avoir modifiée, changer `Version` dans son
`manifest.json` : c'est ce qui propose la mise à jour au pilote.

Beaucoup de voitures, dont les officielles, gardent leurs données dans une
archive `data.acd`. StintLab y lit seulement les limites de réglage, les
pressions et températures idéales des pneus et la place des ailerons, en mémoire,
sans rien copier. Si un
mod est protégé autrement, ses limites restent inconnues : StintLab n'écrit rien
dans ses setups et dit quoi changer dans le menu du jeu.

Pour la montrer en 3D, StintLab lit aussi le modèle de la voiture (`.kn5`) et sa
livrée au moment de l'afficher. Rien n'est copié ni envoyé. Un modèle protégé
laisse place à la voiture générique.

## Ce qu'Assetto Corsa ne dit pas

StintLab préfère se taire que donner un faux conseil.

| Manque | Ce que fait StintLab |
|---|---|
| Le setup chargé dans le jeu | Le pilote le choisit. Une alerte s'affiche si l'essence au départ ne colle pas |
| L'usure des pneus en % | Montre la baisse de l'état du pneu, ne prédit pas la durée d'un train |
| Le temps que coûte l'usure | Le mesure sur les chronos d'un stint d'au moins 8 tours valides, et se tait si la tendance n'est pas nette |
| Le poids de l'essence au tour | Prend un ordre de grandeur, modifiable |
| L'essence et l'usure des pneus des autres pilotes en ligne | Leur physique ne tourne pas sur ce PC. Suppose des pneus neufs à chaque arrêt, et le dit. Contre des IA, les lit avec CSP |
| La durée d'un arrêt | Part de repères que le pilote remplace par ses mesures |
| Les autres voitures | Demande un module facultatif, sinon le pilote écrit les écarts |
| Le changement de pilote | N'existe que sur certains serveurs : c'est une contrainte à saisir |
| Le sous-virage | Compare le volant à la trajectoire, et ne juge pas si le lien n'est pas net |
| Un régime maxi fiable | Ne juge la boîte que si un rapport s'en approche |
| Une course maxi de suspension juste sur certains mods | Ne juge pas les butées si la roue dépasse la course annoncée |
| La pluie | Aucune mesure : AC n'en a pas, celle de CSP n'est pas donnée. Ne pas comparer un stint sec à un stint sous la pluie |
| Le seuil lent / rapide des amortisseurs | Prend 50 mm/s, à titre indicatif et sans conseil |

## Développer

Il faut [Rust](https://rustup.rs), Node 22, pnpm et, sous Windows, les Build
Tools C++ de Visual Studio.

```sh
cd app
pnpm install
pnpm tauri dev     # lance l'app
pnpm tauri build   # crée l'installateur
```

Tests, depuis la racine :

```sh
cargo test
STINTLAB_VOIX=archive.tar.bz2 cargo test -p stintlab-voice -- --ignored   # avec le modèle de voix
cargo test -p stintlab-connector-ac -- --ignored   # avec le jeu installé
pnpm -C app test
```

Pour publier une version : changer le numéro dans `Cargo.toml` et
`app/package.json`, puis lancer le workflow CI à la main sur GitHub en cochant
« Publier cette version ». Sans la case, il crée seulement l'installateur.

Sans le jeu, le bouton « Voir une démo » fait tourner une voiture inventée.

## Crédits

Carrosserie de la voiture 3D générique d'après
[Car Concept](https://github.com/KhronosGroup/glTF-Sample-Assets/tree/main/Models/CarConcept)
d'Eric Chadwick, © 2024 Darmstadt Graphics Group GmbH,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modifiée. Rendu 3D :
[three.js](https://threejs.org), licence MIT.
