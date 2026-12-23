//! Bible availability is per edition. Keep the picker independent of the global language.
use super::*;

#[derive(Default)]
pub struct Editions {
    pub by_language: HashMap<String, Vec<Card>>,
}

impl Editions {
    fn insert(&mut self, card: Card) {
        if !valid(&card.lang) || !valid(card.code()) {
            return;
        }
        let options = self.by_language.entry(card.lang.clone()).or_default();
        if let Some(old) = options
            .iter_mut()
            .find(|c| c.code().eq_ignore_ascii_case(card.code()))
        {
            if matches!(card.target, Target::Local(_)) {
                *old = card
            }
        } else {
            options.push(card)
        }
    }
}

#[derive(Deserialize)]
struct Availability {
    #[serde(rename = "pubName")]
    title: String,
    languages: HashMap<String, Name>,
}
#[derive(Deserialize)]
struct Name {
    name: String,
}

// bi7 and bi12 are aliases of the reference edition in the media service.
const SYMBOLS: [&str; 8] = ["nwt", "nwtsty", "Rbi8", "bi10", "bi22", "by", "int", "rh"];
fn availability(code: &str) -> Res<Availability> {
    let url=format!("https://b.jw-cdn.org/apis/pub-media/GETPUBMEDIALINKS?output=json&pub={code}&fileformat=JWPUB&alllangs=1&langwritten=E");
    serde_json::from_str(&cached(&url, false)?).map_err(|e| e.to_string())
}

pub fn load(items: Vec<crate::Item>) -> Res<(Vec<Language>, Editions)> {
    let mut editions = Editions::default();
    let mut names = HashMap::new();
    if !crate::offline() {
        // Bound simultaneous requests and reuse the normal one-day catalog cache.
        for group in SYMBOLS.chunks(4) {
            std::thread::scope(|scope| {
                let jobs = group
                    .iter()
                    .map(|&code| (code, scope.spawn(move || availability(code))))
                    .collect::<Vec<_>>();
                for (code, job) in jobs {
                    let Ok(Ok(index)) = job.join() else { continue };
                    for (lang, name) in index.languages {
                        let mut card = Card::new(
                            index.title.clone(),
                            String::new(),
                            Target::Edition(code.into()),
                        );
                        card.lang = lang.clone();
                        names.entry(lang).or_insert(name.name);
                        editions.insert(card);
                    }
                }
            });
        }
    }
    let mut paths = items.iter().map(|i| i.path.clone()).collect::<HashSet<_>>();
    if let Ok(files) = fs::read_dir(dir().join("publications")) {
        paths.extend(
            files
                .flatten()
                .map(|f| f.path())
                .filter(|p| p.extension().is_some_and(|x| x == "jwpub")),
        );
    }
    for path in paths {
        let item = items.iter().find(|i| i.path == path);
        if let Some(c) = local_card(path, item).filter(|c| c.section == "Bibles") {
            editions.insert(c);
        }
    }
    if editions.by_language.is_empty() {
        return Err(if crate::offline() {
            "No Bibles downloaded. Go online to download a translation."
        } else {
            "Unable to load Bible translations. Check your connection."
        }
        .into());
    }
    let mut languages = languages(None).unwrap_or_default();
    languages.retain(|l| editions.by_language.contains_key(&l.code));
    for code in editions.by_language.keys() {
        if !languages.iter().any(|l| &l.code == code) {
            let native = names
                .remove(code)
                .unwrap_or_else(|| language(code).to_owned());
            languages.push(Language {
                code: code.clone(),
                name: serde_json::Value::String(native.clone()),
                native,
            });
        }
    }
    languages.sort_by(|a, b| a.title().cmp(b.title()));
    Ok((languages, editions))
}

#[test]
fn installed_edition_replaces_only_the_matching_download() {
    let mut e = Editions::default();
    for (lang, code) in [("O", "nwt"), ("O", "nwtsty"), ("E", "nwt")] {
        let mut c = Card::new(code.into(), String::new(), Target::Edition(code.into()));
        c.lang = lang.into();
        e.insert(c);
    }
    let mut c = Card::new(
        "Dutch".into(),
        String::new(),
        Target::Local("import.jwpub".into()),
    );
    c.lang = "O".into();
    c.symbol = "nwt".into();
    e.insert(c);
    assert_eq!(e.by_language["O"].len(), 2);
    assert!(matches!(e.by_language["O"][0].target, Target::Local(_)));
    assert!(matches!(e.by_language["O"][1].target, Target::Edition(_)));
    assert!(matches!(e.by_language["E"][0].target, Target::Edition(_)));
}
