# Modifications par rapport à Smooth v0.6.0

Cette version est **basée sur Smooth de fursonek** (https://github.com/fursonek/smooth),
tag `v0.6.0`, commit `f8599a83c7216d11eca02cb884f4af203839281f`.
Smooth est un logiciel libre sous licence **GPL-3.0** (voir `LICENSE`) ; cette version
modifiée est distribuée sous la même licence, avec son code source complet.
Ce n'est pas un programme original : le code est celui de Smooth, avec les seuls
changements listés ci-dessous, faits le 27 décembre 2026 pour Damien.

## Build 0.6.0-damien.1

1. **Version** : `Cargo.toml` (et `Cargo.lock`) passent de `0.6.0` à
   `0.6.0-damien.1`, pour distinguer cette build de l'officielle.
   `--version` et Réglages → À propos affichent `0.6.0-damien.1`.
2. **`crates/core/src/release.rs`** : la comparaison de versions ignore le
   suffixe `-damien.1` et compare sur `0.6.0`, pour ne pas casser la
   détection de nouvelles versions. Test associé adapté.
3. **`crates/shell/src/views/settings.rs`** : la page À propos affiche la
   version complète avec suffixe ; import devenu inutile retiré.
4. **Fonctions sensibles coupées par défaut** (`crates/core/src/config.rs`,
   valeurs par défaut uniquement ; chacune se réactive dans les Réglages) :
   - `general.updates` : `true` → `false` (pas de vérification automatique
     des mises à jour auprès de GitHub) ;
   - `home.notifications` : `true` → `false` ;
   - `alerts.in_pill` : `true` → `false` (notifications dans la pilule) ;
   - `alerts.codes` : `true` → `false` (codes de connexion lus dans les
     notifications) — avec les deux réglages ci-dessus, aucune notification
     n'est lue par défaut ;
   - `feeds.clipboard` : `true` → `false` (pas d'historique du presse-papiers) ;
   - `ai.t3`, `ai.claude`, `ai.codex` : `true` → `false` (pas de lecture des
     fichiers locaux de limites IA).

Le démarrage automatique avec Windows n'est pas activé par défaut
(vérifié dans le code : il ne s'active que par l'interrupteur des Réglages
ou de l'écran de bienvenue).

## Build 0.6.0-damien.2 (sortie de secours)

Mêmes coupures par défaut que la damien.1, conservées intégralement.
Version affichée `0.6.0-damien.2` (`--version`, Réglages → À propos,
comparaison amont toujours sur `0.6.0`). Ajouts, tous dans le code existant :

5. **Page « Secours / Retour à Windows »** dans les Réglages
   (`crates/shell/src/views/settings.rs`, `state.rs`, `acts.rs`) avec :
   - « Repasser à Windows » : quitte Smooth proprement, ce qui restaure la
     barre Windows (`App::leave`, comme le bouton Quit existant) ;
   - « Masquer/Afficher la barre Smooth » sans quitter (`App::toggle_bar`,
     réutilise le mécanisme d'effacement `aside()`/`Side` ; l'espace réservé
     est rendu, le bord de l'écran ne la rappelle pas, un panneau attaché à
     la barre se ferme ; la barre Windows reste masquée) ;
   - « Créer » les raccourcis Bureau (voir point 7) ;
   - « Désinstaller complètement » : lance le `--uninstall` existant dans un
     processus séparé, qui demande confirmation avant de retirer la copie
     installée, le raccourci menu Démarrer et le démarrage avec Windows.
6. **Raccourcis clavier globaux modifiables** (`crates/core/src/config.rs`
   section `[rescue]`, `crates/platform/src/keys.rs`,
   `crates/shell/src/input.rs`, `app.rs`) :
   - retour à Windows normal : **Ctrl+Alt+W** par défaut ;
   - masquer/afficher la barre : **Ctrl+Alt+B** par défaut ;
   - modification par « Modifier » puis pression des touches (capture par le
     hook clavier existant, Échap annule), persistance dans `config.toml`,
     bouton « Par défaut », validation : modificateur Ctrl/Alt/Win
     obligatoire, refus des combinaisons déjà prises par Smooth ou Windows
     (Win+1…9, Win+A/N/B/V/S/Q/L, Win+Ctrl+V, Alt+Tab, Ctrl+Échap, Alt+F4,
     Ctrl+Alt+Suppr) et des doublons entre les deux raccourcis ;
   - hors mode essai, le hook écoute toujours ces deux combinaisons (même
     autres raccourcis coupés, barre masquée, panneau ouvert, en jeu) ;
     correspondance exacte des modificateurs, touche avalée, **aucune touche
     n'est journalisée** ;
   - en mode essai `--try`, aucune touche n'est prise : les raccourcis n'y
     font rien, mais en choisir un nouveau dans les Réglages y marche
     (capture le temps d'une pression).
7. **Raccourcis Bureau** (`crates/shell/src/install.rs`, réutilise
   `apps::write_link`, le même mécanisme que `--install`) : deux `.lnk`
   pointant sur l'exécutable courant — « Retour à Windows normal »
   (argument `--back-to-windows`, nouveau dans `main.rs` : demande à la
   copie en cours de quitter, attend sa fin, puis restaure la barre
   Windows ; marche donc même si la barre Smooth ne répond plus, et sans
   Smooth en cours) et « Relancer Smooth » (sans argument). Si l'exe est
   déplacé, les raccourcis doivent être recréés.
8. **Textes** : nouvelles chaînes en anglais dans le code, traduites en
   français (`crates/core/src/lang/fr.txt`) ; les autres catalogues de
   langue contiennent ces clés en anglais (repli non traduit), pour garder
   les catalogues complets comme l'exige le test existant.
9. **Tests ajoutés** : analyse/validation/persistance des raccourcis
   (`config.rs`) et correspondance exacte/capture dans la machine à états
   du hook (`keys.rs`).

## Compilation

Compilé depuis Linux en cross-compilation Rust :
`cargo build --release --locked -p smooth-shell --target x86_64-pc-windows-gnu`
(rustc 1.101.0, mingw-w64). L'exécutable officiel est compilé sous Windows
avec la cible MSVC ; celui-ci utilise la cible GNU, ce qui peut donner des
différences mineures (taille, avertissements Defender/SmartScreen).
