# StintLab

App Windows d'aide au setup voiture par télémétrie. Elle lit ce que fait la
voiture en piste, repère ce qui ne va pas et propose un ou deux réglages
expliqués. Elle fonctionne hors ligne, sans service payant.

La V1 vise Assetto Corsa. ACC, Le Mans Ultimate et AC EVO viendront ensuite.

## Où en est la V1

- [x] Choix du jeu au démarrage
- [x] Détection du jeu, de la voiture et du circuit
- [x] Télémétrie en direct, découpage des tours et des secteurs
- [x] Tours ratés écartés, régularité du stint
- [x] Sessions enregistrées sur le PC, historique
- [x] Analyse virage par virage, courbes, pneus, ressenti
- [x] Lecture des setups et des limites de chaque voiture, conseils expliqués
- [x] Réglage à la main, nouveau fichier de setup à chaque essai
- [x] Comparaison avant / après, garder ou revenir
- [x] Déclinaison qualif et course, import et export des setups
- [x] Unités, signal sonore, sauvegarde de l'historique
- [ ] Mises à jour automatiques
- [ ] Vérifications en piste avec le vrai jeu

## Organisation

| Dossier | Rôle |
|---|---|
| `core/` | Modèle commun à tous les jeux : image de télémétrie, tour, stint |
| `connectors/ac/` | Mémoire partagée et fichiers d'Assetto Corsa |
| `engine/` | Analyse : virages, temps perdu, sous-virage et survirage, conseils |
| `storage/` | Base SQLite et télémétrie compressée, un fichier par tour |
| `app/src/` | Interface React |
| `app/src-tauri/` | App Tauri, qui relie le tout |

Le dossier du jeu n'est jamais modifié. Dans `Documents\Assetto Corsa\setups`,
StintLab crée de nouveaux fichiers sans jamais en remplacer un, et supprime
seulement à la demande, vers la corbeille. Son historique est dans
`%LOCALAPPDATA%\fr.lucasdslvra.stintlab`.

Beaucoup de voitures, dont les officielles, gardent leurs données dans une
archive `data.acd` que StintLab ne lit pas : leurs limites de réglage sont alors
affichées comme inconnues.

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
cargo test -p stintlab-connector-ac -- --ignored   # avec le jeu installé
pnpm -C app test
```

Sans le jeu, le bouton « Voir une démo » fait tourner une voiture inventée.
