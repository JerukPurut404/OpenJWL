use super::formatted::{self, Part};
use iced::widget::image::Handle;
use image::{ImageReader, Limits};
use openjwl_jwpub::reader::Book;
use std::{
    fs,
    io::Cursor,
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub struct Publication {
    pub menu: Option<Arc<super::catalog::Card>>,
    pub path: PathBuf,
    pub title: String,
    pub titles: Vec<String>,

    pub pictures: Vec<(usize, Handle)>,
    pub source: Mutex<Book>,
}
pub enum Piece {
    Rich(formatted::Paragraph),
    Answer(String, String),
    Jump(String, usize),
    Photo(
        Handle,
        Option<crate::reference::Link>,
        Option<formatted::Divider>,
    ),
    Missing,
}
pub type Article = Vec<Piece>;

pub(crate) fn photo(book: &mut Book, name: &str, w: u32, h: u32) -> Option<Handle> {
    let data = book.picture(name).ok()?;
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(48 << 20);
    reader.limits(limits);
    let pic = reader.decode().ok()?;
    let rgba = if pic.width() > w || pic.height() > h {
        pic.thumbnail(w, h).into_rgba8()
    } else {
        pic.into_rgba8()
    };
    Some(Handle::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}

impl Publication {
    pub fn load(path: PathBuf) -> Result<Arc<Self>, String> {
        let mut book = Book::open(&path).map_err(|e| e.to_string())?;

        let mut pictures = vec![];
        let previews = if book.bible_books().is_empty() {
            book.illustrations()
        } else {
            vec![]
        };
        for (i, name) in previews {
            if pictures.len() >= 12 {
                break;
            }
            if !name.contains("_sqr.") {
                if let Some(pic) = photo(&mut book, &name, 200, 200) {
                    pictures.push((i, pic))
                }
            }
        }
        let titles = book.sections.iter().map(|s| s.title.clone()).collect();
        Ok(Arc::new(Self {
            menu: super::catalog::local_card(path.clone(), None).map(Arc::new),
            path,
            title: book.title.clone(),
            titles,

            pictures,
            source: Mutex::new(book),
        }))
    }
    pub fn article(&self, i: usize) -> Result<Arc<Article>, String> {
        let mut book = self.source.lock().map_err(|_| "Reader unavailable")?;

        let parts = formatted::parse(&book.markup(i).map_err(|e| e.to_string())?)?;
        let (lang, symbol, issue) = book.publication_id().map_err(|e| e.to_string())?;
        let section = &book.sections[i];
        let lang = if section.meps > 0 { -1 } else { lang };
        let doc = if section.meps > 0 {
            section.meps
        } else {
            -section.id - 1
        };
        // Divide the pixel budget across the document, including long illustrated sections.
        let count = parts
            .iter()
            .filter(|part| matches!(part, Part::Picture(..)))
            .count()
            .max(1);
        let edge = (((24usize << 20) / (4 * count)) as f64).sqrt() as u32;
        let mut article = Vec::new();
        // The backup writer expects a five-field InputField location.
        let answer_key =
            |tag: &str| serde_json::to_string(&(lang, &symbol, issue, doc, tag)).unwrap();
        for part in parts {
            article.push(match part {
                Part::Text(mut p) => {
                    if let Some(field) = &mut p.choice {
                        let kind = if field.option.is_some() {
                            "radio"
                        } else {
                            "checkbox"
                        };
                        field.key = answer_key(&format!("{kind}:{}", field.key));
                    }
                    formatted::piece(p, &book.sections)
                }
                Part::Answer(id, label) => Piece::Answer(answer_key(&id), label),
                Part::Picture(name, link, divider) => {
                    match photo(&mut book, &name, edge.min(900), edge.min(1080)) {
                        Some(p) => Piece::Photo(p, link, divider),
                        None => Piece::Missing,
                    }
                }
            })
        }
        Ok(Arc::new(article))
    }
}
#[derive(Default)]
pub struct Prefs {
    pub recent: Vec<PathBuf>,
    pub stars: Vec<(PathBuf, usize, String)>,
    pub size: u16,
    pub positions: Vec<(PathBuf, usize)>,
}
impl Prefs {
    fn file() -> Option<PathBuf> {
        Some(
            directories::ProjectDirs::from("org", "OpenJWL", "OpenJWL")?
                .config_dir()
                .join("library.json"),
        )
    }
    pub fn load() -> Self {
        let data = Self::file()
            .and_then(|p| fs::read(p).ok())
            .and_then(|s| serde_json::from_slice(&s).ok());
        let (recent, stars, size, positions) = data.unwrap_or((vec![], vec![], 19u16, vec![]));
        Self {
            recent,
            stars,
            size: size.clamp(14, 32),
            positions,
        }
    }
    pub fn save(&self) {
        if let Some(p) = Self::file() {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            if let Ok(data) =
                serde_json::to_vec(&(&self.recent, &self.stars, self.size, &self.positions))
            {
                let _ = fs::write(p, data);
            }
        }
    }
    pub fn forget(&mut self, path: Option<&PathBuf>) {
        self.recent.retain(|p| path.is_some_and(|x| x != p));
        self.positions.retain(|(p, _)| path.is_some_and(|x| x != p));
    }
    pub fn remember(&mut self, path: &PathBuf) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.clone());
        self.recent.truncate(12);
        self.positions.retain(|(p, _)| self.recent.contains(p));
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "set OPENJWL_TEST_FILE to the November 2026 English Awake! JWPUB"]
    fn native_awake_reader() {
        let path = PathBuf::from(std::env::var_os("OPENJWL_TEST_FILE").unwrap());
        let publication = Publication::load(path).unwrap();
        assert_eq!(publication.titles.len(), 9);
        let mut images = 0;
        for i in 0..9 {
            let page = publication.article(i).unwrap();
            assert!(!page.is_empty());
            assert!(!page.iter().any(|b| matches!(b, Piece::Missing)));
            images += page
                .iter()
                .filter(|b| matches!(b, Piece::Photo(..)))
                .count();
            if i == 2 {
                assert!(page.iter().any(|b| matches!(b, Piece::Jump(_, 5))))
            }
            if i == 5 {
                assert!(page
                    .iter()
                    .any(|b| matches!(b,Piece::Rich(p) if p.style.heading>0 && p.plain()=="Focus on Others")))
            }
        }
        assert_eq!(images, 19);
    }
}
