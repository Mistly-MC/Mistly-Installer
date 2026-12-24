//  ███╗   ███╗██╗███████╗████████╗██╗     ██╗   ██╗
//  ████╗ ████║██║██╔════╝╚══██╔══╝██║     ╚██╗ ██╔╝
//  ██╔████╔██║██║███████╗   ██║   ██║      ╚████╔╝
//  ██║╚██╔╝██║██║╚════██║   ██║   ██║       ╚██╔╝
//  ██║ ╚═╝ ██║██║███████║   ██║   ███████╗   ██║
//  ╚═╝     ╚═╝╚═╝╚══════╝   ╚═╝   ╚══════╝   ╚═╝
//
//  Mistly Launcher · https://mistly.cc
//  Code : https://github.com/Mistly-MC/Mistly-Installer
//  Discord : https://discord.mistly.cc
//  Contact : hi@mistly.cc
//  Misty License 1.0 : free to use, modify and share, not to sell (LICENSE.txt)
//
//! Reprise des réglages d'un autre launcher (diapositive « Importer ») : Lunar Client, Feather
//! Client, LabyMod, Modrinth App, CurseForge et Prism Launcher. Rien n'est modifié chez eux : leurs
//! fichiers sont lus, puis copiés dans le dossier du jeu de Mistly (`<données>/game`, celui du jeu
//! rapide, d'où le launcher les partage avec ses profils, voir Mistly-Launcher
//! `contenu/partage.rs`).
//!
//! Ce qui est repris, au choix :
//! - les options du jeu (touches, graphismes, son) : le `options.txt` le plus récent du launcher
//!   choisi (et ceux d'OptiFine et des shaders à côté de lui). Celui de Mistly, s'il existe, est
//!   gardé en `options.txt.avant-import` ;
//! - la liste des serveurs : ceux de tous ses dossiers de jeu, ajoutés à celle de Mistly sans
//!   doublon (les autres champs de servers.dat sont gardés tels quels) ;
//! - les packs de ressources et de shaders : ceux qui n'ont pas déjà le même nom chez Mistly.
//!
//! Lunar, Feather et LabyMod jouent par défaut dans le .minecraft du launcher officiel : c'est là
//! que sont leurs options et leurs serveurs (plus leurs propres dossiers de profils s'ils en ont).
//! Modrinth, CurseForge et Prism ont un dossier par instance : toutes sont lues.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const OPTIONS: &str = "options.txt";
/// Options d'OptiFine et des shaders, reprises avec le options.txt à côté duquel elles sont.
const OPTIONS_EN_PLUS: &[&str] = &["optionsof.txt", "optionsshaders.txt"];
const SERVEURS: &str = "servers.dat";
const PACKS: &[&str] = &["resourcepacks", "shaderpacks"];
/// Dossiers jamais parcourus en cherchant les dossiers de jeu (gros, et sans options dedans).
const IGNORES: &[&str] = &[
    "saves",
    "mods",
    "libraries",
    "versions",
    "assets",
    "resourcepacks",
    "shaderpacks",
    "screenshots",
    "logs",
    "crash-reports",
    "config",
    "cache",
    "jre",
    "runtime",
    "natives",
];
/// Profondeur de la recherche des dossiers de jeu sous une racine : instances/<nom>/.minecraft.
const PROFONDEUR: usize = 3;

/// Un launcher trouvé sur ce PC, et ses dossiers de jeu (ceux qui ont des options ou des serveurs).
#[derive(Clone, Debug)]
pub struct Source {
    pub nom: &'static str,
    pub dossiers: Vec<PathBuf>,
}

/// Ce que le joueur veut reprendre.
#[derive(Clone, Copy, Debug)]
pub struct Choix {
    pub options: bool,
    pub serveurs: bool,
    pub packs: bool,
}

/// Où chercher un launcher : présent si l'un des `reperes` existe ; ses dossiers de jeu sont
/// cherchés sous les `racines`.
struct Lanceur {
    nom: &'static str,
    reperes: Vec<PathBuf>,
    racines: Vec<PathBuf>,
}

/// Le .minecraft du launcher officiel (%APPDATA%\.minecraft, ~/.minecraft sous Linux,
/// ~/Library/Application Support/minecraft sous macOS).
fn minecraft_officiel() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return dirs::data_dir().map(|d| d.join("minecraft"));
    #[cfg(windows)]
    let base = dirs::data_dir();
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = dirs::home_dir();
    #[cfg(not(target_os = "macos"))]
    base.map(|d| d.join(".minecraft"))
}

/// Les dossiers d'instances de Prism : `InstanceDir` de prismlauncher.cfg s'il a été changé
/// (relatif au dossier de Prism ou absolu), sinon `instances`.
fn instances_prism(dossier: &Path) -> PathBuf {
    let reglage = fs::read_to_string(dossier.join("prismlauncher.cfg"))
        .ok()
        .and_then(|cfg| {
            cfg.lines()
                .find_map(|l| l.strip_prefix("InstanceDir="))
                .map(|v| v.trim().trim_matches('"').to_string())
        })
        .filter(|v| !v.is_empty());
    match reglage {
        Some(v) if Path::new(&v).is_absolute() => PathBuf::from(v),
        Some(v) => dossier.join(v),
        None => dossier.join("instances"),
    }
}

fn lanceurs() -> Vec<Lanceur> {
    let maison = dirs::home_dir().unwrap_or_default();
    // %APPDATA% (Roaming) sous Windows, ~/.local/share sous Linux, ~/Library/Application Support
    // sous macOS
    let donnees = dirs::data_dir().unwrap_or_default();
    let officiel = minecraft_officiel();
    let avec_officiel = |mut racines: Vec<PathBuf>| {
        racines.extend(officiel.clone());
        racines
    };
    let feather = if cfg!(any(windows, target_os = "macos")) {
        donnees.join(".feather")
    } else {
        maison.join(".feather")
    };
    // macOS : l'application CurseForge met ses instances dans Documents
    let curseforge = if cfg!(target_os = "macos") {
        maison.join("Documents")
    } else {
        maison.clone()
    }
    .join("curseforge")
    .join("minecraft");
    let prism = [
        donnees.join("PrismLauncher"),
        maison.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"),
    ];
    vec![
        Lanceur {
            nom: "Lunar Client",
            reperes: vec![maison.join(".lunarclient")],
            racines: avec_officiel(vec![maison.join(".lunarclient").join("profiles")]),
        },
        Lanceur {
            nom: "Feather Client",
            reperes: vec![feather.clone()],
            racines: avec_officiel(vec![feather]),
        },
        Lanceur {
            nom: "LabyMod",
            reperes: officiel
                .iter()
                .flat_map(|o| [o.join("labymod-neo"), o.join("LabyMod")])
                .chain([
                    donnees.join("LabyMod Launcher"),
                    donnees.join("labymod-launcher"),
                ])
                .collect(),
            racines: avec_officiel(Vec::new()),
        },
        Lanceur {
            nom: "Modrinth App",
            reperes: vec![
                donnees.join("ModrinthApp"),
                donnees.join("com.modrinth.theseus"),
            ],
            racines: vec![
                donnees.join("ModrinthApp").join("profiles"),
                donnees.join("com.modrinth.theseus").join("profiles"),
            ],
        },
        Lanceur {
            nom: "CurseForge",
            reperes: vec![curseforge.clone()],
            racines: vec![curseforge.join("Instances")],
        },
        Lanceur {
            nom: "Prism Launcher",
            reperes: prism.to_vec(),
            racines: prism.iter().map(|d| instances_prism(d)).collect(),
        },
    ]
}

/// Un dossier de jeu : il a des options ou une liste de serveurs.
fn est_dossier_de_jeu(d: &Path) -> bool {
    d.join(OPTIONS).is_file() || d.join(SERVEURS).is_file()
}

/// Les dossiers de jeu sous `racine` (elle comprise), jusqu'à `profondeur` niveaux.
fn chercher(racine: &Path, profondeur: usize, trouves: &mut Vec<PathBuf>) {
    if est_dossier_de_jeu(racine) {
        trouves.push(racine.to_path_buf());
        return;
    }
    if profondeur == 0 {
        return;
    }
    let Ok(entrees) = fs::read_dir(racine) else {
        return;
    };
    for entree in entrees.flatten() {
        let Ok(type_) = entree.file_type() else {
            continue;
        };
        let nom = entree.file_name();
        let nom = nom.to_string_lossy();
        if type_.is_dir() && !IGNORES.contains(&nom.as_ref()) {
            chercher(&entree.path(), profondeur - 1, trouves);
        }
    }
}

/// Les launchers trouvés, dans l'ordre de la diapositive. `exclu` : le dossier de jeu de Mistly
/// (jamais repris sur lui-même).
pub fn trouver(exclu: &Path) -> Vec<Source> {
    trouver_parmi(lanceurs(), exclu)
}

fn trouver_parmi(lanceurs: Vec<Lanceur>, exclu: &Path) -> Vec<Source> {
    let exclu = fs::canonicalize(exclu).unwrap_or_else(|_| exclu.to_path_buf());
    lanceurs
        .into_iter()
        .filter(|l| l.reperes.iter().any(|r| r.exists()))
        .filter_map(|l| {
            let mut dossiers = Vec::new();
            for racine in &l.racines {
                chercher(racine, PROFONDEUR, &mut dossiers);
            }
            let mut vus = Vec::new();
            dossiers.retain(|d| {
                let reel = fs::canonicalize(d).unwrap_or_else(|_| d.clone());
                let garder = reel != exclu && !vus.contains(&reel);
                vus.push(reel);
                garder
            });
            (!dossiers.is_empty()).then_some(Source {
                nom: l.nom,
                dossiers,
            })
        })
        .collect()
}

fn date(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Reprend de `source` ce que `choix` demande, dans `jeu` (le dossier du jeu de Mistly). Chaque
/// partie est faite à part : une qui échoue n'empêche pas les autres. Renvoie le nombre de
/// fichiers repris.
pub fn importer(source: &Source, choix: Choix, jeu: &Path) -> usize {
    if fs::create_dir_all(jeu).is_err() {
        return 0;
    }
    let mut repris = 0;
    if choix.options {
        repris += importer_options(&source.dossiers, jeu);
    }
    if choix.serveurs && importer_serveurs(&source.dossiers, jeu) {
        repris += 1;
    }
    if choix.packs {
        repris += importer_packs(&source.dossiers, jeu);
    }
    repris
}

/// Le options.txt le plus récent, avec ceux d'OptiFine et des shaders du même dossier.
fn importer_options(dossiers: &[PathBuf], jeu: &Path) -> usize {
    let Some(source) = dossiers
        .iter()
        .filter(|d| d.join(OPTIONS).is_file())
        .max_by_key(|d| date(&d.join(OPTIONS)))
    else {
        return 0;
    };
    let mut repris = 0;
    for nom in std::iter::once(&OPTIONS).chain(OPTIONS_EN_PLUS) {
        let depuis = source.join(nom);
        if !depuis.is_file() {
            continue;
        }
        let vers = jeu.join(nom);
        if vers.is_file() {
            let _ = fs::copy(&vers, jeu.join(format!("{nom}.avant-import")));
        }
        if fs::copy(&depuis, &vers).is_ok() {
            repris += 1;
        }
    }
    repris
}

/// Les serveurs de tous les dossiers (le plus récent d'abord), ajoutés à ceux de Mistly.
fn importer_serveurs(dossiers: &[PathBuf], jeu: &Path) -> bool {
    let mut fichiers: Vec<PathBuf> = dossiers
        .iter()
        .map(|d| d.join(SERVEURS))
        .filter(|f| f.is_file())
        .collect();
    fichiers.sort_by_key(|f| std::cmp::Reverse(date(f)));
    let cible = jeu.join(SERVEURS);
    let mut liste = fs::read(&cible).ok();
    let avant = liste.clone();
    for fichier in fichiers {
        let Ok(octets) = fs::read(&fichier) else {
            continue;
        };
        liste = match liste {
            // un fichier illisible est passé : la liste reste celle d'avant
            Some(actuelle) => Some(nbt::fusionner_serveurs(&actuelle, &octets).unwrap_or(actuelle)),
            None => nbt::fusionner_serveurs(&octets, &nbt::vide()),
        };
    }
    match liste {
        Some(liste) if Some(&liste) != avant.as_ref() => {
            let temporaire = jeu.join(format!("{SERVEURS}.import"));
            fs::write(&temporaire, &liste).is_ok() && fs::rename(&temporaire, &cible).is_ok()
        }
        _ => false,
    }
}

/// Les packs de ressources et de shaders qui n'existent pas déjà chez Mistly (même nom).
fn importer_packs(dossiers: &[PathBuf], jeu: &Path) -> usize {
    let mut repris = 0;
    for genre in PACKS {
        let cible = jeu.join(genre);
        for dossier in dossiers {
            let Ok(entrees) = fs::read_dir(dossier.join(genre)) else {
                continue;
            };
            for entree in entrees.flatten() {
                let vers = cible.join(entree.file_name());
                if vers.exists() || fs::create_dir_all(&cible).is_err() {
                    continue;
                }
                if copier(&entree.path(), &vers).is_ok() {
                    repris += 1;
                } else {
                    // à moitié copié : retiré, pour qu'un pack abîmé ne reste pas
                    let _ = fs::remove_dir_all(&vers).or_else(|_| fs::remove_file(&vers));
                }
            }
        }
    }
    repris
}

/// Copie un fichier, ou un dossier et tout son contenu (les liens sont passés).
fn copier(depuis: &Path, vers: &Path) -> std::io::Result<()> {
    let type_ = fs::symlink_metadata(depuis)?.file_type();
    if type_.is_file() {
        fs::copy(depuis, vers).map(drop)
    } else if type_.is_dir() {
        fs::create_dir_all(vers)?;
        for entree in fs::read_dir(depuis)?.flatten() {
            copier(&entree.path(), &vers.join(entree.file_name()))?;
        }
        Ok(())
    } else {
        Ok(())
    }
}

/// Lecture minimale du format NBT (non compressé, comme servers.dat) : juste ce qu'il faut pour
/// fusionner deux listes de serveurs sans rien perdre des autres champs. Copie de celle du
/// launcher (Mistly-Launcher, `contenu/partage.rs`).
mod nbt {
    const FIN: u8 = 0;
    const LISTE: u8 = 9;
    const COMPOSE: u8 = 10;
    const CHAINE: u8 = 8;

    struct Lecteur<'a> {
        d: &'a [u8],
        p: usize,
    }

    impl Lecteur<'_> {
        fn octets(&mut self, n: usize) -> Option<&[u8]> {
            let fin = self.p.checked_add(n)?;
            let tranche = self.d.get(self.p..fin)?;
            self.p = fin;
            Some(tranche)
        }
        fn u8(&mut self) -> Option<u8> {
            self.octets(1).map(|o| o[0])
        }
        fn u16(&mut self) -> Option<u16> {
            self.octets(2).map(|o| u16::from_be_bytes([o[0], o[1]]))
        }
        fn i32(&mut self) -> Option<i32> {
            self.octets(4)
                .map(|o| i32::from_be_bytes([o[0], o[1], o[2], o[3]]))
        }
        fn chaine(&mut self) -> Option<String> {
            let n = self.u16()? as usize;
            Some(String::from_utf8_lossy(self.octets(n)?).into_owned())
        }
        fn longueur(&mut self) -> Option<usize> {
            usize::try_from(self.i32()?).ok()
        }

        /// Passe la valeur d'un tag de type `t`.
        fn sauter(&mut self, t: u8) -> Option<()> {
            match t {
                1 => self.octets(1).map(drop),
                2 => self.octets(2).map(drop),
                3 | 5 => self.octets(4).map(drop),
                4 | 6 => self.octets(8).map(drop),
                7 => {
                    let n = self.longueur()?;
                    self.octets(n).map(drop)
                }
                CHAINE => self.chaine().map(drop),
                LISTE => {
                    let t = self.u8()?;
                    for _ in 0..self.longueur()? {
                        self.sauter(t)?;
                    }
                    Some(())
                }
                COMPOSE => loop {
                    let t = self.u8()?;
                    if t == FIN {
                        return Some(());
                    }
                    self.chaine()?;
                    self.sauter(t)?;
                },
                11 => {
                    let n = self.longueur()?;
                    self.octets(n.checked_mul(4)?).map(drop)
                }
                12 => {
                    let n = self.longueur()?;
                    self.octets(n.checked_mul(8)?).map(drop)
                }
                _ => None,
            }
        }
    }

    /// Un fichier de serveurs découpé : les champs de la racine avant et après la liste, et chaque
    /// serveur (octets bruts du composé + son adresse).
    struct Serveurs {
        avant: Vec<u8>,
        apres: Vec<u8>,
        liste: Vec<(String, Vec<u8>)>,
    }

    fn lire(d: &[u8]) -> Option<Serveurs> {
        let mut l = Lecteur { d, p: 0 };
        if l.u8()? != COMPOSE {
            return None;
        }
        l.chaine()?;
        let mut resultat = None;
        loop {
            let debut = l.p;
            let t = l.u8()?;
            if t == FIN {
                break;
            }
            let nom = l.chaine()?;
            if t == LISTE && nom == "servers" && resultat.is_none() {
                let type_elements = l.u8()?;
                let n = l.longueur()?;
                if type_elements != COMPOSE && n > 0 {
                    return None;
                }
                let mut liste = Vec::with_capacity(n);
                for _ in 0..n {
                    let depart = l.p;
                    let ip = adresse(&mut l)?;
                    liste.push((ip, d[depart..l.p].to_vec()));
                }
                resultat = Some((debut, l.p, liste));
            } else {
                l.sauter(t)?;
            }
        }
        if l.p != d.len() {
            return None;
        }
        let fin_champs = l.p - 1; // avant le tag de fin de la racine
        let (debut, fin, liste) = resultat.unwrap_or((fin_champs, fin_champs, Vec::new()));
        Some(Serveurs {
            avant: d[..debut].to_vec(),
            apres: d[fin..fin_champs].to_vec(),
            liste,
        })
    }

    /// Lit un serveur (composé) et renvoie son adresse, en minuscules.
    fn adresse(l: &mut Lecteur) -> Option<String> {
        let mut ip = String::new();
        loop {
            let t = l.u8()?;
            if t == FIN {
                return Some(ip.trim().to_lowercase());
            }
            let nom = l.chaine()?;
            if t == CHAINE && nom == "ip" {
                ip = l.chaine()?;
            } else {
                l.sauter(t)?;
            }
        }
    }

    /// Les serveurs de `a`, puis ceux de `b` dont l'adresse n'est pas déjà dans `a`.
    /// None si l'un des fichiers est illisible (on ne touche alors à rien).
    pub fn fusionner_serveurs(a: &[u8], b: &[u8]) -> Option<Vec<u8>> {
        let a = lire(a)?;
        let b = lire(b)?;
        let mut liste = a.liste;
        for (ip, octets) in b.liste {
            if ip.is_empty() || !liste.iter().any(|(i, _)| *i == ip) {
                liste.push((ip, octets));
            }
        }
        let mut sortie = a.avant;
        sortie.push(LISTE);
        sortie.extend_from_slice(&(b"servers".len() as u16).to_be_bytes());
        sortie.extend_from_slice(b"servers");
        sortie.push(COMPOSE);
        sortie.extend_from_slice(&(liste.len() as i32).to_be_bytes());
        for (_, octets) in &liste {
            sortie.extend_from_slice(octets);
        }
        sortie.extend_from_slice(&a.apres);
        sortie.push(FIN);
        Some(sortie)
    }

    fn chaine(s: &mut Vec<u8>, texte: &str) {
        s.extend_from_slice(&(texte.len() as u16).to_be_bytes());
        s.extend_from_slice(texte.as_bytes());
    }

    /// servers.dat comme l'écrit Minecraft : { servers: [ { name, ip, hidden } … ] }
    pub fn fichier(serveurs: &[(&str, &str)]) -> Vec<u8> {
        let mut s = vec![COMPOSE];
        chaine(&mut s, "");
        s.push(LISTE);
        chaine(&mut s, "servers");
        s.push(COMPOSE);
        s.extend_from_slice(&(serveurs.len() as i32).to_be_bytes());
        for (nom, ip) in serveurs {
            s.push(CHAINE);
            chaine(&mut s, "name");
            chaine(&mut s, nom);
            s.push(CHAINE);
            chaine(&mut s, "ip");
            chaine(&mut s, ip);
            s.push(1);
            chaine(&mut s, "hidden");
            s.push(0);
            s.push(FIN);
        }
        s.push(FIN);
        s
    }

    /// Une liste de serveurs vide.
    pub fn vide() -> Vec<u8> {
        fichier(&[])
    }

    /// Les adresses d'un fichier de serveurs (en minuscules), None s'il est illisible.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn adresses(d: &[u8]) -> Option<Vec<String>> {
        Some(lire(d)?.liste.into_iter().map(|(ip, _)| ip).collect())
    }

    #[cfg(test)]
    pub mod tests {
        use super::*;

        pub fn fichier(serveurs: &[(&str, &str)]) -> Vec<u8> {
            super::fichier(serveurs)
        }

        fn adresses(d: &[u8]) -> Vec<String> {
            super::adresses(d).unwrap()
        }

        #[test]
        fn fusion_sans_doublon() {
            let a = fichier(&[("Hypixel", "mc.hypixel.net"), ("Local", "localhost")]);
            let b = fichier(&[("hypixel", "MC.Hypixel.net "), ("Ami", "ami.example:25566")]);
            let f = fusionner_serveurs(&a, &b).unwrap();
            assert_eq!(
                adresses(&f),
                ["mc.hypixel.net", "localhost", "ami.example:25566"]
            );
            // le résultat se relit et refusionner ne change rien
            assert_eq!(fusionner_serveurs(&f, &b).unwrap(), f);
        }

        #[test]
        fn liste_vide_et_fichier_abime() {
            let vide = fichier(&[]);
            let b = fichier(&[("Ami", "ami.example")]);
            assert_eq!(fusionner_serveurs(&vide, &b).unwrap(), b);
            assert!(fusionner_serveurs(&b[..b.len() - 3], &vide).is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporaire(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "mistly-import-{nom}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn trouve_les_instances_et_ignore_mistly() {
        let racine = temporaire("trouve");
        let instances = racine.join("instances");
        // Prism : instances/<nom>/.minecraft ; une instance sans options ni serveurs est passée
        for (nom, fichier) in [("A", OPTIONS), ("B", SERVEURS)] {
            let d = instances.join(nom).join(".minecraft");
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(fichier), b"x").unwrap();
        }
        fs::create_dir_all(instances.join("vide/.minecraft/saves")).unwrap();
        // un monde qui aurait des options n'est pas un dossier de jeu
        fs::create_dir_all(instances.join("A/.minecraft/saves/monde")).unwrap();
        let mistly = racine.join("mistly");
        fs::create_dir_all(&mistly).unwrap();
        fs::write(mistly.join(OPTIONS), b"x").unwrap();
        let lanceurs = vec![
            Lanceur {
                nom: "Prism Launcher",
                reperes: vec![instances.clone()],
                racines: vec![instances.clone(), mistly.clone()],
            },
            Lanceur {
                nom: "Absent",
                reperes: vec![racine.join("rien")],
                racines: vec![instances.clone()],
            },
        ];
        let trouves = trouver_parmi(lanceurs, &mistly);
        assert_eq!(trouves.len(), 1);
        let mut dossiers = trouves[0].dossiers.clone();
        dossiers.sort();
        assert_eq!(
            dossiers,
            [
                instances.join("A/.minecraft"),
                instances.join("B/.minecraft")
            ]
        );
        let _ = fs::remove_dir_all(racine);
    }

    #[test]
    fn importe_options_serveurs_et_packs() {
        let racine = temporaire("importe");
        let (ancien, recent, jeu) = (
            racine.join("ancien"),
            racine.join("recent"),
            racine.join("jeu"),
        );
        for d in [&ancien, &recent, &jeu] {
            fs::create_dir_all(d.join("resourcepacks")).unwrap();
        }
        fs::write(ancien.join(OPTIONS), b"fov:30").unwrap();
        fs::write(
            ancien.join(SERVEURS),
            nbt::fichier(&[("A", "a.net"), ("H", "mc.hypixel.net")]),
        )
        .unwrap();
        fs::write(ancien.join("resourcepacks/Faithful.zip"), b"ancien").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        fs::write(recent.join(OPTIONS), b"fov:90").unwrap();
        fs::write(recent.join("optionsof.txt"), b"ofFastRender:true").unwrap();
        fs::write(recent.join(SERVEURS), nbt::fichier(&[("B", "b.net")])).unwrap();
        fs::create_dir_all(recent.join("shaderpacks/Complementary")).unwrap();
        fs::write(
            recent.join("shaderpacks/Complementary/shaders.properties"),
            b"x",
        )
        .unwrap();
        // ce que Mistly a déjà
        fs::write(jeu.join(OPTIONS), b"fov:70").unwrap();
        fs::write(
            jeu.join(SERVEURS),
            nbt::fichier(&[("Hypixel", "MC.hypixel.net")]),
        )
        .unwrap();
        fs::write(jeu.join("resourcepacks/Faithful.zip"), b"mistly").unwrap();

        let source = Source {
            nom: "Test",
            dossiers: vec![ancien.clone(), recent.clone()],
        };
        let tout = Choix {
            options: true,
            serveurs: true,
            packs: true,
        };
        importer(&source, tout, &jeu);
        // les options les plus récentes, l'ancienne gardée à côté
        assert_eq!(fs::read(jeu.join(OPTIONS)).unwrap(), b"fov:90");
        assert_eq!(
            fs::read(jeu.join("options.txt.avant-import")).unwrap(),
            b"fov:70"
        );
        assert!(jeu.join("optionsof.txt").is_file());
        // les serveurs ajoutés sans doublon, ceux de Mistly d'abord
        assert_eq!(
            nbt::adresses(&fs::read(jeu.join(SERVEURS)).unwrap()).unwrap(),
            ["mc.hypixel.net", "b.net", "a.net"]
        );
        // un pack du même nom n'est pas remplacé ; un dossier de shaders est copié en entier
        assert_eq!(
            fs::read(jeu.join("resourcepacks/Faithful.zip")).unwrap(),
            b"mistly"
        );
        assert!(jeu
            .join("shaderpacks/Complementary/shaders.properties")
            .is_file());
        let _ = fs::remove_dir_all(racine);
    }

    #[test]
    fn rien_a_reprendre_sans_choix() {
        let racine = temporaire("rien");
        let source_dir = racine.join("source");
        fs::create_dir_all(&source_dir).unwrap();
        fs::write(source_dir.join(OPTIONS), b"fov:90").unwrap();
        let jeu = racine.join("jeu");
        let aucun = Choix {
            options: false,
            serveurs: false,
            packs: false,
        };
        let source = Source {
            nom: "Test",
            dossiers: vec![source_dir],
        };
        assert_eq!(importer(&source, aucun, &jeu), 0);
        assert!(!jeu.join(OPTIONS).exists());
        let _ = fs::remove_dir_all(racine);
    }
}
