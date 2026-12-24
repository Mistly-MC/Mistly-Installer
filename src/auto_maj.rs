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
//! Mise à jour de l'installateur lui-même : au démarrage, il demande à GitHub la dernière release
//! de Mistly-Installer. Si elle est plus récente, la fenêtre propose de la prendre ; l'exe est
//! alors téléchargé, comparé à son `.sha256`, mis à la place de celui-ci, puis relancé.
//!
//! Windows ne laisse pas écraser un exe qui tourne, mais le laisse renommer : l'ancien devient
//! `Mistly-Setup.exe.old`, supprimé au démarrage suivant. Sous Linux, le nouveau remplace
//! l'ancien d'un coup (`rename`). Sous macOS, l'installateur est souvent ouvert depuis son image
//! disque, où rien ne s'écrit : la nouvelle application est posée dans un dossier temporaire, et
//! ouverte de là.

use std::io::Read;
use std::path::{Path, PathBuf};

/// La dernière release publiée (les pré-releases n'en font pas partie).
const URL_DERNIERE: &str =
    "https://api.github.com/repos/Mistly-MC/Mistly-Installer/releases/latest";

/// L'exe de l'installateur dans la release (nom fixe), et l'archive sous Linux.
const NOM_ASSET: &str = if cfg!(windows) {
    "Mistly-Setup.exe"
} else if cfg!(target_os = "macos") {
    "Mistly-Setup-macos-universal.tar.gz"
} else {
    "Mistly-Setup-linux-x86_64.tar.gz"
};

/// Au-delà, le fichier n'est pas l'installateur.
const TAILLE_MAX: u64 = 64 * 1024 * 1024;

/// Une version plus récente de l'installateur.
#[derive(Debug, Clone, PartialEq)]
pub struct Nouvelle {
    pub version: String,
    url: String,
}

/// La release plus récente que `actuelle`, s'il y en a une (None aussi sans réseau).
pub fn chercher(actuelle: &str) -> Option<Nouvelle> {
    let json = crate::telechargement::client()
        .ok()?
        .get(URL_DERNIERE)
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .ok()?;
    lire_release(&json).filter(|n| crate::plus_recente(&n.version, actuelle))
}

/// La version (le tag, sans « v ») et l'adresse de l'exe dans la réponse de GitHub.
fn lire_release(json: &str) -> Option<Nouvelle> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = release["tag_name"]
        .as_str()?
        .trim_start_matches('v')
        .to_string();
    let url = release["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"].as_str() == Some(NOM_ASSET))?["browser_download_url"]
        .as_str()?
        .to_string();
    (!version.is_empty() && url.starts_with("https://")).then_some(Nouvelle { version, url })
}

/// Télécharge et vérifie la nouvelle version, la met à la place de cet exe et la relance.
/// Ok : le nouvel installateur est lancé, celui-ci doit se fermer.
#[cfg(not(target_os = "macos"))]
pub fn installer(nouvelle: &Nouvelle) -> Result<(), String> {
    let octets = telecharger(nouvelle)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    remplacer(&exe, &octets)?;
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new(&exe)
        .args(arguments)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// L'application de l'installateur (macOS).
#[cfg(target_os = "macos")]
const APPLICATION: &str = "Mistly Setup.app";

/// macOS : la nouvelle application, dans un dossier temporaire à elle, puis ouverte.
#[cfg(target_os = "macos")]
pub fn installer(nouvelle: &Nouvelle) -> Result<(), String> {
    let archive = telecharger(nouvelle)?;
    let dossier = std::env::temp_dir().join(format!(
        "mistly-setup-{}-{}",
        nouvelle.version,
        std::process::id()
    ));
    let application = crate::application::installer(&archive, APPLICATION, &dossier)
        .map_err(|e| e.to_string())?;
    // -n : une nouvelle fenêtre, pas celle-ci
    let ouverte = std::process::Command::new("/usr/bin/open")
        .arg("-n")
        .arg(&application)
        .arg("--args")
        .args(std::env::args().skip(1))
        .status()
        .map_err(|e| e.to_string())?;
    if ouverte.success() {
        Ok(())
    } else {
        Err(format!("open : {ouverte}"))
    }
}

/// Le nouvel exe (macOS : l'archive de l'application), téléchargé et vérifié.
fn telecharger(nouvelle: &Nouvelle) -> Result<Vec<u8>, String> {
    let client = crate::telechargement::client().map_err(|e| e.to_string())?;
    let recevoir = |url: &str| -> Result<Vec<u8>, String> {
        let reponse = client
            .get(url)
            .timeout(std::time::Duration::from_secs(120))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?;
        let mut octets = Vec::new();
        reponse
            .take(TAILLE_MAX + 1)
            .read_to_end(&mut octets)
            .map_err(|e| e.to_string())?;
        if octets.len() as u64 > TAILLE_MAX {
            return Err("fichier trop grand".into());
        }
        Ok(octets)
    };
    let octets = recevoir(&nouvelle.url)?;
    let sha256 = String::from_utf8(recevoir(&format!("{}.sha256", nouvelle.url))?)
        .map_err(|e| e.to_string())?;
    verifier(&octets, &sha256)?;
    #[cfg(not(any(windows, target_os = "macos")))]
    let octets = extraire(&octets)?;

    Ok(octets)
}

/// L'empreinte SHA-256 du fichier est celle publiée à côté.
fn verifier(octets: &[u8], sha256: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let attendu = sha256
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if attendu.is_empty() || attendu != hex::encode(Sha256::digest(octets)) {
        return Err("empreinte SHA-256 différente".into());
    }
    Ok(())
}

/// Linux : l'exe `Mistly-Setup` dans le .tar.gz.
#[cfg(not(any(windows, target_os = "macos")))]
fn extraire(archive: &[u8]) -> Result<Vec<u8>, String> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entree in tar.entries().map_err(|e| e.to_string())? {
        let mut entree = entree.map_err(|e| e.to_string())?;
        let nom = entree.path().map_err(|e| e.to_string())?;
        if nom.file_name().is_some_and(|n| n == "Mistly-Setup") {
            let mut exe = Vec::new();
            entree.read_to_end(&mut exe).map_err(|e| e.to_string())?;
            return Ok(exe);
        }
    }
    Err("Mistly-Setup absent de l'archive".into())
}

/// L'ancien exe mis de côté pendant la mise à jour.
fn chemin_ancien(exe: &Path) -> PathBuf {
    let mut nom = exe.as_os_str().to_owned();
    nom.push(".old");
    PathBuf::from(nom)
}

/// Met `octets` à la place de `exe` (l'exe qui tourne).
#[cfg(not(target_os = "macos"))]
fn remplacer(exe: &Path, octets: &[u8]) -> Result<(), String> {
    let mut nouveau = exe.as_os_str().to_owned();
    nouveau.push(".new");
    let nouveau = PathBuf::from(nouveau);
    std::fs::write(&nouveau, octets).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&nouveau, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(windows)]
    {
        let ancien = chemin_ancien(exe);
        let _ = std::fs::remove_file(&ancien);
        if let Err(e) = std::fs::rename(exe, &ancien) {
            let _ = std::fs::remove_file(&nouveau);
            return Err(e.to_string());
        }
        if let Err(e) = std::fs::rename(&nouveau, exe) {
            // l'installateur reste celui d'avant
            let _ = std::fs::rename(&ancien, exe);
            let _ = std::fs::remove_file(&nouveau);
            return Err(e.to_string());
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(&nouveau, exe).map_err(|e| {
        let _ = std::fs::remove_file(&nouveau);
        e.to_string()
    })?;
    Ok(())
}

/// Supprime l'ancien exe d'une mise à jour (Windows : l'ancien processus peut mettre un moment à
/// se fermer, d'où quelques essais).
pub fn nettoyer() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let ancien = chemin_ancien(&exe);
    for _ in 0..20 {
        if !ancien.exists() || std::fs::remove_file(&ancien).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_la_derniere_release() {
        let json = format!(
            r#"{{"tag_name":"1.3.0","assets":[
                {{"name":"Mistly-Setup-1.3.0.exe","browser_download_url":"https://x/a"}},
                {{"name":"{NOM_ASSET}","browser_download_url":"https://x/b"}}]}}"#
        );
        assert_eq!(
            lire_release(&json),
            Some(Nouvelle {
                version: "1.3.0".into(),
                url: "https://x/b".into()
            })
        );
        // pas l'exe attendu, ou pas en https : rien
        assert_eq!(lire_release(r#"{"tag_name":"1.3.0","assets":[]}"#), None);
        let http = json.replace("https://x/b", "http://x/b");
        assert_eq!(lire_release(&http), None);
    }

    #[test]
    fn verifie_l_empreinte() {
        let sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verifier(b"hello", &format!("{sha}  Mistly-Setup.exe\n")).is_ok());
        assert!(verifier(b"hellO", sha).is_err());
        assert!(verifier(b"hello", "").is_err());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn remplace_l_exe() {
        let dossier = std::env::temp_dir().join(format!("mistly-setup-maj-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let exe = dossier.join("Mistly-Setup.exe");
        std::fs::write(&exe, b"ancien").unwrap();
        remplacer(&exe, b"nouveau").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"nouveau");
        let _ = std::fs::remove_dir_all(&dossier);
    }

    /// Avec Internet : la dernière release se trouve, se télécharge et se vérifie.
    #[test]
    #[ignore]
    fn telecharge_la_derniere_release() {
        let n = chercher("0.0.1").expect("release");
        let exe = telecharger(&n).expect("téléchargement vérifié");
        assert!(exe.len() > 1_000_000);
        println!("{} : {} octets", n.version, exe.len());
    }
}
