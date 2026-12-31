//! Curated plain-English catalog of everyday apps and starter WebApps.
//!
//! Entries are organized by what people want to *do* ("Video calls with family",
//! "Write letters and budgets") rather than technical Linux package names.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    All,
    StayInTouch,
    BrowseAndWatch,
    WriteAndOrganize,
    PhotosAndCreativity,
    GamesAndRelax,
    HelpAndTools,
}

impl Category {
    pub const ALL_TABS: &'static [Category] = &[
        Category::All,
        Category::StayInTouch,
        Category::BrowseAndWatch,
        Category::WriteAndOrganize,
        Category::PhotosAndCreativity,
        Category::GamesAndRelax,
        Category::HelpAndTools,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::All => "Popular",
            Category::StayInTouch => "Stay in Touch",
            Category::BrowseAndWatch => "Web & Video",
            Category::WriteAndOrganize => "Write & Docs",
            Category::PhotosAndCreativity => "Photos",
            Category::GamesAndRelax => "Games & Books",
            Category::HelpAndTools => "Tools",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Category::All => "Trusted everyday apps and websites, explained in plain English.",
            Category::StayInTouch => "Video calls, text messaging, and email with family and friends.",
            Category::BrowseAndWatch => "Web browsers, videos, music, and podcasts.",
            Category::WriteAndOrganize => "Letters, budgets, scanning documents, and safe passwords.",
            Category::PhotosAndCreativity => "View, organize, and touch up family photos or artwork.",
            Category::GamesAndRelax => "Classic card games, puzzles, and comfortable reading.",
            Category::HelpAndTools => "Screen-sharing help from family, PDFs, and sending phone photos.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    /// Installed from Flathub via `flatpak install --user`.
    Flatpak {
        app_id: &'static str,
        /// Optional native command or desktop IDs to detect preinstalled RPM copies
        /// (for example, Fedora's preinstalled Firefox).
        native_cmds: &'static [&'static str],
    },
    /// Lightweight desktop shortcut that opens a website in its own app window.
    CuratedWebApp {
        slug: &'static str,
        url: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub name: &'static str,
    pub plain_summary: &'static str,
    pub detail: &'static str,
    pub category: Category,
    #[allow(dead_code)]
    pub fallback_icon: &'static str,
    pub accent_hex: &'static str,
    pub keywords: &'static [&'static str],
    pub kind: AppKind,
}

impl CatalogEntry {
    /// Unique identifier used for lookup and COSMIC favorites pinning.
    pub fn desktop_id(&self) -> String {
        match self.kind {
            AppKind::Flatpak { app_id, .. } => app_id.to_string(),
            AppKind::CuratedWebApp { slug, .. } => format!("poiema-webapp-{slug}"),
        }
    }

    pub fn is_webapp(&self) -> bool {
        matches!(self.kind, AppKind::CuratedWebApp { .. })
    }

    /// Plain-English search across name, summary, detail, category, and keywords.
    pub fn matches_query(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let haystack = format!(
            "{} {} {} {} {}",
            self.name,
            self.plain_summary,
            self.detail,
            self.category.label(),
            self.keywords.join(" ")
        )
        .to_lowercase();

        q.split_whitespace().all(|token| haystack.contains(token))
    }
}

pub const CATALOG: &[CatalogEntry] = &[
    // --- Stay in Touch ---
    CatalogEntry {
        name: "Zoom",
        plain_summary: "Video calls with family, friends, and doctors",
        detail: "Join or host video calls and family catch-ups with one click.",
        category: Category::StayInTouch,
        fallback_icon: "camera-web-symbolic",
        accent_hex: "#2D8CFF",
        keywords: &["video", "call", "family", "meeting", "telehealth", "doctor", "webcam"],
        kind: AppKind::Flatpak {
            app_id: "us.zoom.Zoom",
            native_cmds: &["zoom"],
        },
    },
    CatalogEntry {
        name: "Thunderbird",
        plain_summary: "All your email accounts in one clean mailbox",
        detail: "Works with Gmail, Outlook, Yahoo, and iCloud with large readable text.",
        category: Category::StayInTouch,
        fallback_icon: "mail-unread-symbolic",
        accent_hex: "#1565C0",
        keywords: &["email", "mail", "inbox", "gmail", "outlook", "yahoo", "messages"],
        kind: AppKind::Flatpak {
            app_id: "org.mozilla.Thunderbird",
            native_cmds: &["thunderbird"],
        },
    },
    CatalogEntry {
        name: "Signal",
        plain_summary: "Private text messages and voice or video calls",
        detail: "Safe, ad-free messaging and calling synced with Signal on your phone.",
        category: Category::StayInTouch,
        fallback_icon: "user-available-symbolic",
        accent_hex: "#3A76F0",
        keywords: &["chat", "text", "message", "call", "family", "private"],
        kind: AppKind::Flatpak {
            app_id: "org.signal.Signal",
            native_cmds: &["signal-desktop"],
        },
    },
    CatalogEntry {
        name: "Gmail",
        plain_summary: "Open your Google email in its own dedicated window",
        detail: "Installs instantly as a lightweight WebApp—no big download needed.",
        category: Category::StayInTouch,
        fallback_icon: "mail-unread-symbolic",
        accent_hex: "#D93025",
        keywords: &["google", "email", "mail", "inbox", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "gmail",
            url: "https://mail.google.com",
        },
    },
    CatalogEntry {
        name: "WhatsApp",
        plain_summary: "Text and share family photos right from your desktop",
        detail: "Connects to WhatsApp on your phone in its own tidy app window.",
        category: Category::StayInTouch,
        fallback_icon: "user-available-symbolic",
        accent_hex: "#1F9D55",
        keywords: &["chat", "text", "family", "messages", "phone", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "whatsapp",
            url: "https://web.whatsapp.com",
        },
    },
    CatalogEntry {
        name: "Outlook Mail",
        plain_summary: "Read your Microsoft, Outlook, or Hotmail inbox",
        detail: "Opens your Microsoft email directly in its own distraction-free window.",
        category: Category::StayInTouch,
        fallback_icon: "mail-unread-symbolic",
        accent_hex: "#0078D4",
        keywords: &["microsoft", "hotmail", "live", "email", "mail", "inbox", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "outlook-mail",
            url: "https://outlook.live.com",
        },
    },

    // --- Browse & Watch ---
    CatalogEntry {
        name: "Google Chrome",
        plain_summary: "Fast, familiar web browser for everyday websites",
        detail: "Great compatibility with banking, streaming, and video-call websites.",
        category: Category::BrowseAndWatch,
        fallback_icon: "web-browser-symbolic",
        accent_hex: "#1A73E8",
        keywords: &["internet", "browser", "web", "google", "sites"],
        kind: AppKind::Flatpak {
            app_id: "com.google.Chrome",
            native_cmds: &["google-chrome", "google-chrome-stable"],
        },
    },
    CatalogEntry {
        name: "Firefox",
        plain_summary: "Privacy-focused web browser with built-in Reader View",
        detail: "Clean reading mode makes news articles and recipes easy on the eyes.",
        category: Category::BrowseAndWatch,
        fallback_icon: "web-browser-symbolic",
        accent_hex: "#E66000",
        keywords: &["internet", "browser", "web", "mozilla", "reader", "privacy"],
        kind: AppKind::Flatpak {
            app_id: "org.mozilla.firefox",
            native_cmds: &["firefox"],
        },
    },
    CatalogEntry {
        name: "YouTube",
        plain_summary: "Watch videos, tutorials, sermons, and news",
        detail: "Opens YouTube cleanly as its own app without extra browser clutter.",
        category: Category::BrowseAndWatch,
        fallback_icon: "video-display-symbolic",
        accent_hex: "#CC0000",
        keywords: &["video", "watch", "movies", "music", "news", "tutorials", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "youtube",
            url: "https://www.youtube.com",
        },
    },
    CatalogEntry {
        name: "VLC Media Player",
        plain_summary: "Play almost any home video, DVD, or music file",
        detail: "Simple, reliable player for videos saved on your computer or USB stick.",
        category: Category::BrowseAndWatch,
        fallback_icon: "video-x-generic-symbolic",
        accent_hex: "#E86E00",
        keywords: &["video", "movie", "dvd", "music", "mp4", "mp3", "player"],
        kind: AppKind::Flatpak {
            app_id: "org.videolan.VLC",
            native_cmds: &["vlc"],
        },
    },
    CatalogEntry {
        name: "Spotify",
        plain_summary: "Listen to music, albums, and podcasts",
        detail: "Stream millions of songs and radio stations with simple playback controls.",
        category: Category::BrowseAndWatch,
        fallback_icon: "audio-x-generic-symbolic",
        accent_hex: "#1DB954",
        keywords: &["music", "songs", "radio", "podcasts", "audio", "listen"],
        kind: AppKind::Flatpak {
            app_id: "com.spotify.Client",
            native_cmds: &["spotify"],
        },
    },

    // --- Write & Organize ---
    CatalogEntry {
        name: "LibreOffice",
        plain_summary: "Write letters, create budgets, and open Word or Excel files",
        detail: "Complete free office suite—no subscription required.",
        category: Category::WriteAndOrganize,
        fallback_icon: "x-office-document-symbolic",
        accent_hex: "#18A303",
        keywords: &["word", "excel", "powerpoint", "document", "letter", "spreadsheet", "budget", "office"],
        kind: AppKind::Flatpak {
            app_id: "org.libreoffice.LibreOffice",
            native_cmds: &["libreoffice"],
        },
    },
    CatalogEntry {
        name: "Google Docs",
        plain_summary: "Write and share letters or notes online with Google",
        detail: "Saves automatically to your Google account so you never lose a draft.",
        category: Category::WriteAndOrganize,
        fallback_icon: "x-office-document-symbolic",
        accent_hex: "#1A73E8",
        keywords: &["write", "word", "document", "letter", "notes", "google", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "google-docs",
            url: "https://docs.google.com",
        },
    },
    CatalogEntry {
        name: "Document Scanner",
        plain_summary: "Scan paper letters, receipts, and photos from your printer",
        detail: "One-button scanning to PDF or image files with automatic cropping.",
        category: Category::WriteAndOrganize,
        fallback_icon: "scanner-symbolic",
        accent_hex: "#0369A1",
        keywords: &["scan", "scanner", "printer", "paper", "receipt", "pdf"],
        kind: AppKind::Flatpak {
            app_id: "org.gnome.SimpleScan",
            native_cmds: &["simple-scan"],
        },
    },
    CatalogEntry {
        name: "Bitwarden",
        plain_summary: "Safely remember all your passwords in one vault",
        detail: "Keep website logins secure and easy to find without sticky notes.",
        category: Category::WriteAndOrganize,
        fallback_icon: "dialog-password-symbolic",
        accent_hex: "#175DDC",
        keywords: &["password", "passwords", "login", "vault", "security", "safe"],
        kind: AppKind::Flatpak {
            app_id: "com.bitwarden.desktop",
            native_cmds: &["bitwarden"],
        },
    },

    // --- Photos & Creativity ---
    CatalogEntry {
        name: "Google Photos",
        plain_summary: "Browse and share your family photo albums online",
        detail: "Opens your Google Photos library directly in a clean full window.",
        category: Category::PhotosAndCreativity,
        fallback_icon: "image-x-generic-symbolic",
        accent_hex: "#EA4335",
        keywords: &["photos", "pictures", "albums", "family", "camera", "google", "webapp"],
        kind: AppKind::CuratedWebApp {
            slug: "google-photos",
            url: "https://photos.google.com",
        },
    },
    CatalogEntry {
        name: "Shotwell",
        plain_summary: "Organize and touch up photos from your camera or phone",
        detail: "Crop, straighten, fix red-eye, and sort family pictures by date.",
        category: Category::PhotosAndCreativity,
        fallback_icon: "image-x-generic-symbolic",
        accent_hex: "#2563EB",
        keywords: &["photos", "pictures", "camera", "edit", "crop", "organize", "albums"],
        kind: AppKind::Flatpak {
            app_id: "org.gnome.Shotwell",
            native_cmds: &["shotwell"],
        },
    },
    CatalogEntry {
        name: "Drawing",
        plain_summary: "Simple picture editor for quick cropping and annotations",
        detail: "Easy, familiar drawing and photo-markup tool similar to Microsoft Paint.",
        category: Category::PhotosAndCreativity,
        fallback_icon: "applications-graphics-symbolic",
        accent_hex: "#7C3AED",
        keywords: &["paint", "draw", "picture", "crop", "resize", "image", "edit"],
        kind: AppKind::Flatpak {
            app_id: "com.github.maoschanz.drawing",
            native_cmds: &["drawing"],
        },
    },
    CatalogEntry {
        name: "Krita",
        plain_summary: "Digital painting, sketching, and illustration studio",
        detail: "Full-featured creative studio for painting and artwork.",
        category: Category::PhotosAndCreativity,
        fallback_icon: "applications-graphics-symbolic",
        accent_hex: "#C026D3",
        keywords: &["art", "paint", "sketch", "draw", "creative", "illustration"],
        kind: AppKind::Flatpak {
            app_id: "org.kde.krita",
            native_cmds: &["krita"],
        },
    },

    // --- Games & Reading ---
    CatalogEntry {
        name: "AisleRiot Solitaire",
        plain_summary: "Klondike, FreeCell, Spider, and 80+ classic card games",
        detail: "No ads, no popups, no subscriptions—just classic card games.",
        category: Category::GamesAndRelax,
        fallback_icon: "applications-games-symbolic",
        accent_hex: "#15803D",
        keywords: &["solitaire", "cards", "freecell", "spider", "klondike", "games", "relax"],
        kind: AppKind::Flatpak {
            app_id: "org.gnome.Aisleriot",
            native_cmds: &["sol"],
        },
    },
    CatalogEntry {
        name: "Sudoku",
        plain_summary: "Relaxing number puzzles from easy to challenging",
        detail: "Clean, ad-free Sudoku with gentle hints whenever you want one.",
        category: Category::GamesAndRelax,
        fallback_icon: "applications-games-symbolic",
        accent_hex: "#0284C7",
        keywords: &["puzzle", "numbers", "game", "brain", "relax"],
        kind: AppKind::Flatpak {
            app_id: "org.gnome.Sudoku",
            native_cmds: &["gnome-sudoku"],
        },
    },
    CatalogEntry {
        name: "Mahjongg",
        plain_summary: "Classic tile-matching puzzle game",
        detail: "Clear, crisp tiles with multiple board layouts and zero distractions.",
        category: Category::GamesAndRelax,
        fallback_icon: "applications-games-symbolic",
        accent_hex: "#B45309",
        keywords: &["tiles", "puzzle", "mahjong", "game", "relax"],
        kind: AppKind::Flatpak {
            app_id: "org.gnome.Mahjongg",
            native_cmds: &["gnome-mahjongg"],
        },
    },
    CatalogEntry {
        name: "Foliate",
        plain_summary: "Comfortable e-book reader with large adjustable text",
        detail: "Read EPUB books with warm page themes, bookmarks, and big fonts.",
        category: Category::GamesAndRelax,
        fallback_icon: "accessories-dictionary-symbolic",
        accent_hex: "#0F766E",
        keywords: &["books", "ebook", "epub", "read", "reading", "library", "kindle"],
        kind: AppKind::Flatpak {
            app_id: "com.github.johnfactotum.Foliate",
            native_cmds: &["foliate"],
        },
    },

    // --- Help & Tools ---
    CatalogEntry {
        name: "RustDesk",
        plain_summary: "Let a trusted family member see your screen and help you",
        detail: "Simple one-time code screen sharing that only connects when you approve.",
        category: Category::HelpAndTools,
        fallback_icon: "computer-symbolic",
        accent_hex: "#0F4C81",
        keywords: &["remote", "help", "support", "screen", "share", "family", "tech"],
        kind: AppKind::Flatpak {
            app_id: "com.rustdesk.RustDesk",
            native_cmds: &["rustdesk"],
        },
    },
    CatalogEntry {
        name: "LocalSend",
        plain_summary: "Send photos and files wirelessly between your phone and PC",
        detail: "Works over your home Wi-Fi with iPhone and Android—no cables or accounts.",
        category: Category::HelpAndTools,
        fallback_icon: "folder-publicshare-symbolic",
        accent_hex: "#0D9488",
        keywords: &["transfer", "phone", "iphone", "android", "photos", "airdrop", "share", "files"],
        kind: AppKind::Flatpak {
            app_id: "org.localsend.localsend_app",
            native_cmds: &["localsend_app"],
        },
    },
    CatalogEntry {
        name: "PDF Arranger",
        plain_summary: "Combine, reorder, or rotate pages in PDF documents",
        detail: "Easily fix sideways scans or merge medical and tax PDFs into one file.",
        category: Category::HelpAndTools,
        fallback_icon: "x-office-document-symbolic",
        accent_hex: "#B91C1C",
        keywords: &["pdf", "merge", "split", "rotate", "pages", "document", "forms"],
        kind: AppKind::Flatpak {
            app_id: "com.github.jeromerobert.pdfarranger",
            native_cmds: &["pdfarranger"],
        },
    },
];

/// Starter suggestions shown as one-click chips in the Website-to-WebApp tab.
pub const WEBAPP_STARTERS: &[(&str, &str)] = &[
    ("Facebook", "https://www.facebook.com"),
    ("Amazon", "https://www.amazon.com"),
    ("Netflix", "https://www.netflix.com"),
    ("Wikipedia", "https://www.wikipedia.org"),
    ("Bible Gateway", "https://www.biblegateway.com"),
    ("Weather.com", "https://weather.com"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputerActionKind {
    Files,
    Settings,
    Wallpaper,
    Layout,
    Accounts,
    RemoteHelp,
    Backups,
    Welcome,
}

#[derive(Debug, Clone, Copy)]
pub struct ComputerAction {
    pub kind: ComputerActionKind,
    pub name: &'static str,
    pub summary: &'static str,
    pub icon_name: &'static str,
    pub accent_hex: &'static str,
    pub keywords: &'static [&'static str],
}

pub const COMPUTER_ACTIONS: &[ComputerAction] = &[
    ComputerAction {
        kind: ComputerActionKind::Files,
        name: "Files & Photos",
        summary: "Documents, pictures, and cloud folders",
        icon_name: "poiema-files",
        accent_hex: "#0369A1",
        keywords: &["files", "folders", "documents", "photos", "pictures", "downloads", "usb"],
    },
    ComputerAction {
        kind: ComputerActionKind::Settings,
        name: "Settings",
        summary: "Text size, Wi-Fi, sound, and printers",
        icon_name: "poiema-settings",
        accent_hex: "#1D4ED8",
        keywords: &["settings", "wifi", "wi-fi", "internet", "printer", "sound", "volume", "display", "text", "bluetooth"],
    },
    ComputerAction {
        kind: ComputerActionKind::Wallpaper,
        name: "Wallpaper",
        summary: "Change your desktop background picture in Settings",
        icon_name: "poiema-settings",
        accent_hex: "#1D4ED8",
        keywords: &["wallpaper", "wallpapers", "background", "backdrop", "desktop", "picture", "screen"],
    },
    ComputerAction {
        kind: ComputerActionKind::Layout,
        name: "Desktop Look",
        summary: "Switch between Easy Read, Breeze, Ember, and Horizon",
        icon_name: "poiema-layout-picker",
        accent_hex: "#5B21B6",
        keywords: &["layout", "look", "theme", "easy", "read", "breeze", "ember", "horizon", "taskbar", "dock"],
    },
    ComputerAction {
        kind: ComputerActionKind::Accounts,
        name: "Online Accounts",
        summary: "Connect Google, Outlook, or Nextcloud",
        icon_name: "preferences-desktop-online-accounts",
        accent_hex: "#1565C0",
        keywords: &["account", "accounts", "google", "microsoft", "outlook", "nextcloud", "calendar", "sign"],
    },
    ComputerAction {
        kind: ComputerActionKind::RemoteHelp,
        name: "Get Remote Help",
        summary: "Let a trusted family member see your screen",
        icon_name: "com.rustdesk.RustDesk",
        accent_hex: "#0F766E",
        keywords: &["help", "remote", "support", "family", "screen", "share", "rustdesk", "fix"],
    },
    ComputerAction {
        kind: ComputerActionKind::Backups,
        name: "Personal Backups",
        summary: "Back up your personal files anytime",
        icon_name: "org.gnome.DejaDup",
        accent_hex: "#15803D",
        keywords: &["backup", "backups", "protect", "restore", "drive", "safety", "deja"],
    },
    ComputerAction {
        kind: ComputerActionKind::Welcome,
        name: "Welcome Guide",
        summary: "Reopen the Project Poiema setup guide",
        icon_name: "poiema-welcome",
        accent_hex: "#1565C0",
        keywords: &["welcome", "guide", "start", "setup", "tour", "new"],
    },
];

pub fn filter_computer_actions(query: &str) -> Vec<&'static ComputerAction> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    COMPUTER_ACTIONS
        .iter()
        .filter(|action| {
            let haystack = format!(
                "{} {} {}",
                action.name,
                action.summary,
                action.keywords.join(" ")
            )
            .to_lowercase();
            q.split_whitespace().all(|tok| haystack.contains(tok))
        })
        .collect()
}

pub fn filter_catalog(category: Category, query: &str) -> Vec<&'static CatalogEntry> {
    let trimmed = query.trim();
    CATALOG
        .iter()
        .filter(|entry| {
            let cat_ok = category == Category::All || !trimmed.is_empty() || entry.category == category;
            cat_ok && entry.matches_query(trimmed)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_english_search_finds_goals() {
        let hits = filter_catalog(Category::All, "video calls family");
        assert!(hits.iter().any(|e| e.name == "Zoom"));

        let hits = filter_catalog(Category::All, "word excel");
        assert!(hits.iter().any(|e| e.name == "LibreOffice"));

        let hits = filter_catalog(Category::All, "remote help");
        assert!(hits.iter().any(|e| e.name == "RustDesk"));
    }

    #[test]
    fn search_overrides_category_filter() {
        let hits = filter_catalog(Category::GamesAndRelax, "email");
        assert!(hits.iter().any(|e| e.name == "Thunderbird"));
        assert!(hits.iter().any(|e| e.name == "Gmail"));
    }

    #[test]
    fn catalog_desktop_ids_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for entry in CATALOG {
            assert!(
                seen.insert(entry.desktop_id()),
                "Duplicate desktop ID: {}",
                entry.desktop_id()
            );
        }
    }

    #[test]
    fn computer_actions_search_matches_plain_english() {
        assert!(filter_computer_actions("").is_empty());

        let printer_hits = filter_computer_actions("printer");
        assert!(printer_hits
            .iter()
            .any(|a| a.kind == ComputerActionKind::Settings));

        let wallpaper_hits = filter_computer_actions("wallpaper");
        assert_eq!(wallpaper_hits.len(), 1);
        assert_eq!(wallpaper_hits[0].kind, ComputerActionKind::Wallpaper);

        let bg_hits = filter_computer_actions("background");
        assert!(bg_hits
            .iter()
            .any(|a| a.kind == ComputerActionKind::Wallpaper));

        let remote_hits = filter_computer_actions("remote help");
        assert!(remote_hits
            .iter()
            .any(|a| a.kind == ComputerActionKind::RemoteHelp));

        let layout_hits = filter_computer_actions("easy read");
        assert!(layout_hits
            .iter()
            .any(|a| a.kind == ComputerActionKind::Layout));

        let backup_hits = filter_computer_actions("backup");
        assert!(backup_hits
            .iter()
            .any(|a| a.kind == ComputerActionKind::Backups));
    }
}
