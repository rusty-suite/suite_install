# Changelog

Toutes les modifications notables de ce projet sont documentées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/)
et le projet respecte le [Versionnage sémantique](https://semver.org/lang/fr/) :
`MAJEUR.MINEUR.CORRECTIF`, tags Git `vX.Y.Z` identiques à la version de `Cargo.toml`.

## [Non publié]

## [0.13.1] - 2026-12-22

### Modifié
- Textes unifiés avec le reste de la suite : clés `section.cle` lues par la langue du kit (`t.t("…")`), fichiers de langue en sections ; la structure de 151 champs disparaît. Aucun texte ne change (1 092 textes des 7 langues vérifiés identiques). Test ajouté : chaque clé utilisée dans le code existe en anglais.

## [0.13.0] - 2026-12-22

### Modifié
- Les nouveaux programmes de la suite sont découverts tout seuls dès leur publication, sans mise à jour de l'installeur : la liste des dépôts de l'organisation est demandée à chaque lancement de façon conditionnelle (hors quota de GitHub quand elle n'a pas changé) et gardée sur le disque pour les moments où GitHub ne répond pas. La liste intégrée ne sert plus qu'au tout premier lancement hors ligne.

## [0.12.2] - 2026-12-22

### Ajouté
- Rusty Mockup (concepteur d'interfaces) dans la liste intégrée des programmes.

### Modifié
- Rusty Photo : les bibliothèques FFmpeg et le moteur carte graphique (ONNX Runtime) sont classés, comme ses modèles d'IA, en données retéléchargeables.

## [0.12.1] - 2026-12-19

### Ajouté
- Rusty Photo (éditeur d'images et investigation) dans la liste intégrée des programmes : proposé même quand la liste des dépôts de GitHub n'est pas disponible (limite de requêtes). Son dossier de modèles est classé comme données retéléchargeables.

## [0.12.0] - 2026-12-17

### Ajouté
- Linux sans droits d'administration : si le mot de passe administrateur est refusé, si le compte n'est pas autorisé ou si `pkexec` manque, le programme est installé dans le dossier de l'utilisateur (`~/.local/share/Programs/rusty-suite/`), avec son lanceur dans le menu, ses icônes et un lien `~/.local/bin/<programme>` pour le terminal. La désinstallation les retire aussi ; les mises à jour fonctionnent comme d'habitude.

## [0.11.1] - 2026-12-14

### Modifié
- Windows : plus aucun outil système lancé (PowerShell, `certutil`, `tasklist`, `taskkill`, `ie4uinit`). Raccourcis lus et écrits par l'objet COM du shell, certificats ajoutés par la CryptoAPI, programmes ouverts trouvés et fermés par l'API Windows (fermeture polie par `WM_CLOSE`, puis forcée). Ces lancements faisaient réagir les antivirus.
- Kit Rusty Suite v0.26.0.

## [0.11.0] - 2026-12-07

### Ajouté
- Rusty Checklist et Rusty Signature dans la liste intégrée des programmes (proposés même sans l'appel facultatif à l'API GitHub) ; leurs données sont reconnues à la désinstallation (projets de signatures gardés comme données importantes, modèles d'exemple et aperçu jetables).

## [0.10.1] - 2026-12-04

### Modifié
- Kit Rusty Suite v0.14.0 : la mise à jour automatique sous Linux installe le paquet .deb publié (le binaire brut n'est plus publié).

### Corrigé
- Linux : désinstaller un programme installé par son paquet `.deb` le retire par le gestionnaire de paquets (`apt-get remove`, droits demandés par le système) au lieu de supprimer un dossier.

## [0.10.0] - 2026-12-04

### Corrigé
- **Windows : le paquet Linux `.deb` pouvait être choisi à la place du programme** (nom contenant « amd64 ») depuis l'ajout des paquets aux releases : seul le binaire Windows est installé.

### Ajouté
- Linux : installation par le **paquet .deb** (lanceur du menu et icône compris), avec les droits demandés par le système.
- Linux : le logo du programme s'affiche dans le dock et la barre des tâches (identifiant d'application = lanceur du paquet), icône fournie dans toutes les tailles.
- Les programmes serveur (`*_server`) ne sont jamais proposés : ils s'installent et s'administrent à part.

### Modifié
- Kit Rusty Suite v0.13.0 (mise à jour Linux par le paquet .deb).

## [0.9.1] - 2026-12-03

### Corrigé
- Le choix « Raccourcis lors d'une mise à jour » ne déborde plus sur le libellé à gauche : le texte affiché est tronqué (« … ») et reste complet au survol et dans la liste.

## [0.9.0] - 2026-12-03

### Ajouté
- Avant une mise à jour, les programmes concernés qui sont **déjà ouverts** sont détectés : « Fermer et mettre à jour » (fermeture propre, puis forcée s'ils ne répondent pas), « Ignorer » (la nouvelle version s'applique au prochain démarrage) ou « Annuler ».

### Modifié
- Messages d'erreur (chargement, installation) affichés dans une zone encadrée, en entier, à la ligne, sélectionnables, avec un bouton « Copier ».

## [0.8.3] - 2026-12-01

### Corrigé
- Raccourcis rangés dans un dossier au nom accentué (« Téléchargements »…) : chemin exact conservé, ils sont retrouvés et mis à jour.

## [0.8.2] - 2026-12-01

### Corrigé
- Version Linux : la 0.8.1 n'avait pas pu être compilée pour Linux ; corrections de la 0.8.1 (raccourcis déplacés et anciens emplacements) désormais aussi sous Linux.

## [0.8.1] - 2026-12-01

### Corrigé
- Raccourcis existants mieux détectés : bureaux de l'utilisateur, public et OneDrive, menus Démarrer de l'utilisateur et commun, barre des tâches et lancement rapide, sous-dossiers compris.
- Un raccourci qui vise un ancien emplacement ou un ancien nom du programme (programme déplacé, ancien nom comme better_ssh) est reconnu et refait vers le nouvel exécutable là où il se trouve, au lieu d'en créer un second ; une copie portable qui existe ailleurs n'est jamais touchée.
- Un raccourci rangé ailleurs que sur le bureau (dossier personnel, barre des tâches…) compte comme déjà présent : plus de raccourci recréé en double sur le bureau.

### Modifié
- Kit rusty_kit v0.7.3 : une relance rapide juste après une mise à jour ne fait plus restaurer l'ancienne version.

## [0.8.0] - 2026-11-30

### Modifié
- Recherche des mises à jour à chaque démarrage (et non plus une fois par jour) : une nouvelle version est proposée dès le lancement suivant (kit rusty_kit v0.7.0).

### Ajouté
- Détection des programmes qui ne sont pas à jour : bandeau « N programme(s) à mettre à jour »
  avec le bouton « Tout mettre à jour », ou « Tous vos programmes sont à jour ».
- Raccourcis retrouvés par le programme qu'ils ouvrent, même déplacés ou renommés (dossier du
  bureau, barre des tâches, menu Démarrer) : plus de nouveau raccourci sur le bureau quand il
  a été rangé ailleurs ; leur icône est mise à jour là où ils sont, et la désinstallation les
  supprime aussi.
- Réglage « Raccourcis lors d'une mise à jour » : mettre à jour ceux qui existent (par
  défaut), ajouter seulement ceux qui manquent, recréer sur le bureau / dans Démarrer, ou
  ne pas y toucher ; mémorisé.
- Liste séparée en « Programmes installés » et « Autres programmes disponibles » (à activer
  selon vos besoins).

### Modifié
- Seules les mises à jour sont présélectionnées (tout, lors d'une première installation).
- Comparaison numérique des versions : une version installée plus récente n'est plus
  proposée comme mise à jour.

## [0.7.1] - 2026-11-30

### Modifié
- Mise à jour : animation de travail pendant le téléchargement et l'installation, fenêtre maintenue ouverte (kit rusty_kit v0.6.0).

## [0.7.0] - 2026-11-30

### Ajouté
- Rusty PDF dans la liste des programmes (sa bibliothèque PDFium est reconnue comme donnée sans importance à la désinstallation).

## [0.6.0] - 2026-11-30

### Corrigé
- Kit rusty_kit v0.5.1 : un fichier de réglages illisible est sauvegardé avant d'être remplacé.
- Désinstallation : la clé locale `local.key` de rusty_bssh (mots de passe d'un profil non verrouillé) compte parmi les données importantes.

### Ajouté
- Désinstallation : les données de chaque programme sont classées en « importantes » (coffres et profils
  SSH, mots de passe enregistrés, certificats et coffres de signature, comptes et partages, profils réseau,
  bibliothèque et styles QR, profils de vérification), « réglages/historique » (listés, faible importance)
  et « jetables » (journaux, caches, sauvegardes de mise à jour, outils téléchargés). Les 9 programmes de la
  suite sont couverts, anciens noms (`better_ssh`, `betterssh`, `hash_checker`) compris.
- Le dialogue n'apparaît que si un programme a des données importantes ou des réglages : sinon le jetable
  est supprimé en silence. Il liste chaque donnée avec sa description et sa taille, les données
  importantes étant signalées par une icône d'avertissement.
- Plusieurs programmes à la fois : un seul dialogue avec un choix Conserver / Supprimer par programme et
  « Tout conserver » / « Tout supprimer » (appliquer à toutes).

### Modifié
- Choix « Conserver les données importantes » (par défaut) : les données jetables sont tout de même
  supprimées avec le programme ; « Tout supprimer » envoie tout à la corbeille.
- Les chemins inconnus d'un dossier de données sont traités comme importants (jamais supprimés sans demander).

## [0.5.1] - 2026-11-29

### Ajouté
- Désinstallation : si le programme a laissé des données (dossier portable `<nom>-data`, profil
  `rusty-suite/<nom>`, anciens noms connus), un dialogue les liste avec leur taille et propose
  « Supprimer aussi ces données » ou « Conserver les données » (par défaut), ou d'annuler. La
  suppression passe par la corbeille quand c'est possible, sinon elle est définitive (indiqué).
  Seuls les dossiers listés sont touchés ; liens symboliques et jonctions sortant des dossiers sont refusés.

### Modifié
- La désinstallation conserve désormais les données de l'utilisateur par défaut (avant : tout était supprimé).

### Corrigé
- Raccourcis du bureau et du menu Démarrer qui gardaient l'ancienne icône après une mise à jour :
  l'icône est écrite explicitement (`exécutable,0`) à l'installation et à la mise à jour, puis
  le shell est prévenu (`SHChangeNotify`, `ie4uinit -show` en dernier recours). Au démarrage,
  l'installeur corrige aussi les programmes déjà installés. Seuls les raccourcis créés par
  l'installeur (cible = exécutable du programme) sont modifiés.

## [0.5.0] - 2026-11-29

### Modifié
- Plus aucun dossier créé à côté de l'exécutable : réglages, langues, journal et
  sauvegarde de mise à jour vont dans le profil (`%LOCALAPPDATA%\rusty-suite\suite_install`
  ou `~/.local/share/rusty-suite/suite_install`) ; les téléchargements vont dans un dossier
  temporaire supprimé à la fermeture (restes d'une exécution interrompue nettoyés au démarrage).
- L'ancien dossier `suite_install-data` est migré puis supprimé.
- Requêtes GitHub : liste des programmes intégrée (au plus un appel d'API facultatif), dernière
  version par redirection web, fichiers et sommes SHA-256 via `releases/download`, langues via
  raw.githubusercontent ; chaque adresse n'est interrogée qu'une fois par exécution.
- rusty_kit passé en v0.5.0 (vérification de mise à jour de l'installeur sans API, au plus une
  fois par 24 h ; le logo laisse voir le résultat du chargement).

### Corrigé
- Installations qui échouaient à cause de la limite de 60 requêtes/heure de l'API GitHub.
- Limite atteinte : message clair (réessayer plus tard), les programmes déjà vérifiés restent installables.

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
