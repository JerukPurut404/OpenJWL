//! Discover opt-in extensions next to the executable and in the user profile.
mod scripts;
pub type Options = std::collections::BTreeMap<String, String>;
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct OptionSpec {
    pub id: String,
    pub label: String,
    pub choices: Vec<String>,
}
fn default_hook() -> String {
    "chapter".into()
}
mod plugins;
mod themes;
use crate::content::{dir, Passage, Res};
use iced::{Color, Theme};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
#[derive(serde::Deserialize, serde::Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub kind: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub settings: Vec<OptionSpec>,
    #[serde(default)]
    buttons: Vec<String>,
    #[serde(default)]
    script: String,
    #[serde(default = "default_hook")]
    hook: String,
    #[serde(default)]
    primary: String,
    #[serde(default)]
    caption: String,
}
impl Definition {
    pub fn key(&self, o: &OptionSpec) -> String {
        format!("{}.{}.{}", self.kind, self.id, o.id)
    }
    pub fn choice<'a>(&'a self, o: &'a OptionSpec, settings: &'a Options) -> &'a str {
        settings
            .get(&self.key(o))
            .filter(|v| o.choices.contains(v))
            .unwrap_or(&o.choices[0])
    }
    fn color(&self) -> Option<Color> {
        let s = self.primary.strip_prefix('#')?;
        if s.len() != 6 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(s, 16).ok()?;
        Some(Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    fn read(path: &Path, kind: &str) -> Res<Self> {
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        if !file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 8192)
        {
            return Err("Expected a JSON file up to 8 KiB.".into());
        }
        let mut d: Self = serde_json::from_reader(file.take(8193)).map_err(|e| e.to_string())?;
        if d.settings.len() > 12
            || d.settings.iter().any(|o| {
                o.choices.is_empty()
                    || o.choices.len() > 12
                    || o.choices.iter().any(|s| s.len() > 80)
                    || o.id.is_empty()
                    || o.id.contains('.')
            })
            || d.buttons.len() > 6
            || !matches!(d.hook.as_str(), "chapter" | "home" | "article")
        {
            return Err("Invalid settings or hook".into());
        }
        if d.script == "@file" {
            let script = path.with_extension("rhai");
            if !script
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 6144)
            {
                return Err("Missing or oversized sibling .rhai script".into());
            }
            d.script = fs::read_to_string(script).map_err(|e| e.to_string())?;
        }
        if d.kind != kind
            || d.id.is_empty()
            || d.id.len() > 48
            || !d
                .id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || d.name.trim().is_empty()
            || d.name.len() > 64
            || match kind {
                "theme" => d.color().is_none(),
                "plugin" => {
                    (d.caption.trim().is_empty() && d.script.is_empty()) || d.caption.len() > 200
                }
                _ => true,
            }
        {
            return Err("Invalid extension. Check the type, ID and example format.".into());
        }
        Ok(d)
    }
    fn render(&self, p: &Passage) -> Option<String> {
        let mut text = self
            .caption
            .replace("{book}", p.name())
            .replace("{chapter}", &p.chapter.to_string());
        for &(key, _, render) in plugins::REGISTRY {
            let token = format!("{{{key}}}");
            if text.contains(&token) {
                text = text.replace(&token, &render(p)?);
            }
        }
        Some(text)
    }
}
pub fn install(path: &Path, kind: &str) -> Res<String> {
    let d = Definition::read(path, kind)?;
    let folder = dir().join(format!("{kind}s"));
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(&folder).map_err(|e| e.to_string())?;
    tmp.write_all(&serde_json::to_vec(&d).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    tmp.persist_noclobber(folder.join(format!("{}.json", d.id)))
        .map_err(|e| format!("Choose an unused ID. {}", e.error))?;
    Ok(d.name)
}
type Caption = Box<dyn Fn(&Passage) -> Option<String>>;
pub struct Extensions {
    pub theme: Theme,
    pub theme_id: String,
    pub enabled: Vec<String>,
    pub heading: Option<Color>,
    pub plugins: Vec<Caption>,
    pub definitions: Vec<Definition>,
    pub scripts: Vec<scripts::Script>,
    pub errors: Vec<String>,
    pub serif: bool,
    pub ink: Option<Color>,
}
impl Extensions {
    pub fn load(theme: &str, plugins: &str, options: &Options) -> Self {
        Self::configured(
            &std::env::var("OPENJWL_THEME").unwrap_or_else(|_| theme.to_owned()),
            &std::env::var("OPENJWL_PLUGINS").unwrap_or_else(|_| plugins.to_owned()),
            options,
        )
    }
    #[cfg(test)]
    pub(crate) fn select(name: &str, enabled: &str) -> Self {
        Self::configured(name, enabled, &Options::new())
    }
    pub fn configured(name: &str, enabled: &str, options: &Options) -> Self {
        let mut defs = Vec::<Definition>::new();
        let mut errors = vec![];
        let mut roots = vec![dir()];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(folder) = exe.parent() {
                roots.push(folder.to_owned());
                if let Some(target) = folder
                    .ancestors()
                    .find(|p| p.file_name().is_some_and(|n| n == "target"))
                {
                    if let Some(project) = target.parent() {
                        roots.push(project.to_owned())
                    }
                }
            }
        }
        for kind in ["theme", "plugin"] {
            for root in &roots {
                let folder = root.join(format!("{kind}s"));
                if let Ok(files) = fs::read_dir(folder) {
                    for file in files.flatten().take(256) {
                        if file.path().extension().is_none_or(|e| e != "json")
                            || !file.file_type().is_ok_and(|t| t.is_file())
                        {
                            continue;
                        }
                        match Definition::read(&file.path(), kind) {
                            Ok(d) => {
                                if !defs.iter().any(|old| old.kind == kind && old.id == d.id) {
                                    defs.push(d)
                                }
                            }
                            Err(e) => {
                                errors.push(format!("{} · {e}", file.file_name().to_string_lossy()))
                            }
                        }
                    }
                }
            }
        }
        // Keep previously selected built-ins and explicit launcher overrides working.
        if !defs.iter().any(|d| d.kind == "theme" && d.id == name) {
            if let Some(t) = themes::REGISTRY.iter().find(|t| t.id == name) {
                let c = themes::select(name).0.palette().primary.into_rgba8();
                defs.push(Definition {
                    settings: vec![],
                    buttons: vec![],
                    hook: default_hook(),
                    script: String::new(),
                    kind: "theme".into(),
                    id: name.into(),
                    name: t.name.into(),
                    primary: format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]),
                    caption: String::new(),
                });
            }
        }
        for &(id, title, _) in plugins::REGISTRY {
            if enabled.split(',').any(|e| e.trim() == id)
                && !defs.iter().any(|d| d.kind == "plugin" && d.id == id)
            {
                defs.push(Definition {
                    settings: vec![],
                    buttons: vec![],
                    hook: default_hook(),
                    script: String::new(),
                    kind: "plugin".into(),
                    id: id.into(),
                    name: title.into(),
                    caption: format!("{{{id}}}"),
                    primary: String::new(),
                });
            }
        }
        defs.sort_by(|a, b| a.id.cmp(&b.id));
        let mut theme = Theme::Light;
        let mut heading = None;
        let mut theme_id = String::new();
        let mut ids = vec![];
        let mut plugins: Vec<Caption> = vec![];
        let mut scripts = vec![];
        let mut serif = false;
        let mut ink = None;
        for d in &defs {
            if d.kind == "theme" && d.id == name {
                let mut palette = Theme::Light.palette();
                heading = d.color();
                for o in &d.settings {
                    let value = d.choice(o, options);
                    match o.id.as_str() {
                        "primary" | "ink" => {
                            let mut selection = d.clone();
                            selection.primary = value.into();
                            if o.id == "ink" {
                                ink = selection.color()
                            } else {
                                heading = selection.color().or(heading)
                            }
                        }
                        "font" => serif = value == "Serif",
                        _ => {}
                    }
                }
                palette.primary = heading.unwrap();
                theme = Theme::custom(d.name.clone(), palette);
                theme_id = d.id.clone();
            } else if d.kind == "plugin" && enabled.split(',').any(|s| s.trim() == d.id) {
                ids.push(d.id.clone());
                if !d.script.is_empty() {
                    match scripts::Script::compile(d, options) {
                        Ok(script) => scripts.push(script),
                        Err(e) => errors.push(format!("{} · {e}", d.name)),
                    }
                } else {
                    let mut d = d.clone();
                    for o in &d.settings {
                        d.caption = d
                            .caption
                            .replace(&format!("{{{}}}", o.id), d.choice(o, options));
                    }
                    plugins.push(Box::new(move |p| d.render(p)));
                }
            }
        }
        Self {
            theme,
            theme_id,
            heading,
            enabled: ids,
            plugins,
            definitions: defs,
            scripts,
            errors,
            serif,
            ink,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Passage;
    #[test]
    fn indigo_progress_uses_book_metadata() {
        let ext = Extensions::select("indigo", "chapter-progress");
        let p = Passage {
            book: 1,
            chapter: 4,
            books: vec![(1, "Genesis".into(), 50)],
            ..Default::default()
        };
        assert_eq!(ext.heading, Some(iced::color!(0x39499b)));
        assert_eq!(ext.plugins[0](&p).as_deref(), Some("Chapter 4 of 50"));
        assert_eq!(ext.plugins[0](&Passage::default()), None);
        assert_eq!(
            Extensions::select("", "verse-count,chapter-progress")
                .plugins
                .len(),
            2
        );
    }
    #[test]
    fn defaults_and_unknown_names_preserve_light_reader() {
        for name in ["", "unknown"] {
            let ext = Extensions::select(name, name);
            assert_eq!(ext.theme, Theme::Light);
            assert!(ext.heading.is_none() && ext.plugins.is_empty());
        }
    }

    #[test]
    fn examples_are_independent_and_registered_once() {
        let ext = Extensions::select("teal", "verse-count, verse-count");
        assert_eq!(ext.plugins.len(), 1);
        assert_eq!(ext.heading, Some(ext.theme.palette().primary));
        assert_eq!(
            ext.theme.palette().background,
            Theme::Light.palette().background
        );
        assert_eq!(ext.plugins[0](&Passage::default()), None);
    }
}

#[test]
#[ignore = "uses an isolated XDG data folder"]
fn extension_files() {
    assert!(dir().starts_with(std::env::temp_dir()) && !dir().exists());
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let before = Extensions::select("", "");
    assert!(before.enabled.is_empty());
    for (kind, file) in [
        ("plugin", "plugins/verse-count.json"),
        ("plugin", "plugins/chapter-progress.json"),
        ("theme", "themes/indigo.json"),
        ("theme", "themes/teal.json"),
    ] {
        install(&base.join(file), kind).unwrap();
        assert!(install(&base.join(file), kind).is_err());
    }
    let custom = dir().join("custom.json");
    fs::write(&custom,r#"{"kind":"plugin","name":"Reading","id":"my-reading","caption":"{book} {chapter} · {verse-count}"}"#).unwrap();
    install(&custom, "plugin").unwrap();
    assert!(install(&custom, "theme").is_err());
    let after = Extensions::select("teal", "my-reading");
    assert!(after.definitions.iter().any(|d| d.id == "my-reading"));
    let p = Passage {
        book: 1,
        chapter: 4,
        books: vec![(1, "Genesis".into(), 50)],
        verses: vec![openjwl_jwpub::reader::Verse {
            id: 1,
            number: 1,
            body: "Test".into(),
        }],
        ..Default::default()
    };
    assert_eq!(after.plugins[0](&p).as_deref(), Some("Genesis 4 · 1 verse"));
}
