# Smooth Windows — version de Damien

Version **0.6.0-damien.2**, basée sur [Smooth de fursonek](https://github.com/fursonek/smooth)
(version officielle 0.6.0) : une barre des tâches et un menu Démarrer
flottants pour Windows 11, compilée ici avec les fonctions sensibles coupées
par défaut et une **sortie de secours** pour repasser à Windows normal en
un geste.

Logiciel libre sous licence **GPL-3.0** (voir `LICENSE`), attribution à
l'auteur d'origine conservée. La liste exacte des modifications par rapport
à Smooth 0.6.0 est dans [`MODIFICATIONS.md`](MODIFICATIONS.md).

> État : cette version n'a pas encore été testée sur un PC réel. Le premier
> test se fait en mode essai `--try` (voir plus bas). L'exécutable n'est pas
> signé : Defender ou SmartScreen peut afficher un avertissement, comme
> pour la version officielle.

## Télécharger

La release **v0.6.0-damien.2** contient :

- `Smooth-Damien-0_6_0-2.exe` — l'exécutable Windows 64 bits
  (3 443 712 octets)
  SHA-256 : `c9c842c62608d84bc1936c7c7b7eb438775d8d6dbacd5acb7853c0b484de5b6f`
- `Smooth-Damien-0_6_0-2-source.zip` — le code source complet de cette
  version (5 001 906 octets)
  SHA-256 : `d5777f2ff8a0671cb1774d717e4473d100f958398167ae75d4a1c6180eea68bd`

Vérifier l'exécutable avant de le lancer, dans PowerShell, dans le dossier
où il se trouve :

```powershell
Get-FileHash .\Smooth-Damien-0_6_0-2.exe -Algorithm SHA256
```

Le résultat doit être exactement le hash ci-dessus.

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
.\Smooth-Damien-0_6_0-2.exe --back-to-windows   # quitter + barre Windows
.\Smooth-Damien-0_6_0-2.exe --quit              # quitter seulement
.\Smooth-Damien-0_6_0-2.exe --restore           # barre Windows seulement
.\Smooth-Damien-0_6_0-2.exe --uninstall         # désinstaller (confirmation)
```

## Premier lancement : mode essai

Ne pas double-cliquer directement la première fois. Lancer en **mode
essai** : la barre Windows reste visible, aucune touche n'est interceptée,
rien n'est installé.

```powershell
.\Smooth-Damien-0_6_0-2.exe --try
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

Ce dépôt contient le code source de la version 0.6.0-damien.2 (Rust,
GPL-3.0). Les workflows GitHub Actions du projet d'origine n'y sont pas
repris : son workflow de release créerait une release en double et son
annonce Discord n'a pas lieu d'être ici. Le zip source de la release
contient l'arbre complet tel qu'il a servi à compiler l'exécutable.

Projet d'origine : https://github.com/fursonek/smooth — merci à fursonek.
