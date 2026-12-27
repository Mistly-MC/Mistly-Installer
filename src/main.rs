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
//! Mistly-Setup.exe (Mistly-Setup sous Linux, Mistly Setup.app sous macOS) : l'installateur
//! universel de Mistly Launcher, écrit en Rust.
//!
//! Il ne contient pas le launcher : il demande la langue, puis la version (Release, Bêta ou Dev
//! build, dont il lit la dernière version sur le site, voir telechargement.rs), puis le dossier
//! et les raccourcis, et montre un récapitulatif de ces choix ; il télécharge et vérifie alors la version choisie, et l'installe
//! (installation.rs). Le même exe sert donc pour toutes les versions, même ancien. Si le launcher
//! est déjà installé : mettre à jour (ou réparer, ou changer de canal), ou désinstaller en gardant
//! ou non les données. Si un autre launcher est sur ce PC (Lunar, Feather, LabyMod, Modrinth,
//! CurseForge, Prism), une diapositive propose d'en reprendre les options, les serveurs et les
//! packs (import.rs), copiés une fois l'installation réussie. `--uninstall` (bouton Désinstaller de Windows ; sous Linux, depuis un terminal) ouvre directement la
//! désinstallation ; `--uninstall --quiet` désinstalle sans fenêtre (en gardant les données).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(target_os = "macos", all(test, unix)))]
mod application;
mod auto_maj;
mod import;
mod installation;
mod telechargement;

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use telechargement::{Cible, Erreur};

slint::include_modules!();

/// Les textes de l'installateur (`lang/`) : les clés `Setup_*` et `_nom` des fichiers de langue du
/// launcher (Mistly-Launcher, `crates/misty-core/lang`), recopiées ici.
const LANGUES: &[(&str, &str)] = &[
    ("en", include_str!("../lang/en.json")),
    ("fr", include_str!("../lang/fr.json")),
    ("es", include_str!("../lang/es.json")),
    ("ru", include_str!("../lang/ru.json")),
    ("it", include_str!("../lang/it.json")),
    ("pt", include_str!("../lang/pt.json")),
    ("de", include_str!("../lang/de.json")),
    ("nl", include_str!("../lang/nl.json")),
    ("pl", include_str!("../lang/pl.json")),
    ("tr", include_str!("../lang/tr.json")),
    ("uk", include_str!("../lang/uk.json")),
    ("ko", include_str!("../lang/ko.json")),
    ("id", include_str!("../lang/id.json")),
    ("zh", include_str!("../lang/zh.json")),
    ("ja", include_str!("../lang/ja.json")),
];

/// Textes de l'installateur : langue → clé → texte (seulement `_nom` et les clés `Setup_*`).
type Textes = HashMap<&'static str, HashMap<String, String>>;

fn lire_textes() -> Textes {
    LANGUES
        .iter()
        .map(|(code, json)| {
            let tout: HashMap<String, String> = serde_json::from_str(json).unwrap_or_default();
            let utiles = tout
                .into_iter()
                .filter(|(cle, _)| cle.starts_with("Setup_") || cle == "_nom")
                .map(|(cle, texte)| (cle, texte_du_systeme(texte)))
                .collect();
            (*code, utiles)
        })
        .collect()
}

/// « ce PC » devient « ce Mac » sous macOS (le mot est le même dans toutes les langues, « ПК » en
/// russe et en ukrainien).
fn texte_du_systeme(texte: String) -> String {
    if cfg!(target_os = "macos") {
        texte.replace("PC", "Mac").replace("ПК", "Mac")
    } else {
        texte
    }
}

/// Texte traduit (l'anglais si la clé manque), avec `{0}` remplacé par `arg`.
fn traduire(textes: &Textes, langue: &str, cle: &str, arg: &str) -> String {
    let texte = textes
        .get(langue)
        .and_then(|t| t.get(cle))
        .or_else(|| textes.get("en").and_then(|t| t.get(cle)))
        .map(String::as_str)
        .unwrap_or(cle);
    texte.replace("{0}", arg)
}

/// La langue du système (« fr-FR » → « fr »), si le launcher la connaît.
fn langue_du_systeme() -> Option<String> {
    #[cfg(windows)]
    let locale: Option<String> = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\International")
        .and_then(|c| c.get_value("LocaleName"))
        .ok();
    // une application ouverte depuis le Finder n'a pas LANG
    #[cfg(target_os = "macos")]
    let locale = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLocale"])
        .output()
        .ok()
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string());
    #[cfg(not(any(windows, target_os = "macos")))]
    let locale = std::env::var("LANG").ok();
    let code = locale?.get(..2)?.to_ascii_lowercase();
    LANGUES.iter().any(|(c, _)| *c == code).then_some(code)
}

/// Canal proposé sans choix enregistré : celui de cet installateur (un installateur de dev build
/// propose le dev build).
fn canal_par_defaut(version: &str) -> usize {
    if version.contains("-dev") {
        2
    } else if version.contains('-') {
        1
    } else {
        0
    }
}

/// « 0.4.7-beta.1 » plus récente que « 0.4.6 » ? (une pré-release passe avant sa version finale)
fn plus_recente(a: &str, b: &str) -> bool {
    fn cle(v: &str) -> (Vec<u64>, bool, Vec<u64>) {
        let (base, pre) = v.split_once('-').unwrap_or((v, ""));
        let nombres = |t: &str| -> Vec<u64> {
            t.split(|c: char| !c.is_ascii_digit())
                .filter(|x| !x.is_empty())
                .filter_map(|x| x.parse().ok())
                .collect()
        };
        (nombres(base), pre.is_empty(), nombres(pre))
    }
    cle(a) > cle(b)
}

/// Affiche une erreur (étape 3).
fn afficher_erreur(f: &FenetreSetup, textes: &Textes, e: &Erreur) {
    let langue = f.get_langue();
    f.set_erreur(traduire(textes, &langue, e.cle, &e.detail).into());
    f.set_progression(-1.0);
    f.set_etape(3);
}

fn main() -> Result<(), slint::PlatformError> {
    let arguments: Vec<String> = std::env::args().collect();
    let desinstaller = arguments.iter().any(|a| a == "--uninstall");
    let existante = installation::trouver();

    if desinstaller && arguments.iter().any(|a| a == "--quiet") {
        if let Some(e) = &existante {
            let _ = installation::desinstaller(&e.dossier, true);
        }
        return Ok(());
    }

    // l'exe d'avant une mise à jour de l'installateur
    std::thread::spawn(auto_maj::nettoyer);

    let textes = Arc::new(lire_textes());
    let (langue_enregistree, canal_enregistre) = installation::lire_reglages();
    let fenetre = FenetreSetup::new()?;
    fenetre.set_linux(cfg!(not(any(windows, target_os = "macos"))));
    fenetre.set_mac(cfg!(target_os = "macos"));

    // ── langue ──
    let mut langues: Vec<Langue> = LANGUES
        .iter()
        .map(|(code, _)| Langue {
            code: (*code).into(),
            nom: traduire(&textes, code, "_nom", "").into(),
        })
        .collect();
    langues.sort_by_key(|l| l.nom.to_lowercase());
    fenetre.set_langues(ModelRc::new(VecModel::from(langues)));
    fenetre.set_langue(
        langue_enregistree
            .or_else(langue_du_systeme)
            .unwrap_or_else(|| "en".into())
            .into(),
    );
    let t = textes.clone();
    fenetre.on_t(move |cle, langue, arg| traduire(&t, &langue, &cle, &arg).into());
    fenetre.on_comparer(|a, b| {
        if a == b {
            0
        } else if plus_recente(&a, &b) {
            1
        } else {
            -1
        }
    });

    // ── canaux ──
    fenetre.set_canal(
        canal_enregistre.unwrap_or_else(|| canal_par_defaut(installation::VERSION)) as i32,
    );
    let cibles: Arc<Mutex<[Option<Cible>; 3]>> = Arc::default();
    let faible = fenetre.as_weak();
    let c = cibles.clone();
    fenetre.on_charger_canaux(move || {
        let Some(f) = faible.upgrade() else { return };
        f.set_canaux_etat(0);
        let faible = faible.clone();
        let c = c.clone();
        std::thread::spawn(move || {
            let trouves = telechargement::chercher_canaux();
            let _ = faible.upgrade_in_event_loop(move |f| {
                let Some(trouves) = trouves else {
                    f.set_canaux_etat(2);
                    return;
                };
                let versions: Vec<SharedString> = trouves
                    .iter()
                    .map(|t| t.as_ref().map(|t| t.version.as_str()).unwrap_or("").into())
                    .collect();
                // canal choisi sans version : le premier qui en a une
                let choisi = f.get_canal() as usize;
                if trouves.get(choisi).is_none_or(Option::is_none) {
                    if let Some(i) = trouves.iter().position(Option::is_some) {
                        f.set_canal(i as i32);
                    }
                }
                *c.lock().unwrap() = trouves;
                f.set_versions(ModelRc::new(VecModel::from(versions)));
                f.set_canaux_etat(1);
            });
        });
    });

    // ── installation existante ──
    match &existante {
        Some(e) => {
            fenetre.set_existante(true);
            fenetre.set_dossier(e.dossier.to_string_lossy().to_string().into());
            fenetre.set_version_installee(e.version.as_str().into());
            if desinstaller {
                fenetre.set_desinstallation_directe(true);
                fenetre.set_etape(5);
            }
        }
        None => {
            fenetre.set_dossier(
                installation::dossier_par_defaut()
                    .to_string_lossy()
                    .to_string()
                    .into(),
            );
        }
    }

    // ── autres launchers (diapositive « Importer ») : cherchés à part, le disque peut être lent ──
    let sources: Arc<Mutex<Vec<import::Source>>> = Arc::default();
    {
        let faible = fenetre.as_weak();
        let sources = sources.clone();
        std::thread::spawn(move || {
            let trouvees = import::trouver(&installation::dossier_donnees().join("game"));
            let lignes: Vec<SourceImport> = trouvees
                .iter()
                .map(|s| SourceImport {
                    nom: s.nom.into(),
                    dossiers: s.dossiers.len() as i32,
                })
                .collect();
            *sources.lock().unwrap() = trouvees;
            let _ = faible.upgrade_in_event_loop(move |f| {
                // trouvés après le passage de la diapositive : elle n'est plus proposée
                if matches!(f.get_etape(), 7 | 8) {
                    f.set_sources(ModelRc::new(VecModel::from(lignes)));
                }
            });
        });
    }

    let faible = fenetre.as_weak();
    fenetre.on_parcourir(move || {
        let Some(f) = faible.upgrade() else { return };
        if let Some(d) = rfd::FileDialog::new()
            .set_directory(f.get_dossier().as_str())
            .pick_folder()
        {
            // macOS : l'application est posée directement dans le dossier choisi
            let d = if cfg!(target_os = "macos") {
                d
            } else {
                d.join("Misty")
            };
            f.set_dossier(d.to_string_lossy().to_string().into());
        }
    });

    let faible = fenetre.as_weak();
    let t = textes.clone();
    fenetre.on_installer(move || {
        let Some(f) = faible.upgrade() else { return };
        let canal = f.get_canal().clamp(0, 2) as usize;
        let Some(cible) = cibles.lock().unwrap()[canal].clone() else {
            return;
        };
        f.set_travail("Setup_Telechargement".into());
        f.set_progression(0.0);
        f.set_etape(1);
        let dossier = PathBuf::from(f.get_dossier().as_str());
        let raccourcis = installation::Raccourcis {
            bureau: f.get_bureau(),
            menu: f.get_menu(),
        };
        let langue = f.get_langue().to_string();
        let import = usize::try_from(f.get_source())
            .ok()
            .and_then(|i| sources.lock().unwrap().get(i).cloned())
            .map(|source| {
                let choix = import::Choix {
                    options: f.get_import_options(),
                    serveurs: f.get_import_serveurs(),
                    packs: f.get_import_packs(),
                };
                (source, choix)
            });
        let faible = faible.clone();
        let t = t.clone();
        std::thread::spawn(move || {
            let avancement = {
                let faible = faible.clone();
                move |part: f32| {
                    let _ = faible.upgrade_in_event_loop(move |f| f.set_progression(part));
                }
            };
            let resultat = telechargement::telecharger(&cible, avancement).and_then(|paquet| {
                let _ = faible.upgrade_in_event_loop(|f| {
                    f.set_progression(-1.0);
                    f.set_travail("Setup_Installation".into());
                });
                installation::installer(&dossier, &cible.version, &paquet, raccourcis)
            });
            if resultat.is_ok() {
                installation::ecrire_reglages(&langue, canal);
                if let Some((source, choix)) = &import {
                    let _ = faible
                        .upgrade_in_event_loop(|f| f.set_travail("Setup_Import_En_Cours".into()));
                    // une partie qui échoue ne fait pas échouer l'installation : le launcher est là
                    import::importer(
                        source,
                        *choix,
                        &installation::dossier_donnees().join("game"),
                    );
                }
            }
            let _ = faible.upgrade_in_event_loop(move |f| match resultat {
                Ok(()) => f.set_etape(2),
                Err(e) => afficher_erreur(&f, &t, &e),
            });
        });
    });

    let faible = fenetre.as_weak();
    let t = textes.clone();
    fenetre.on_desinstaller(move || {
        let Some(f) = faible.upgrade() else { return };
        f.set_travail("Setup_Desinstallation".into());
        f.set_progression(-1.0);
        f.set_etape(1);
        let dossier = PathBuf::from(f.get_dossier().as_str());
        let garder = f.get_garder();
        let faible = faible.clone();
        let t = t.clone();
        std::thread::spawn(move || {
            let resultat = installation::desinstaller(&dossier, garder);
            let _ = faible.upgrade_in_event_loop(move |f| match resultat {
                Ok(()) => f.set_etape(6),
                Err(e) => afficher_erreur(&f, &t, &e),
            });
        });
    });

    let faible = fenetre.as_weak();
    fenetre.on_lancer(move || {
        let Some(f) = faible.upgrade() else { return };
        installation::lancer(&PathBuf::from(f.get_dossier().as_str()));
        let _ = f.hide();
    });

    fenetre.on_ouvrir_lien(|adresse| {
        let _ = open::that_detached(adresse.as_str());
    });

    let faible = fenetre.as_weak();
    fenetre.on_deplacer(move || {
        use slint::winit_030::WinitWindowAccessor;
        if let Some(f) = faible.upgrade() {
            f.window().with_winit_window(|w| {
                let _ = w.drag_window();
            });
        }
        // Linux : le gestionnaire de fenêtres prend la souris pendant le déplacement, et Slint ne
        // reçoit jamais le relâchement du bouton. La barre du haut resterait « appuyée » et
        // prendrait tous les clics : plus aucun bouton ne marcherait (issue Mistly-Launcher#147).
        // On lui donne nous-mêmes le relâchement, au tour suivant de la boucle (comme le launcher).
        #[cfg(not(windows))]
        {
            let faible = faible.clone();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(f) = faible.upgrade() {
                    let _ = f.window().dispatch_event_with_result(
                        slint::platform::WindowEvent::PointerReleased {
                            position: slint::LogicalPosition::new(1.0, 1.0),
                            button: slint::platform::PointerEventButton::Left,
                        },
                    );
                }
            });
        }
    });
    let faible = fenetre.as_weak();
    fenetre.on_reduire(move || {
        use slint::winit_030::WinitWindowAccessor;
        if let Some(f) = faible.upgrade() {
            f.window().with_winit_window(|w| w.set_minimized(true));
        }
    });
    let faible = fenetre.as_weak();
    fenetre.on_fermer(move || {
        if let Some(f) = faible.upgrade() {
            let _ = f.hide();
        }
    });

    // Alt+F4, ou « Fermer » depuis la barre des tâches : la même question que le bouton ×
    let faible = fenetre.as_weak();
    fenetre
        .window()
        .on_close_requested(move || match faible.upgrade() {
            Some(f) if !f.invoke_demander_fermeture() => {
                slint::CloseRequestResponse::KeepWindowShown
            }
            _ => slint::CloseRequestResponse::HideWindow,
        });

    // ── mise à jour de l'installateur lui-même (pas pendant une désinstallation directe ; en
    // développement, seulement avec MISTLY_SETUP_FAUSSE_VERSION, la version à faire croire) ──
    let actuelle = std::env::var("MISTLY_SETUP_FAUSSE_VERSION")
        .ok()
        .filter(|_| cfg!(debug_assertions));
    if !desinstaller && (!cfg!(debug_assertions) || actuelle.is_some()) {
        let actuelle = actuelle.unwrap_or_else(|| installation::VERSION.to_string());
        let nouvelle: Arc<Mutex<Option<auto_maj::Nouvelle>>> = Arc::default();
        let faible = fenetre.as_weak();
        let n = nouvelle.clone();
        std::thread::spawn(move || {
            if let Some(trouvee) = auto_maj::chercher(&actuelle) {
                let version = trouvee.version.clone();
                *n.lock().unwrap() = Some(trouvee);
                let _ = faible.upgrade_in_event_loop(move |f| f.set_maj_version(version.into()));
            }
        });
        let faible = fenetre.as_weak();
        fenetre.on_mettre_a_jour(move || {
            let Some(f) = faible.upgrade() else { return };
            let Some(cible) = nouvelle.lock().unwrap().clone() else {
                return;
            };
            f.set_maj_etat(1);
            let faible = faible.clone();
            std::thread::spawn(move || {
                let resultat = auto_maj::installer(&cible);
                let _ = faible.upgrade_in_event_loop(move |f| match resultat {
                    // le nouvel installateur est ouvert : celui-ci se ferme
                    Ok(()) => {
                        let _ = f.hide();
                    }
                    Err(e) => {
                        eprintln!("Mise à jour de l'installateur : {e}");
                        f.set_maj_etat(2);
                    }
                });
            });
        });
    }

    // les versions sont demandées tout de suite : elles sont prêtes à la deuxième diapositive
    fenetre.invoke_charger_canaux();
    fenetre.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_les_versions() {
        assert!(plus_recente("0.4.7-beta.1", "0.4.6"));
        assert!(plus_recente("0.4.7", "0.4.7-beta.2"));
        assert!(plus_recente("0.4.7-beta.2", "0.4.7-beta.1"));
        assert!(!plus_recente("0.4.7-beta.1", "0.4.7-beta.1"));
        assert!(!plus_recente("0.4.6", "0.4.7-beta.1"));
    }

    #[test]
    fn chaque_langue_traduit_l_installateur() {
        let textes = lire_textes();
        let anglais = &textes["en"];
        assert!(anglais.len() > 40);
        for (code, _) in LANGUES {
            for cle in anglais.keys() {
                assert!(textes[code].contains_key(cle), "{code} : {cle} manque");
            }
        }
        assert_eq!(
            traduire(&textes, "fr", "Setup_Installe", "0.5.2"),
            "Mistly Launcher 0.5.2 est installé"
        );
        // langue inconnue : l'anglais
        assert_eq!(traduire(&textes, "xx", "Setup_Suivant", ""), "Next");
    }

    #[test]
    fn ce_pc_ou_ce_mac() {
        let textes = lire_textes();
        for (code, _) in LANGUES {
            for (cle, texte) in &textes[code] {
                let pc = texte.contains("PC") || texte.contains("ПК");
                assert!(!(cfg!(target_os = "macos") && pc), "{code} : {cle}");
            }
        }
    }

    /// Tout le parcours, avec Internet : versions du site, téléchargement vérifié, installation
    /// dans le dossier par défaut. À lancer avec un HOME temporaire :
    /// `HOME=$(mktemp -d) cargo test -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn installe_la_derniere_version() {
        // le premier canal qui a une version pour ce système
        let cible = telechargement::chercher_canaux()
            .expect("site")
            .into_iter()
            .flatten()
            .next()
            .expect("version");
        let paquet = telechargement::telecharger(&cible, |_| {}).expect("téléchargement");
        let dossier = installation::dossier_par_defaut();
        let tous = installation::Raccourcis {
            bureau: true,
            menu: true,
        };
        installation::installer(&dossier, &cible.version, &paquet, tous).expect("installation");
        let trouvee = installation::trouver().expect("installation trouvée");
        // macOS : les launchers d'avant la 0.5.4 finale ne disent que leurs numéros (« 0.5.4 »),
        // sans « -dev.81 » (voir application::version)
        let numeros = cible.version.split('-').next();
        assert!(
            trouvee.version == cible.version
                || (cfg!(target_os = "macos") && Some(trouvee.version.as_str()) == numeros),
            "{} au lieu de {}",
            trouvee.version,
            cible.version
        );
        println!("{} installée dans {}", cible.version, dossier.display());
    }

    #[test]
    fn canal_de_l_installateur() {
        assert_eq!(canal_par_defaut("0.5.2"), 0);
        assert_eq!(canal_par_defaut("0.5.2-beta.1"), 1);
        assert_eq!(canal_par_defaut("0.5.2-dev.14"), 2);
    }
}
