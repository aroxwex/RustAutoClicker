use crate::settings::Lang;

#[derive(Clone, Copy)]
pub enum K {
    Activation,
    Clicks,
    ClickRate,
    ClickLimit,
    Misc,
    ActivationKey,
    ActivationMode,
    Hold,
    Toggle,
    Select,
    ChooseApps,
    SelectTip,
    MiddleBtn,
    LeftBtn,
    RightBtn,
    Cps,
    Unlimited,
    UnlimitedTip,
    Random,
    RandomTip,
    Duty,
    DutyTip,
    EnableLimit,
    Maximum,
    ClicksUnit,
    ClickWait,
    MaxRate,
    Instant,
    Autostart,
    Reset,
    Cancel,
    Ok,
    OkTip,
    Exit,
    Ready,
    Running,
    Waiting,
    NoKey,
    PerSec,
    AppsTitle,
    TypeName,
    Add,
    Refresh,
    ClearAll,
    AllApps,
    AllAppsNote,
    NotRunning,
    CapTitle,
    CapHint,
    NoKeyboard,
    AboutText,
    Version,
    License,
    Close,
}

pub fn t(l: Lang, k: K) -> &'static str {
    let a: [&'static str; 2] = match k {
        K::Activation => ["Activation", "Aktivierung"],
        K::Clicks => ["Clicks", "Klicks"],
        K::ClickRate => ["Click rate", "Klickrate"],
        K::ClickLimit => ["Click limit", "Klickbegrenzung"],
        K::Misc => ["Misc", "Sonstiges"],
        K::ActivationKey => ["Activation Key:", "Aktivierungstaste:"],
        K::ActivationMode => ["Activation Mode:", "Aktivierungsmodus:"],
        K::Hold => ["hold", "halten"],
        K::Toggle => ["toggle", "umschalten"],
        K::Select => ["SELECT...", "TASTE WÄHLEN"],
        K::ChooseApps => ["CHOOSE APPS", "APPS WÄHLEN"],
        K::SelectTip => [
            "Click, then press a key, a key combination or a mouse button",
            "Klicken, dann Taste, Tastenkombination oder Maustaste drücken",
        ],
        K::MiddleBtn => [
            "middle Mouse Button (Scroll Wheel)",
            "mittlere Maustaste (Scrollrad)",
        ],
        K::LeftBtn => ["left Mouse Button", "linke Maustaste"],
        K::RightBtn => ["right Mouse Button", "rechte Maustaste"],
        K::Cps => ["Clicks per second", "Klicks pro Sekunde"],
        K::Unlimited => ["unlimited", "unbegrenzt"],
        K::UnlimitedTip => [
            "Runs at the maximum rate (5000 clicks per second)",
            "Läuft mit maximaler Rate (5000 Klicks pro Sekunde)",
        ],
        K::Random => ["random", "zufällig"],
        K::RandomTip => [
            "Adds up to 25% random variation to the click interval",
            "Fügt dem Klickintervall bis zu 25 % Zufall hinzu",
        ],
        K::Duty => ["Click duty cycle:", "Klickgrad:"],
        K::DutyTip => [
            "How long the button stays pressed, as a percentage of each click interval (0 = instant)",
            "Wie lange die Taste gedrückt bleibt, in Prozent des Klickintervalls (0 = sofort)",
        ],
        K::EnableLimit => ["Enable Click Limit", "Klickbegrenzung aktivieren"],
        K::Maximum => ["Maximum", "Maximal"],
        K::ClicksUnit => ["Clicks", "Klicks"],
        K::ClickWait => ["Click / Wait:", "Click / Wait:"],
        K::MaxRate => ["maximum rate", "maximale Rate"],
        K::Instant => ["instant", "sofort"],
        K::Autostart => ["Autostart with Windows", "Mit Windows starten"],
        K::Reset => ["RESET SETTINGS", "ALLES ZURÜCKSETZEN"],
        K::Cancel => ["CANCEL", "ABBRECHEN"],
        K::Ok => ["OK", "OK"],
        K::OkTip => [
            "Hide to the tray (settings are saved automatically)",
            "In den Infobereich minimieren (Einstellungen werden automatisch gespeichert)",
        ],
        K::Exit => ["EXIT", "BEENDEN"],
        K::Ready => ["Ready", "Bereit"],
        K::Running => ["Running", "Läuft"],
        K::Waiting => ["Waiting for the target app", "Warte auf die Ziel-App"],
        K::NoKey => [
            "Select an activation key to start",
            "Aktivierungstaste wählen",
        ],
        K::PerSec => ["clicks/sec", "Klicks/s"],
        K::AppsTitle => ["Choose apps", "Apps wählen"],
        K::TypeName => [
            "or type a name, e.g. game.exe",
            "oder Namen eingeben, z. B. game.exe",
        ],
        K::Add => ["Add", "Hinzufügen"],
        K::Refresh => ["Refresh", "Aktualisieren"],
        K::ClearAll => ["Clear all", "Alle entfernen"],
        K::AllApps => [
            "Activate RustAutoClicker in all apps",
            "RustAutoClicker in allen Apps aktivieren",
        ],
        K::AllAppsNote => [
            "Untick to click only in the apps ticked below. With no app ticked it works everywhere.",
            "Abwählen, um nur in den unten markierten Apps zu klicken. Ohne markierte App funktioniert es überall.",
        ],
        K::NotRunning => ["not running", "nicht gestartet"],
        K::CapTitle => [
            "Press any key or key combination.",
            "Drücke eine beliebige Taste oder Tastenkombination.",
        ],
        K::CapHint => [
            "Esc cancels  ·  release the keys to confirm",
            "Esc bricht ab  ·  Tasten loslassen zum Bestätigen",
        ],
        K::AboutText => [
            "A lightweight auto clicker for Windows, written in Rust.",
            "Ein leichter Auto-Clicker für Windows, geschrieben in Rust.",
        ],
        K::Version => ["Version", "Version"],
        K::License => ["License: MIT", "Lizenz: MIT"],
        K::Close => ["CLOSE", "SCHLIESSEN"],
        K::NoKeyboard => [
            "Keyboard input is not available: only mouse buttons can be assigned.",
            "Tastatureingabe nicht verfügbar: Es können nur Maustasten zugewiesen werden.",
        ],
    };
    a[l.idx()]
}

pub fn hint_hold(l: Lang, key: &str) -> String {
    match l {
        Lang::En => format!("hold {key} to click"),
        Lang::De => format!("zum Klicken {key} gedrückt halten"),
    }
}

pub fn hint_toggle(l: Lang, key: &str) -> String {
    match l {
        Lang::En => format!("press {key} to start / stop"),
        Lang::De => format!("{key} drücken zum Starten / Stoppen"),
    }
}

pub fn milliseconds(l: Lang, value: f64) -> String {
    let text = format!("{value:.1}");
    match l {
        Lang::En => text,
        Lang::De => text.replace('.', ","),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_follows_the_reference_window() {
        let de = Lang::De;
        assert_eq!(t(de, K::Activation), "Aktivierung");
        assert_eq!(t(de, K::ActivationKey), "Aktivierungstaste:");
        assert_eq!(t(de, K::Select), "TASTE WÄHLEN");
        assert_eq!(t(de, K::ChooseApps), "APPS WÄHLEN");
        assert_eq!(t(de, K::ClickLimit), "Klickbegrenzung");
        assert_eq!(t(de, K::Duty), "Klickgrad:");
        assert_eq!(t(de, K::Exit), "BEENDEN");
        assert_eq!(t(de, K::Reset), "ALLES ZURÜCKSETZEN");
    }

    #[test]
    fn decimals_follow_the_language() {
        assert_eq!(milliseconds(Lang::En, 50.0), "50.0");
        assert_eq!(milliseconds(Lang::De, 50.0), "50,0");
    }

    #[test]
    fn hints_contain_the_key() {
        for l in Lang::ALL {
            assert!(hint_hold(l, "MButton").contains("MButton"));
            assert!(hint_toggle(l, "F6").contains("F6"));
        }
    }
}
