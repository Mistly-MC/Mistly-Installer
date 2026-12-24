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
//! macOS : une application (`.app`) est un dossier, sorti tel quel de son archive .tar.gz.
//!
//! Sert à installer `Mistly Launcher.app` (l'archive du launcher contient
//! `Misty-<version>/Mistly Launcher.app`, voir Mistly-Launcher, scripts/build-macos.sh) et à prendre
//! la nouvelle version de l'installateur (`Mistly Setup.app`). Le contenu n'est jamais changé : la
//! signature de l'application porte sur tous ses fichiers.

use std::fs;
use std::io::{Error, Read, Result};
use std::path::{Component, Path, PathBuf};

/// L'application du launcher, et l'exe dedans (`paths::NOM_EXE` du launcher).
pub const LAUNCHER: &str = "Mistly Launcher.app";
pub const EXE_LAUNCHER: &str = "Contents/MacOS/Misty";
/// Identifiant du launcher (CFBundleIdentifier).
#[cfg(target_os = "macos")]
pub const IDENTIFIANT: &str = "cc.mistly.launcher";

/// Au-delà, l'archive n'est pas la bonne (le launcher fait environ 60 Mo une fois sorti).
const TAILLE_MAX: u64 = 1024 * 1024 * 1024;

fn refuse(quoi: &str) -> Error {
    Error::other(format!("{quoi} in the archive"))
}

/// Le chemin d'une entrée à partir de l'application `nom` : « Misty-1/Mistly Launcher.app/Contents »
/// → « Contents ». None : l'entrée est hors de l'application. Les chemins absolus ou avec « .. »
/// sont refusés.
fn dans_application(chemin: &Path, nom: &str) -> Result<Option<PathBuf>> {
    let mut reste: Option<PathBuf> = None;
    for partie in chemin.components() {
        match partie {
            Component::Normal(p) => match &mut reste {
                Some(r) => r.push(p),
                None if p == nom => reste = Some(PathBuf::new()),
                None => {}
            },
            Component::CurDir => {}
            _ => return Err(refuse("unsafe path")),
        }
    }
    Ok(reste)
}

/// Sort l'application `nom` de l'archive dans `vers` (un dossier qui n'existe pas encore).
fn extraire(archive: &[u8], nom: &str, vers: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let mut total = 0u64;
    let mut liens = Vec::new();
    fs::create_dir_all(vers)?;
    for entree in tar.entries()? {
        let mut entree = entree?;
        let Some(chemin) = dans_application(&entree.path()?, nom)? else {
            continue;
        };
        let cible = vers.join(chemin);
        let genre = entree.header().entry_type();
        if genre.is_dir() {
            fs::create_dir_all(&cible)?;
        } else if genre.is_symlink() {
            let lien = entree
                .link_name()?
                .ok_or_else(|| refuse("empty link"))?
                .into_owned();
            // un lien reste dans l'application
            if lien
                .components()
                .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
            {
                return Err(refuse("unsafe link"));
            }
            liens.push((lien, cible));
        } else if genre.is_file() {
            total = total.saturating_add(entree.size());
            if total > TAILLE_MAX {
                return Err(refuse("too much data"));
            }
            if let Some(parent) = cible.parent() {
                fs::create_dir_all(parent)?;
            }
            let mode = if entree.header().mode()? & 0o111 != 0 {
                0o755
            } else {
                0o644
            };
            let mut fichier = fs::File::create(&cible)?;
            std::io::copy(&mut entree.by_ref(), &mut fichier)?;
            fichier.set_permissions(fs::Permissions::from_mode(mode))?;
        }
    }
    // les liens en dernier : aucun fichier n'est écrit à travers eux
    for (lien, cible) in liens {
        if let Some(parent) = cible.parent() {
            fs::create_dir_all(parent)?;
        }
        std::os::unix::fs::symlink(lien, cible)?;
    }
    Ok(())
}

/// L'archive contient-elle l'application `nom`, avec son exe ?
pub fn contient(archive: &[u8], nom: &str, exe: &str) -> bool {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let Ok(entrees) = tar.entries() else {
        return false;
    };
    // jusqu'au bout : une archive coupée est refusée
    let mut trouve = false;
    for entree in entrees {
        let Ok(entree) = entree else { return false };
        let chemin = entree.path().map(|c| dans_application(&c, nom));
        match chemin {
            Ok(Ok(Some(c))) if c == Path::new(exe) => trouve = entree.size() > 0,
            Ok(Ok(_)) => {}
            _ => return false,
        }
    }
    trouve
}

/// Met l'application `nom` de l'archive dans `dossier`, à la place de celle qui y est. La nouvelle
/// est écrite à côté avant l'échange : si quelque chose échoue, l'ancienne reste.
pub fn installer(archive: &[u8], nom: &str, dossier: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dossier)?;
    let application = dossier.join(nom);
    let travail = dossier.join(format!(".{nom}.{}", std::process::id()));
    fs::create_dir(&travail)?;
    let resultat = (|| {
        let nouvelle = travail.join("nouvelle.app");
        extraire(archive, nom, &nouvelle)?;
        let ancienne = travail.join("ancienne.app");
        let presente = application.symlink_metadata().is_ok();
        if presente {
            fs::rename(&application, &ancienne)?;
        }
        if let Err(e) = fs::rename(&nouvelle, &application) {
            if presente {
                let _ = fs::rename(&ancienne, &application);
            }
            return Err(e);
        }
        Ok(application)
    })();
    let _ = fs::remove_dir_all(&travail);
    resultat
}

/// La version d'une application, dans son Info.plist : `MistlyVersion` (« 0.5.4-beta.1 »), sinon
/// `CFBundleShortVersionString` (seulement des nombres).
pub fn version(application: &Path) -> Option<String> {
    let plist = fs::read_to_string(application.join("Contents/Info.plist")).ok()?;
    ["MistlyVersion", "CFBundleShortVersionString"]
        .iter()
        .find_map(|cle| {
            let apres = plist.split_once(&format!("<key>{cle}</key>"))?.1;
            let valeur = apres.trim_start().strip_prefix("<string>")?;
            Some(valeur.split_once("</string>")?.0.trim().to_string())
        })
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Une archive comme celle du launcher (chemin, contenu, droits).
    pub fn archive(fichiers: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (chemin, octets, mode) in fichiers {
            let mut entete = tar::Header::new_gnu();
            entete.set_size(octets.len() as u64);
            entete.set_mode(*mode);
            entete.set_cksum();
            tar.append_data(&mut entete, chemin, *octets).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    pub fn launcher(version: &str) -> Vec<u8> {
        let base = format!("Misty-{version}/{LAUNCHER}/Contents");
        let plist = format!(
            "<dict><key>CFBundleShortVersionString</key><string>0.5.4</string>\n  <key>MistlyVersion</key><string>{version}</string></dict>"
        );
        archive(&[
            (&format!("{base}/Info.plist"), plist.as_bytes(), 0o644),
            (&format!("{base}/MacOS/Misty"), b"exe", 0o755),
            (
                &format!("{base}/_CodeSignature/CodeResources"),
                b"sig",
                0o644,
            ),
        ])
    }

    fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mistly-app-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn installe_et_remplace_l_application() {
        use std::os::unix::fs::PermissionsExt;
        let d = dossier("installe");
        let app = installer(&launcher("0.5.4-beta.1"), LAUNCHER, &d).unwrap();
        assert_eq!(app, d.join(LAUNCHER));
        assert_eq!(version(&app).as_deref(), Some("0.5.4-beta.1"));
        let droits = |p: &str| fs::metadata(app.join(p)).unwrap().permissions().mode() & 0o777;
        assert_eq!(droits(EXE_LAUNCHER), 0o755);
        assert_eq!(droits("Contents/Info.plist"), 0o644);
        // une nouvelle version remplace toute l'ancienne, sans rien laisser à côté
        fs::write(app.join("Contents/ancien"), b"x").unwrap();
        installer(&launcher("0.5.5"), LAUNCHER, &d).unwrap();
        assert_eq!(version(&app).as_deref(), Some("0.5.5"));
        assert!(!app.join("Contents/ancien").exists());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        // une archive abîmée ne touche pas à celle qui est là
        let abimee = launcher("0.5.6");
        assert!(installer(&abimee[..abimee.len() / 2], LAUNCHER, &d).is_err());
        assert_eq!(version(&app).as_deref(), Some("0.5.5"));
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn reconnait_la_bonne_archive() {
        let bonne = launcher("0.5.4");
        assert!(contient(&bonne, LAUNCHER, EXE_LAUNCHER));
        assert!(!contient(&bonne[..bonne.len() / 2], LAUNCHER, EXE_LAUNCHER));
        assert!(!contient(&bonne, "Autre.app", EXE_LAUNCHER));
        assert!(!contient(b"pas une archive", LAUNCHER, EXE_LAUNCHER));
        let linux = archive(&[("Misty-0.5.4/Misty", b"ELF", 0o755)]);
        assert!(!contient(&linux, LAUNCHER, EXE_LAUNCHER));
    }

    #[test]
    fn refuse_de_sortir_du_dossier() {
        let app = |c: &str| dans_application(Path::new(c), LAUNCHER);
        assert_eq!(app("Misty-1/LICENSE.txt").unwrap(), None);
        assert_eq!(
            app("Misty-1/Mistly Launcher.app/Contents/a").unwrap(),
            Some(PathBuf::from("Contents/a"))
        );
        assert!(app("Misty-1/Mistly Launcher.app/../../a").is_err());
        assert!(app("/Mistly Launcher.app/a").is_err());
        // un lien vers l'extérieur de l'application
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let mut entete = tar::Header::new_gnu();
        entete.set_entry_type(tar::EntryType::Symlink);
        entete.set_size(0);
        tar.append_link(&mut entete, format!("{LAUNCHER}/lien"), "../../ailleurs")
            .unwrap();
        let archive = tar.into_inner().unwrap().finish().unwrap();
        let d = dossier("lien");
        assert!(installer(&archive, LAUNCHER, &d).is_err());
        assert!(!d.join(LAUNCHER).exists());
        let _ = fs::remove_dir_all(&d);
    }
}
