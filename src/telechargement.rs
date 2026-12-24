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
//! Les versions à installer et leur téléchargement.
//!
//! L'installateur ne contient pas le launcher : il demande au site la dernière version de chaque
//! canal (`https://mistly.cc/api/launcher/channels`, voir Mistly-Web `routes::api_canaux`), puis
//! télécharge son archive (Windows : `Misty-<version>.zip` ; Linux :
//! `Misty-<version>-linux-x86_64.tar.gz` ; macOS : `Misty-<version>-macos-universal.tar.gz`). Un installateur ancien installe donc
//! toujours la dernière version. Comme pour la mise à jour automatique
//! (Mistly-Launcher, crates/misty-core/src/systeme/update.rs), rien n'est installé sans vérifier l'empreinte
//! (`<zip>.sha256`) et la signature (`<zip>.minisig`, clé `CLE_PUBLIQUE`) de l'archive.

use std::io::Read;

/// Les versions des canaux, données par le site.
pub const URL_CANAUX: &str = "https://mistly.cc/api/launcher/channels";

/// Clé publique des mises à jour (la même que `app_info::CLE_PUBLIQUE_MAJ`, vérifié par un test).
pub const CLE_PUBLIQUE: &str = "RWS9VUZ3skhhf6tZwpMWvwWzIKpGFXf9Q2+xM/8BgaBNzHfWSPxCzwSL";

/// Taille maximale acceptée pour l'archive (le launcher fait environ 30 Mo).
const TAILLE_MAX: u64 = 512 * 1024 * 1024;

/// Une erreur à afficher : clé de traduction (`Setup_Err_*`) et détail éventuel (`{0}`).
#[derive(Debug, Clone, PartialEq)]
pub struct Erreur {
    pub cle: &'static str,
    pub detail: String,
}

impl Erreur {
    pub fn new(cle: &'static str) -> Self {
        Erreur {
            cle,
            detail: String::new(),
        }
    }
    pub fn avec(cle: &'static str, detail: impl ToString) -> Self {
        Erreur {
            cle,
            detail: detail.to_string(),
        }
    }
}

/// Une version à installer.
#[derive(Debug, Clone, PartialEq)]
pub struct Cible {
    pub version: String,
    pub url: String,
    pub taille: u64,
}

/// Canaux, dans l'ordre de l'interface : release, bêta, dev.
pub const CANAUX: [&str; 3] = ["release", "beta", "dev"];

/// L'archive de ce système dans la réponse du site.
pub const SYSTEME: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

/// Lit la réponse du site : la cible de ce système pour chaque canal (None si le canal n'en a pas).
pub fn lire_canaux(json: &str) -> Option<[Option<Cible>; 3]> {
    lire_canaux_pour(json, SYSTEME)
}

fn lire_canaux_pour(json: &str, systeme: &str) -> Option<[Option<Cible>; 3]> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let cible = |canal: &str| -> Option<Cible> {
        let c = v.get(canal)?;
        let w = c.get(systeme)?;
        Some(Cible {
            version: c.get("version")?.as_str()?.to_string(),
            url: w.get("url")?.as_str()?.to_string(),
            taille: w.get("size").and_then(|t| t.as_u64()).unwrap_or(0),
        })
    };
    let canaux = CANAUX.map(cible);
    canaux.iter().any(Option::is_some).then_some(canaux)
}

pub(crate) fn client() -> Result<reqwest::blocking::Client, reqwest::Error> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("Mistly-Setup/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
}

/// Demande les versions au site (`MISTLY_SETUP_CANAUX` : une autre adresse, pour les essais).
pub fn chercher_canaux() -> Option<[Option<Cible>; 3]> {
    let url = std::env::var("MISTLY_SETUP_CANAUX").unwrap_or_else(|_| URL_CANAUX.into());
    let texte = client()
        .ok()?
        .get(url)
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .ok()?
        .text()
        .ok()?;
    lire_canaux(&texte)
}

fn texte(client: &reqwest::blocking::Client, url: &str) -> Result<String, Erreur> {
    client
        .get(url)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .map_err(|_| Erreur::new("Setup_Err_Telechargement"))
}

/// Ce que l'installateur prend dans l'archive : l'exe du launcher, et son icône (Linux : celle des
/// raccourcis .desktop).
#[cfg(not(target_os = "macos"))]
#[derive(Debug, Clone, PartialEq)]
pub struct Paquet {
    pub exe: Vec<u8>,
    pub icone: Option<Vec<u8>>,
}

/// macOS : l'archive vérifiée, avec l'application entière dedans (application.rs la sort).
#[cfg(target_os = "macos")]
pub struct Paquet {
    pub archive: Vec<u8>,
}

/// Télécharge et vérifie l'archive de `cible`, puis en sort le launcher. `avancement` reçoit la
/// part téléchargée (0 à 1).
pub fn telecharger(cible: &Cible, avancement: impl Fn(f32)) -> Result<Paquet, Erreur> {
    let client = client().map_err(|_| Erreur::new("Setup_Err_Telechargement"))?;
    let mut reponse = client
        .get(&cible.url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|_| Erreur::new("Setup_Err_Telechargement"))?;
    let total = reponse.content_length().unwrap_or(cible.taille).max(1);
    if total > TAILLE_MAX {
        return Err(Erreur::new("Setup_Err_Archive"));
    }
    let mut zip = Vec::with_capacity(total as usize);
    let mut tampon = vec![0u8; 64 * 1024];
    let mut dernier = 0.0f32;
    loop {
        let n = reponse
            .read(&mut tampon)
            .map_err(|_| Erreur::new("Setup_Err_Telechargement"))?;
        if n == 0 {
            break;
        }
        zip.extend_from_slice(&tampon[..n]);
        if zip.len() as u64 > TAILLE_MAX {
            return Err(Erreur::new("Setup_Err_Archive"));
        }
        let part = (zip.len() as f32 / total as f32).min(1.0);
        if part - dernier >= 0.01 {
            dernier = part;
            avancement(part);
        }
    }
    avancement(1.0);

    let sha256 = texte(&client, &format!("{}.sha256", cible.url))?;
    let signature = texte(&client, &format!("{}.minisig", cible.url))?;
    verifier(&zip, &sha256, &signature, CLE_PUBLIQUE)?;
    #[cfg(windows)]
    return extraire_exe(&zip).map(|exe| Paquet { exe, icone: None });
    #[cfg(target_os = "macos")]
    {
        use crate::application::{contient, EXE_LAUNCHER, LAUNCHER};
        if contient(&zip, LAUNCHER, EXE_LAUNCHER) {
            Ok(Paquet { archive: zip })
        } else {
            Err(Erreur::new("Setup_Err_Archive"))
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    return extraire_tar(&zip);
}

/// Empreinte SHA-256 et signature minisign de l'archive (mêmes règles que
/// `update::verifier_archive` du launcher).
pub fn verifier(octets: &[u8], sha256: &str, signature: &str, cle: &str) -> Result<(), Erreur> {
    use sha2::{Digest, Sha256};
    let attendu = sha256
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if attendu != hex::encode(Sha256::digest(octets)) {
        return Err(Erreur::new("Setup_Err_Verification"));
    }
    minisign_verify::PublicKey::from_base64(cle.trim())
        .and_then(|cle| {
            let sig = minisign_verify::Signature::decode(signature)?;
            cle.verify(octets, &sig, false)
        })
        .map_err(|_| Erreur::new("Setup_Err_Verification"))
}

/// Linux : `Misty-<version>/Misty` et `Misty-<version>/icone.png` dans le .tar.gz (voir
/// Mistly-Launcher, scripts/build-linux.sh).
#[cfg(not(any(windows, target_os = "macos")))]
pub fn extraire_tar(archive: &[u8]) -> Result<Paquet, Erreur> {
    let illisible = |_| Erreur::new("Setup_Err_Archive");
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let (mut exe, mut icone) = (None, None);
    for entree in tar.entries().map_err(illisible)? {
        let mut entree = entree.map_err(illisible)?;
        if !entree.header().entry_type().is_file() {
            continue;
        }
        let chemin = entree
            .path()
            .map_err(illisible)?
            .to_string_lossy()
            .to_string();
        let parties: Vec<&str> = chemin.trim_start_matches("./").split('/').collect();
        let [dossier, nom] = parties[..] else {
            continue;
        };
        if !dossier.starts_with("Misty-") || entree.size() > TAILLE_MAX {
            continue;
        }
        let cible = match nom {
            "Misty" => &mut exe,
            "icone.png" => &mut icone,
            _ => continue,
        };
        let mut octets = Vec::new();
        entree.read_to_end(&mut octets).map_err(illisible)?;
        *cible = Some(octets);
    }
    match exe {
        Some(exe) if !exe.is_empty() => Ok(Paquet { exe, icone }),
        _ => Err(Erreur::new("Setup_Err_Archive")),
    }
}

/// `Misty-<version>/Misty.exe` dans l'archive.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn extraire_exe(zip: &[u8]) -> Result<Vec<u8>, Erreur> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip))
        .map_err(|_| Erreur::new("Setup_Err_Archive"))?;
    let indice = (0..archive.len())
        .find(|&i| {
            archive.name_for_index(i).is_some_and(|n| {
                let Ok(n) = n else { return false };
                let n = n.replace('\\', "/");
                n.rsplit('/').next() == Some("Misty.exe") && n.matches('/').count() <= 1
            })
        })
        .ok_or_else(|| Erreur::new("Setup_Err_Archive"))?;
    let mut fichier = archive
        .by_index(indice)
        .map_err(|_| Erreur::new("Setup_Err_Archive"))?;
    let mut exe = Vec::new();
    fichier
        .read_to_end(&mut exe)
        .map_err(|_| Erreur::new("Setup_Err_Archive"))?;
    if exe.is_empty() {
        return Err(Erreur::new("Setup_Err_Archive"));
    }
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La clé doit rester celle du launcher (`app_info::CLE_PUBLIQUE_MAJ` dans Mistly-Launcher) :
    /// ici, on vérifie seulement qu'elle se lit.
    #[test]
    fn cle_publique_valide() {
        assert!(minisign_verify::PublicKey::from_base64(CLE_PUBLIQUE).is_ok());
    }

    #[test]
    fn lit_les_canaux_du_site() {
        let json = r#"{
            "release": {"version": "0.5.1", "tag": "0.5.1", "windows": {"url": "https://x/Misty-0.5.1.zip", "size": 10}, "linux": null},
            "beta": {"version": "0.5.2-beta.1", "tag": "0.5.2-beta.1", "windows": {"url": "https://x/Misty-0.5.2-beta.1.zip", "size": 11}},
            "dev": {"version": "0.5.2-dev.7", "tag": "dev-latest", "windows": null}
        }"#;
        let [r, b, d] = lire_canaux_pour(json, "windows").unwrap();
        assert_eq!(r.unwrap().version, "0.5.1");
        let b = b.unwrap();
        assert_eq!(
            (b.url.as_str(), b.taille),
            ("https://x/Misty-0.5.2-beta.1.zip", 11)
        );
        assert!(d.is_none());
        assert!(lire_canaux(r#"{"release": null, "beta": null, "dev": null}"#).is_none());
        // Linux : l'archive .tar.gz de chaque canal
        let linux = r#"{"release": {"version": "0.5.1", "linux": {"url": "https://x/Misty-0.5.1-linux-x86_64.tar.gz", "size": 9}}, "beta": null}"#;
        let [r, b, _] = lire_canaux_pour(linux, "linux").unwrap();
        assert_eq!(r.unwrap().url, "https://x/Misty-0.5.1-linux-x86_64.tar.gz");
        assert!(b.is_none());
        assert!(lire_canaux_pour(linux, "windows").is_none());
        // macOS : null tant qu'un canal n'a pas de version macOS
        let mac = r#"{"release": {"version": "0.5.3", "macos": null}, "dev": {"version": "0.5.4-dev.81", "macos": {"url": "https://x/Misty-0.5.4-dev.81-macos-universal.tar.gz", "size": 9}}}"#;
        let [r, _, d] = lire_canaux_pour(mac, "macos").unwrap();
        assert!(r.is_none());
        assert_eq!(d.unwrap().version, "0.5.4-dev.81");
        assert!(lire_canaux("pas du json").is_none());
    }

    fn archive(chemin: &str) -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file(chemin, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"MZ exe").unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn sort_l_exe_de_l_archive() {
        assert_eq!(
            extraire_exe(&archive("Misty-0.5.2/Misty.exe")).unwrap(),
            b"MZ exe"
        );
        assert!(extraire_exe(&archive("Misty-0.5.2/LICENSE.txt")).is_err());
        assert!(extraire_exe(b"pas un zip").is_err());
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn sort_le_launcher_du_tar_gz() {
        fn tar_gz(fichiers: &[(&str, &[u8])]) -> Vec<u8> {
            let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            let mut tar = tar::Builder::new(gz);
            for (chemin, octets) in fichiers {
                let mut entete = tar::Header::new_gnu();
                entete.set_size(octets.len() as u64);
                entete.set_mode(0o755);
                entete.set_cksum();
                tar.append_data(&mut entete, chemin, *octets).unwrap();
            }
            tar.into_inner().unwrap().finish().unwrap()
        }
        let p = extraire_tar(&tar_gz(&[
            ("Misty-0.5.3/Misty", b"ELF"),
            ("Misty-0.5.3/icone.png", b"PNG"),
            ("Misty-0.5.3/LICENSE.txt", b"..."),
        ]))
        .unwrap();
        assert_eq!(p.exe, b"ELF");
        assert_eq!(p.icone.as_deref(), Some(&b"PNG"[..]));
        // un exe ailleurs qu'à sa place n'est pas pris
        assert!(extraire_tar(&tar_gz(&[("autre/Misty", b"ELF")])).is_err());
        assert!(extraire_tar(b"pas une archive").is_err());
    }

    #[test]
    fn refuse_une_mauvaise_empreinte() {
        let e = verifier(b"zip", &"0".repeat(64), "", CLE_PUBLIQUE).unwrap_err();
        assert_eq!(e.cle, "Setup_Err_Verification");
        // bonne empreinte, signature absente : refusé aussi
        use sha2::{Digest, Sha256};
        let sha = hex::encode(Sha256::digest(b"zip"));
        assert!(verifier(b"zip", &sha, "", CLE_PUBLIQUE).is_err());
    }
}
