# Modifications par rapport à Smooth v0.6.0

Cette version est **basée sur Smooth de fursonek** (https://github.com/fursonek/smooth),
tag `v0.6.0`, commit `f8599a83c7216d11eca02cb884f4af203839281f`.
Smooth est un logiciel libre sous licence **GPL-3.0** (voir `LICENSE`) ; cette version
modifiée est distribuée sous la même licence, avec son code source complet.
Ce n'est pas un programme original : le code est celui de Smooth, avec les seuls
changements listés ci-dessous, faits le 27 décembre 2026.

## Build 0.6.0-sw.1

1. **Version** : `Cargo.toml` (et `Cargo.lock`) passent de `0.6.0` à
   `0.6.0-sw.1`, pour distinguer cette build de l'officielle.
   `--version` et Réglages → À propos affichent `0.6.0-sw.1`.
2. **`crates/core/src/release.rs`** : la comparaison de versions ignore le
   suffixe `-sw.1` et compare sur `0.6.0`, pour ne pas casser la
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

## Build 0.6.0-sw.2 (sortie de secours)

Mêmes coupures par défaut que la sw.1, conservées intégralement.
Version affichée `0.6.0-sw.2` (`--version`, Réglages → À propos,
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

## Build 0.6.0-sw.3 (correctif MSVC)

Mêmes coupures par défaut et même sortie de secours que la sw.2,
conservées intégralement. Version affichée `0.6.0-sw.3` (`--version`,
Réglages → À propos, comparaison amont toujours sur `0.6.0`).
Aucun changement fonctionnel par rapport à la sw.2 : seul le mode de
compilation change.

10. **Crash des builds GNU corrigé** : les builds sw.1 et sw.2,
    cross-compilées depuis Linux avec la cible GNU
    (`x86_64-pc-windows-gnu`), plantaient avant même `main`
    (exception `0xC0000005`) et ne démarraient pas du tout sur
    Windows. Ne pas les utiliser. La sw.3 est compilée sous Windows
    avec la cible MSVC (`x86_64-pc-windows-msvc`), comme la version
    officielle de fursonek.
11. **Workflow de build** (`.github/workflows/build.yml`, nouveau,
    propre à ce dépôt ; les workflows du projet d'origine ne sont pas
    repris) : à chaque push sur `main`, compilation MSVC sur
    `windows-latest` (`cargo build --release --locked -p smooth-shell`),
    puis test décisif `smooth.exe --version`, qui doit afficher
    exactement `Smooth 0.6.0-sw.3` — sinon le workflow échoue et
    aucune release n'est créée. Si le test passe et que la release
    `v0.6.0-sw.3` n'existe pas encore, le workflow la crée avec
    l'exécutable `Smooth-Windows-0_6_0-3.exe`, le zip source complet
    et leurs SHA-256 dans les notes. Aucune annonce externe.

## Build 0.6.0-sw.4 (widgets de bureau, masquage plein écran)

Mêmes coupures par défaut et même sortie de secours que la sw.3,
conservées intégralement. Version affichée `0.6.0-sw.4`.

12. **Réglage de masquage en plein écran** (`bar.hide_fullscreen`,
    activé par défaut ; Réglages → Barre) : la détection plein écran
    existait déjà en amont (fenêtre au premier plan couvrant l'écran,
    exclusions bureau/shell/Smooth) et la barre partait sans réglage.
    Désactivé, la barre reste visible sur une vidéo ou un jeu plein
    écran. L'état masqué à la main (Ctrl+Alt+B) reste séparé : la fin
    du plein écran ne réaffiche pas une barre masquée volontairement
    (logique pure `bar_away` dans `crates/core/src/widgets.rs`,
    testée).
13. **Widgets de bureau** (nouveau, `crates/shell/src/desk.rs`,
    config `[widgets]` dans `crates/core/src/widgets.rs`) : huit
    fenêtres posées sur le bureau, derrière les fenêtres normales,
    style verre assorti à la palette de la barre (thème clair/sombre,
    accent), déplaçables et redimensionnables à la souris, positions
    et tailles persistées dans `config.toml`, opacité réglable,
    verrouillage (Réglages ou clic droit), chaque widget activable
    dans Réglages → Widgets de bureau. Masqués en plein écran si le
    réglage du point 12 est actif. Les huit widgets : horloge et date ;
    météo ; calendrier du mois avec navigation et prochain rendez-vous
    du jour ; notes modifiables au clic, texte local uniquement ;
    état du PC (processeur, mémoire, disque, batterie) ; musique en
    cours avec précédent/lecture-pause/suivant ; raccourcis vers des
    applications ou dossiers (chemins configurés dans les Réglages,
    clic = ouvrir) ; photo au choix (chemin d'image configuré,
    recadrée pour remplir le widget).
14. **Sources de données réutilisées, aucun nouvel appel réseau** :
    météo Open-Meteo déjà présente en amont (ville choisie par
    l'utilisateur, GET HTTPS, coordonnées envoyées au service,
    rafraîchissement 30 min, échec = message discret) ; musique par
    les contrôles média Windows déjà utilisés par la pilule ; état du
    PC par l'échantillonneur existant (rafraîchissement 2 s quand le
    widget est affiché) et l'état batterie existant ; calendrier par
    les calendriers .ics déjà lus si l'utilisateur en a ajouté, sinon
    calendrier seul. Aucune télémétrie ajoutée.
15. **Textes** : nouvelles chaînes traduites en français
    (`crates/core/src/lang/fr.txt`) ; les autres catalogues contiennent
    ces clés en anglais (repli non traduit), comme au point 8.
16. **Tests ajoutés** : config widgets et `hide_fullscreen`
    (défauts depuis un ancien fichier, aller-retour TOML), logique
    `bar_away`, grille du calendrier, formatages de tailles
    (`crates/core/src/widgets.rs`, `config.rs`).

## Build 0.6.0-sw.5

17. **Correctif widgets invisibles** (`crates/shell/src/desk.rs`) : en
    sw.4, les widgets étaient renvoyés en bas de pile (`HWND_BOTTOM`) à
    chaque repaint, ce qui les plaçait derrière le bureau
    (Progman/WorkerW), donc derrière le fond d'écran : activés dans les
    Réglages, mais invisibles sur un PC réel. Ils sont maintenant
    placés juste sous la fenêtre d'application au premier plan, et
    leur ordre n'est pas touché quand le bureau est au premier plan :
    visibles sur le fond d'écran, derrière les fenêtres normales.
18. **Garde-fou positions** (`crates/core/src/widgets.rs`) : un widget
    dont la position enregistrée ne touche plus aucun écran (moniteur
    débranché) revient en haut à gauche de l'écran principal au lieu
    de rester perdu. Test `lost_widgets_come_back_into_view` ajouté.

## Build 0.6.0-sw.6

19. **Effet verre des widgets** (`crates/shell/src/desk.rs`) : le fond des
    widgets n'est plus une teinte plate mais le fond d'écran de l'écran
    concerné, flouté et découpé à la place du widget, sous la teinte du
    thème — le même principe que le mode verre « fond d'écran » de la
    barre. Intensité du flou réglable (Réglages → Widgets de bureau →
    Flou du verre, 0 = teinte plate). Le placement z-order de la sw.5
    est inchangé. Limite : ce n'est pas le flou en direct du compositeur
    (les fenêtres layered des widgets ne le permettent pas simplement) ;
    une fenêtre posée derrière un widget ne transparaît donc pas, seul
    le fond d'écran est flouté, rafraîchi quand il change.
20. **Personnalisation par widget** : opacité, couleur d'accent et taille
    du texte propres à chaque widget (en plus des réglages globaux),
    alignement aimanté sur une grille de 24 px pendant le déplacement
    (désactivable), menu clic droit par widget (verrouiller/déverrouiller,
    masquer ce widget, réinitialiser place et taille), dispositions
    prédéfinies (colonnes par défaut, colonne à gauche, coins, rangée en
    haut) calculées sur l'écran principal.
21. **Fonctions** : météo avec prévisions des jours suivants ; notes
    multiples (12 max) navigables dans le widget, couleur par note
    (l'ancienne note unique est migrée en première note, positions et
    réglages conservés) ; horloge 12/24 h, secondes, décalage de fuseau ;
    raccourcis avec icônes et sélecteur de fichier (le collage de chemin
    reste possible) ; photo par sélecteur de fichier et diaporama depuis
    un dossier (intervalle réglable) ; musique avec progression cliquable
    (si le lecteur l'autorise), temps écoulé/total et volume −/+ ;
    widget PC avec historique graphique processeur/mémoire.
22. **Tests ajoutés** : style par widget et migration des notes depuis une
    config sw.5, aimantation, dispositions, formats d'horloge, ligne de
    prévision (`crates/core/src/widgets.rs`).

23. **Largeur des panneaux** : chaque panneau qui s'ouvre depuis la
    barre a sa largeur réglable dans Réglages → Barre → Largeur des
    panneaux (musique/calendrier/notifications 456 px par défaut,
    bornes 320–720 ; Démarrer et recherche 640, 420–960, la recherche
    garde son élargissement proportionnel ; presse-papiers 800,
    480–1100 ; réglages rapides 384, 300–560 ; météo 400, 300–600 ;
    nouvelle version 440, 340–640). Section `[panels]` de
    `config.toml`, valeurs bornées à la lecture, défauts = tailles
    historiques : aucun changement visuel sans toucher aux curseurs.
    Le contenu s'adapte à la largeur (texte tronqué, contrôles média
    accessibles à 320 px). Tests : défauts, aller-retour config,
    bornes (`crates/core/src/config.rs`).

24. **Largeur des îlots dans la barre** : chaque îlot affiché dans la
    barre elle-même a une largeur maximale réglable dans Réglages →
    Barre → Largeur des îlots (section distincte de la largeur des
    panneaux de la sw.7, qui concerne ce qui s'ouvre au clic) :
    musique dans la barre 314 px par défaut (bornes 170–520, le titre
    se tronque, pochette et visualiseur restent), horloge/météo/état
    420 (200–560, abandonne dans l'ordre la météo, le pourcentage de
    batterie et la date, puis volume et batterie, l'horloge reste),
    applications 1200 (160–1400, moins d'icônes derrière le bouton
    « plus »), mémoire/processeur/disque/temps d'écran 200 (90–320),
    réseau/GitHub 260 (110–400), limites IA 240 (60–420), fond
    d'écran 84 (48–200), zone de notification 420 (80–640). Section
    `[islands]` de `config.toml`, valeurs bornées à la lecture,
    défauts = plus grandes largeurs historiques : aucun changement
    visuel sans toucher aux curseurs. Appliqué en direct dans la
    barre. Si même les îlots fixes dépassent l'écran, les plus larges
    cèdent en premier (plancher 120 px, contenu tronqué) pour que la
    rangée ne déborde jamais. Tests : défauts, aller-retour config,
    bornes, débordement (`crates/core/src/config.rs`,
    `crates/core/src/layout.rs`).

25. **Fond uni quand une fenêtre est maximisée** : une fenêtre
    maximisée s'arrête au-dessus de la bande réservée à la barre, donc
    le fond d'écran se voyait dans les espaces entre les îlots. Quand
    une fenêtre est maximisée sur l'écran de la barre, la bande derrière
    les îlots est maintenant peinte d'une couleur unie opaque (couleur
    `solid` du thème clair/sombre, pleine largeur, hauteur de la bande
    réservée) ; sur le bureau, rien ne change et le fond d'écran reste
    visible autour des îlots. Réglage Réglages → Barre → « Fond uni
    quand une fenêtre est maximisée », activé par défaut,
    `bar.solid_when_maximized` dans `config.toml` (ancien fichier sans
    la clé = activé). Détection par écran réutilisant la surveillance
    existante (`look_around`, toutes les 2 s et sur événement fenêtre) :
    fenêtre maximisée non réduite sur cet écran (`wins::maximized`,
    `IsZoomed`, classes du shell et processus propre exclus). Distinct
    du masquage plein écran : jeu/vidéo plein écran = barre masquée si
    le réglage est actif, fenêtre maximisée de travail = barre visible
    fond uni ; décision pure `solid_bar_back` testée
    (`crates/core/src/widgets.rs`).

26. **Première vague d'idées venues d'autres docks** (réimplémentation
    originale d'après les pages publiques de Glass Dock et de Yadokari,
    qui ne sont pas open source : aucun code, asset ou design repris) :
    - **Pastille du haut** : petite pastille en verre centrée en haut de
      l'écran principal, affichant minuteur, musique en cours, dernière
      copie (si l'historique du presse-papiers est activé), fichiers de
      l'étagère, ou l'heure. Clic pour agrandir et contrôles média /
      pause du minuteur, clic droit pour réduire. Affichage réglable
      (Réglages → Barre → Pastille du haut : souris en haut par défaut,
      toujours, jamais), elle part en plein écran. Les appels ne sont
      pas détectés en tant que tels : un appel ne s'y voit que si
      Windows le rapporte comme média.
    - **Recherche rapide** : raccourci global **Alt+Espace** par défaut
      ouvrant la recherche existante (applications, réglages Smooth et
      Windows, fichiers si activé, calcul, minuteur), modifiable par
      capture dans Réglages → Démarrer et recherche, désactivable, sans
      conflit possible avec les raccourcis de secours. Pas en mode essai
      ni en jeu.
    - **Hauteur de barre réglable** (Réglages → Barre, 34–52 px, défaut
      40, la pilule fait 6 px de plus, bande réservée et fond uni
      suivent).
    - **Force de la loupe réglable** (1,1–1,8, défaut 1,4 comme avant ;
      l'effet loupe lui-même existait déjà en amont).
    - **Aperçus de fenêtres désactivables** et **voyants micro/caméra
      désactivables** (les deux existaient déjà en amont, toujours
      activés par défaut ; détection micro/caméra par le registre
      Windows / le système audio, comme avant).
    Config ascendante sw.9, aucun compteur ni télémétrie ajouté.
    Restent pour les vagues suivantes : fonds animés, paroles plein
    écran, Alt+Tab en verre, notifications en verre, dossiers
    d'applications, batteries des périphériques, barre de menu du haut
    à modules, packs d'icônes, éventail de fenêtres, volume à la
    molette par application, partage téléphone par QR code, dock sur
    tous les écrans, icônes du bureau cachées.

## Build 0.6.0-sw.11

27. **Pastille du haut sans souris-en-haut** : le mode « souris en haut »
    de la sw.10 est retiré ; la pastille est éteinte par défaut, un
    ancien réglage `mouse-top` est migré vers éteint, et seul le mode
    « toujours » reste proposé dans les Réglages. Aucun encadré ne se
    déclenche plus quand la souris touche le haut de l'écran.
28. **Affichages d'actions personnalisables** (nouveau, section `[osd]`
    de `config.toml`, Réglages → Barre → Affichages d'actions) :
    volume, luminosité, lecture/pause et micro s'affichent dans une
    fenêtre en verre séparée, au style choisi par action — cercle qui
    se remplit avec pourcentage au centre (défaut volume et
    luminosité), arc, barre droite, pilule en verre (défaut musique et
    micro) ou minimal sans fond — avec position, taille, couleur
    d'accent et durée réglables, remplissage animé en douceur et
    bouton d'essai dans les Réglages. La pilule volume de la barre est
    remplacée par cet affichage ; rien ne s'affiche en jeu plein écran.
    Limite : aucun signal de micro coupé n'existe dans le code, l'état
    micro affiché est celui d'un programme qui commence ou arrête de
    l'utiliser.
29. **Passe de rendu lisse** : widgets, pastille et affichages
    d'actions dessinés en suréchantillonnage 2× puis réduits (formes
    anticrénelées, texte ClearType dessiné à taille réelle), coins
    arrondis en couverture progressive, couleurs translucides de la
    palette composées pixel par pixel sur le verre réel au lieu d'être
    peintes pleines, verre de fond d'écran interpolé au lieu
    d'échantillonné au plus proche ; icônes d'applications demandées
    en 128 px (la loupe dépassait la source de 64 px dès 125 %),
    pilule centrée aux hauteurs de barre extrêmes, fond uni maximisé
    en fondu, ombre tramée contre les bandes, pochette décodée
    jusqu'à 640 px, zoom de changement de page raccourci. Le reste du
    pipeline (Direct2D/DirectWrite, verre compositeur, miniatures
    DWM jamais agrandies) était déjà anticrénelé et inchangé.
    Config ascendante sw.10, aucun compteur ni télémétrie.

## Compilation

Compilé sous Windows (GitHub Actions, `windows-latest`) en MSVC :
`cargo build --release --locked -p smooth-shell` avec la toolchain
Rust stable `x86_64-pc-windows-msvc`, comme l'exécutable officiel.
La cross-compilation GNU depuis Linux utilisée pour les sw.1/sw.2
produisait un exécutable qui plantait avant `main` (`0xC0000005`) :
ne pas l'utiliser pour distribuer cette version.
