# Changelog

Toutes les modifications notables de ce projet sont documentées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Versionnage sémantique](https://semver.org/lang/fr/) :
`MAJEUR.MINEUR.CORRECTIF`, tags Git `vX.Y.Z` identiques à la version de `Cargo.toml`.

## [Non publié]

## [0.4.1] - 2026-11-29

### Modifié
- Kit rusty_kit passé en v0.4.0.

### Corrigé
- Après une mise à jour, la nouvelle version se relance correctement (rusty_kit v0.4.0).

## [0.4.0] - 2026-11-28

### Ajouté
- Interface selon la charte Rusty Suite (rusty_kit) : en-tête avec logo, bouton Langue
  et Paramètres, barre d'état (réseau, langues, mise à jour), sliders à 2 positions,
  barre de progression avec étapes.
- Nouveaux logos de la suite (fenêtre, exécutable).
- Mise à jour de l'installeur lui-même, vérifiée (SHA-256), avec retour arrière.
- La langue choisie est écrite dans les réglages de chaque programme installé.
- Message clair quand la limite d'appels de l'API GitHub est atteinte.

### Modifié
- Seuls les programmes installables ou déjà installés sont listés.
- Bilan de fin exact : « Terminé avec des erreurs » et nombre de réussites / d'échecs
  si une installation échoue.
- Fenêtre centrée de 560 pt de haut (écran 1080p à 150 %).
- Textes sans coches ni emoji décoratifs.

### Supprimé
- Ancienne animation WebP et capture d'écran inutilisée.

## [0.3.0] - 2026-11-28

### Modifié
- Licence : GNU GPL v3 ou ultérieure (`GPL-3.0-or-later`), fichier `LICENSE` ajouté.
  L'installeur devient un logiciel libre, utilisable par tous.
- L'écran « Contrat de licence utilisateur final » devient « Licence et conditions
  d'utilisation » (4 langues) : il présente la GPL et retire les clauses qui la
  contredisaient (redistribution / modification interdites, restriction d'usage).

## [0.2.2] - 2026-11-26

### Corrigé
- Statuts d'installation (certificat, raccourcis, désinstallation) et erreurs de
  téléchargement (connexion, HTTP, lecture, taille, SHA-256) affichés dans la langue choisie.

### Modifié
- La configuration locale `.claude/` n'est plus suivie par git.

## [0.2.1] - 2026-11-26

### Corrigé
- Le logo animé pendant l'installation laissait encore des traces en cascade :
  les frames du fichier WebP étaient fusionnées les unes sur les autres.
  Chaque frame remplace maintenant entièrement la précédente.

## [0.2.0] - 2026-11-26

### Ajouté
- Vérification au chargement qu'une release est réellement disponible :
  release publiée, binaire Windows présent et non vide, lien de téléchargement joignable.
- Message dédié lorsqu'aucun programme n'a de release disponible (EN, FR, DE, IT).
- Tests automatisés : sliders, sélection d'asset, vérification des releases, animation.
- Binaire Linux x86_64 publié avec la release.

### Modifié
- Les programmes sans release installable sont masqués de l'onglet Installer
  (ils restent désinstallables s'ils sont déjà installés).
- Les releases stables sont préférées aux pré-releases.
- Le User-Agent HTTP reprend automatiquement la version du paquet.

### Corrigé
- Les sliders des cartes de programme ne réagissaient pas au clic.
- Le logo animé pendant l'installation semblait se dupliquer / s'empiler.
- Compilation Linux : suppression de code mort qui faisait planter `rustc` 1.94.1.

## [0.1.0] - 2026-04-28

Première pré-release publique (tag historique `Win_&_Linux`).

[Non publié]: https://github.com/rusty-suite/suite_install/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/rusty-suite/suite_install/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/rusty-suite/suite_install/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/rusty-suite/suite_install/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/rusty-suite/suite_install/compare/Win_%26_Linux...v0.2.0
[0.1.0]: https://github.com/rusty-suite/suite_install/releases/tag/Win_%26_Linux
