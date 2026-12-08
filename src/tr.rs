//! Hyas's own UI text in the user's language. Keys are the English text;
//! `GERMAN` maps them. Text Windows already has (Explorer's menus, column
//! names) comes from Windows instead, see `text.rs`.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    English,
    German,
}

static LANG: AtomicU8 = AtomicU8::new(0);

/// The Windows display language, if Hyas has it (else English).
pub fn system() -> Lang {
    // SAFETY: plain query.
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    if id & 0x3FF == 0x07 { Lang::German } else { Lang::English }
}

pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::German as u8 { Lang::German } else { Lang::English }
}

/// `english` in the current language.
pub fn t(english: &'static str) -> &'static str {
    if lang() == Lang::German {
        if let Some((_, de)) = GERMAN.iter().find(|(en, _)| *en == english) {
            return de;
        }
    }
    english
}

/// `t(english)` with each `{}` replaced by the next argument.
pub fn f(english: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut parts = t(english).split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for part in parts {
        if let Some(a) = args.next() {
            out.push_str(&a.to_string());
        }
        out.push_str(part);
    }
    out
}

const GERMAN: &[(&str, &str)] = &[
    // toolbar
    ("Back (Alt+Left)", "Zurück (Alt+Links)"),
    ("Forward (Alt+Right)", "Vorwärts (Alt+Rechts)"),
    ("Up to parent folder (Alt+Up)", "Eine Ebene nach oben (Alt+Nach-oben)"),
    ("Refresh (F5)", "Aktualisieren (F5)"),
    ("Cut (Ctrl+X)", "Ausschneiden (Strg+X)"),
    ("Copy (Ctrl+C)", "Kopieren (Strg+C)"),
    ("Paste (Ctrl+V)", "Einfügen (Strg+V)"),
    ("Move to...", "Verschieben nach..."),
    ("Copy to...", "Kopieren nach..."),
    ("Restore: undo last operation (Ctrl+Z)", "Wiederherstellen: letzten Vorgang rückgängig machen (Strg+Z)"),
    ("Delete (Del; Shift+Del: permanently)", "Löschen (Entf; Umschalt+Entf: endgültig)"),
    ("Properties (Alt+Enter)", "Eigenschaften (Alt+Eingabe)"),
    ("Open another pane (Ctrl+Shift+S; close this pane: Ctrl+Shift+W)", "Weiteren Bereich öffnen (Strg+Umschalt+S; diesen schließen: Strg+Umschalt+W)"),
    ("Options (Ctrl+,)", "Optionen (Strg+,)"),
    ("Folder sizes: scan this drive (again: stop)", "Ordnergrößen: dieses Laufwerk scannen (erneut: anhalten)"),
    ("Folder sizes of {}: {} items...", "Ordnergrößen von {}: {} Elemente..."),
    // address and search fields
    ("Search (Enter: subfolders)", "Suchen (Eingabe: Unterordner)"),
    ("Type a path", "Pfad eingeben"),
    // status bar
    ("Searching subfolders...", "Unterordner werden durchsucht..."),
    ("{} found in subfolders", "{} in Unterordnern gefunden"),
    ("{} items", "{} Elemente"),
    ("{} selected", "{} ausgewählt"),
    ("{} free of {}", "{} frei von {}"),
    // sidebar
    ("Quick access", "Schnellzugriff"),
    ("This PC", "Dieser PC"),
    ("Network", "Netzwerk"),
    ("Linux", "Linux"),
    ("Open in new tab", "In neuem Tab öffnen"),
    ("Pin to Quick access", "An Schnellzugriff anheften"),
    ("Unpin from Quick access", "Von Schnellzugriff lösen"),
    ("Move up", "Nach oben"),
    ("Move down", "Nach unten"),
    ("&Reset Quick access", "Schnellzugriff &zurücksetzen"),
    // file operations
    ("Move to", "Verschieben nach"),
    ("Copy to", "Kopieren nach"),
    ("New folder", "Neuer Ordner"),
    ("New folder ({})", "Neuer Ordner ({})"),
    ("Could not create a folder here.\n\n{}", "Hier kann kein Ordner erstellt werden.\n\n{}"),
    ("Could not undo the last operation.\n\n{}", "Der letzte Vorgang konnte nicht rückgängig gemacht werden.\n\n{}"),
    ("Could not rename {} back.\n\n{}", "{} konnte nicht zurückbenannt werden.\n\n{}"),
    ("{} already exists again.", "{} ist bereits wieder vorhanden."),
    ("{} is no longer in the Recycle Bin.", "{} ist nicht mehr im Papierkorb."),
    ("Could not restore {}.\n\n{}", "{} konnte nicht wiederhergestellt werden.\n\n{}"),
    // dialogs
    ("OK", "OK"),
    ("Cancel", "Abbrechen"),
    ("About Hyas...", "Info über Hyas..."),
    ("About Hyas", "Info über Hyas"),
    (
        "Version {}\n\nA fast native Win32 file manager over the Atlas core.\n\nLicensed under the GNU AGPL v3 or later.",
        "Version {}\n\nEin schneller nativer Win32-Dateimanager auf Basis des Atlas-Kerns.\n\nLizenziert unter der GNU AGPL v3 oder neuer.",
    ),
    ("Based on Atlas by neondeex:", "Basiert auf Atlas von neondeex:"),
    // options
    ("Options...", "Optionen..."),
    ("Options", "Optionen"),
    ("Appearance", "Darstellung"),
    ("Design:", "Design:"),
    ("Like Windows", "Wie Windows"),
    ("Light", "Hell"),
    ("Dark", "Dunkel"),
    ("Language:", "Sprache:"),
    ("Toolbar icons:", "Symbolleiste:"),
    ("Small", "Klein"),
    ("Medium", "Mittel"),
    ("Large", "Groß"),
    ("On start:", "Beim Start:"),
    ("Restore the last session", "Letzte Sitzung wiederherstellen"),
    ("Open this folder:", "Diesen Ordner öffnen:"),
    ("Start folder", "Startordner"),
    ("Folders", "Ordner"),
    ("Show hidden files", "Ausgeblendete Elemente anzeigen"),
    ("Recycle Bin", "Papierkorb"),
    ("&Restore", "&Wiederherstellen"),
    ("&Delete", "&Löschen"),
    ("Empty Recycle &Bin", "&Papierkorb leeren"),
    ("Permanently delete \"{}\"?", "\"{}\" endgültig löschen?"),
    ("Permanently delete these {} items?", "Diese {} Elemente endgültig löschen?"),
    ("{} already exists.", "{} ist bereits vorhanden."),
    ("Could not delete {}.\n\n{}", "{} konnte nicht gelöscht werden.\n\n{}"),
    ("Date deleted", "Löschdatum"),
    ("Original location", "Ursprünglicher Ort"),
    ("Show empty drives (no disc or card)", "Leere Laufwerke anzeigen (ohne Datenträger)"),
    ("Calculate folder sizes automatically (SSD and NVMe drives)", "Ordnergrößen automatisch berechnen (SSD- und NVMe-Laufwerke)"),
    ("Folders in lists:", "Ordner in Listen:"),
    ("First", "Zuerst"),
    ("Last", "Zuletzt"),
    ("Mixed with files", "Mit Dateien gemischt"),
    ("Diagnostics", "Diagnose"),
    ("Write a diagnostic log (hyas.log in the settings folder)", "Diagnoseprotokoll schreiben (hyas.log im Einstellungsordner)"),
    ("Open settings folder", "Einstellungsordner öffnen"),
    // Explorer's own texts, used when Hyas runs in another language than Windows
    ("&View", "&Ansicht"),
    ("S&ort by", "S&ortieren nach"),
    ("R&efresh", "A&ktualisieren"),
    ("&Paste", "&Einfügen"),
    ("Paste &shortcut", "&Verknüpfung einfügen"),
    ("&Ascending", "A&ufsteigend"),
    ("&Descending", "&Absteigend"),
    ("E&xtra large icons", "E&xtra große Symbole"),
    ("&Large icons", "Gr&oße Symbole"),
    ("&Medium icons", "&Mittelgroße Symbole"),
    ("&Small icons", "&Kleine Symbole"),
    ("L&ist", "&Liste"),
    ("&Details", "&Details"),
    ("&Tiles", "Ka&cheln"),
    ("Co&ntent", "Inhal&t"),
    ("&Undo\tCtrl+Z", "&Rückgängig\tStrg+Z"),
    ("&Undo {}\tCtrl+Z", "{} &rückgängig machen\tStrg+Z"),
    ("Move", "Verschieben"),
    ("Copy", "Kopieren"),
    ("Delete", "Löschen"),
    ("Rename", "Umbenennen"),
    ("New", "Neu"),
    ("Name", "Name"),
    ("Date modified", "Änderungsdatum"),
    ("Type", "Typ"),
    ("Size", "Größe"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_entries_are_unique_and_keep_placeholders() {
        for (i, (en, de)) in GERMAN.iter().enumerate() {
            assert!(GERMAN[..i].iter().all(|(e, _)| e != en), "duplicate key {en:?}");
            assert_eq!(en.matches("{}").count(), de.matches("{}").count(), "placeholders differ: {en:?}");
            assert_eq!(en.contains('&'), de.contains('&'), "accelerator differs: {en:?}");
        }
        set(Lang::German);
        assert_eq!(f("{} free of {}", &[&"1 GB", &"2 GB"]), "1 GB frei von 2 GB");
        assert_eq!(t("not translated"), "not translated");
        set(Lang::English);
        assert_eq!(f("{} items", &[&3]), "3 items");
    }
}
