# Smooth Windows

Version **0.6.0-sw.3**, basée sur [Smooth de fursonek](https://github.com/fursonek/smooth)
(version officielle 0.6.0) : une barre des tâches et un menu Démarrer
flottants pour Windows 11, compilée ici avec les fonctions sensibles coupées
par défaut et une **sortie de secours** pour repasser à Windows normal en
un geste.

Logiciel libre sous licence **GPL-3.0** (voir `LICENSE`), attribution à
l'auteur d'origine conservée. La liste exacte des modifications par rapport
à Smooth 0.6.0 est dans [`MODIFICATIONS.md`](MODIFICATIONS.md).

> État : la 0.6.0-sw.3 corrige le crash au démarrage des builds
> précédentes (compilées en GNU, elles se fermaient avant même de
> démarrer : ne pas utiliser les 0.6.0-sw.1 / sw.2). Elle est compilée
> en MSVC, comme la version officielle, et le workflow de build vérifie
> que `smooth.exe --version` affiche bien `Smooth 0.6.0-sw.3` avant de
> publier la release. Elle n'a pas encore été testée sur un PC réel. Le premier
> test se fait en mode essai `--try` (voir plus bas). L'exécutable n'est pas
> signé : Defender ou SmartScreen peut afficher un avertissement, comme
> pour la version officielle.

## Télécharger

La release **v0.6.0-sw.3** contient :

- `Smooth-Windows-0_6_0-3.exe` — l'exécutable Windows 64 bits,
  compilé en MSVC sous Windows (GitHub Actions), comme la version
  officielle.
- `Smooth-Windows-0_6_0-3-source.zip` — le code source complet de cette
  version, tel qu'il a servi à compiler l'exécutable.

La taille et le SHA-256 de chaque fichier sont indiqués dans les notes
de la release v0.6.0-sw.3. Vérifier l'exécutable avant de le lancer,
dans PowerShell, dans le dossier où il se trouve :

```powershell
Get-FileHash .\Smooth-Windows-0_6_0-3.exe -Algorithm SHA256
```

Le résultat doit être exactement le hash indiqué dans les notes de la
release.

## Sortie de secours

Dans les Réglages, onglet **« Secours / Retour à Windows »** :

- **Repasser à Windows** : la barre Windows revient et Smooth se ferme
  proprement.
- **Masquer/Afficher la barre Smooth** sans quitter.
- **Créer** les raccourcis Bureau « Retour à Windows normal » (marche même
  si la barre Smooth ne répond plus) et « Relancer Smooth ». Ils pointent
  sur l'endroit où se trouve l'exe au moment de la création : si l'exe est
  déplacé ou installé avec `--install`, les recréer depuis les Réglages.
- **Désinstaller complètement**, avec confirmation.

Raccourcis clavier de secours, modifiables dans ce même onglet
(**Modifier**, puis appuyer sur la nouvelle combinaison, Échap annule ;
**Par défaut** rétablit) :

- **Ctrl+Alt+W** : retour à Windows normal.
- **Ctrl+Alt+B** : masquer/afficher la barre Smooth.

Ils marchent barre masquée, panneau ouvert ou en jeu, et aucune touche
n'est journalisée. En mode essai `--try`, aucune touche n'est prise : ces
raccourcis y sont inactifs, mais on peut déjà les changer.

Sorties en ligne de commande :

```powershell
.\Smooth-Windows-0_6_0-3.exe --back-to-windows   # quitter + barre Windows
.\Smooth-Windows-0_6_0-3.exe --quit              # quitter seulement
.\Smooth-Windows-0_6_0-3.exe --restore           # barre Windows seulement
.\Smooth-Windows-0_6_0-3.exe --uninstall         # désinstaller (confirmation)
```

## Premier lancement : mode essai

Ne pas double-cliquer directement la première fois. Lancer en **mode
essai** : la barre Windows reste visible, aucune touche n'est interceptée,
rien n'est installé.

```powershell
.\Smooth-Windows-0_6_0-3.exe --try
```

1. Écran de bienvenue : laisser « Start with Windows » éteint.
2. Réglages → **Secours / Retour à Windows** → **Créer** les raccourcis
   Bureau, tester Masquer/Afficher.
3. Quitter par **Repasser à Windows** ou le raccourci Bureau, et vérifier
   que la barre Windows est intacte.
4. Mode complet seulement ensuite, en lançant l'exe sans `--try`.
   `--install` seulement quand le mode complet marche bien.

## Fonctions coupées par défaut

Toutes se réactivent dans les Réglages, une par une :

| Fonction | État par défaut |
|---|---|
| Historique du presse-papiers | Coupé |
| Notifications (panneau + pilule) | Coupées, rien n'est lu |
| Codes de connexion depuis les notifications | Coupés |
| Limites IA (Claude, Codex, T3) | Coupées, aucun fichier local lu |
| Vérification automatique des mises à jour | Coupée |
| Démarrage avec Windows | Éteint |

**Ne pas activer les mises à jour automatiques** : une mise à jour depuis
le dépôt officiel remplacerait cette version par la version officielle,
sans les coupures ci-dessus ni la sortie de secours. Une nouvelle version
se prépare ici, à partir du code officiel, avec les mêmes réglages.

## Code source

Ce dépôt contient le code source de la version 0.6.0-sw.3 (Rust,
GPL-3.0). Le workflow `.github/workflows/build.yml` compile
l'exécutable en MSVC sur `windows-latest`, vérifie `--version`, puis
crée la release v0.6.0-sw.3 si elle n'existe pas encore. Les workflows
du projet d'origine (release en double, annonce Discord) ne sont pas
repris. Le zip source de la release contient l'arbre complet tel qu'il
a servi à compiler l'exécutable.

Projet d'origine : https://github.com/fursonek/smooth — merci à fursonek.
