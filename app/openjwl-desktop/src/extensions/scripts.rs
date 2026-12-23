//! Bounded, opt-in scripts. No file, network, process or Rust object API.
use super::{Definition, Options};
use crate::{App, Piece};
use rhai::{Dynamic, Engine, Map, Scope, AST};
pub struct Script {
    pub id: String,
    pub hook: String,
    pub buttons: Vec<String>,
    engine: Engine,
    ast: AST,
    settings: Map,
}
impl Script {
    pub(super) fn compile(d: &Definition, options: &Options) -> Result<Self, String> {
        let mut engine = Engine::new();
        engine
            .set_max_operations(12000)
            .set_max_call_levels(12)
            .set_max_expr_depths(32, 16)
            .set_max_variables(64)
            .set_max_functions(16)
            .set_max_string_size(8192)
            .set_max_array_size(128)
            .set_max_map_size(64)
            .disable_symbol("eval")
            .on_print(|_| {})
            .on_debug(|_, _, _| {});
        let ast = engine.compile(&d.script).map_err(|e| e.to_string())?;
        let settings = d
            .settings
            .iter()
            .map(|o| {
                (
                    o.id.clone().into(),
                    Dynamic::from(d.choice(o, options).to_owned()),
                )
            })
            .collect();
        Ok(Self {
            id: d.id.clone(),
            hook: d.hook.clone(),
            buttons: d.buttons.clone(),
            engine,
            ast,
            settings,
        })
    }
    pub fn run(&self, app: &App, button: &str) -> Result<(String, String), String> {
        let mut scope = Scope::new();
        let store = &app.hub.store;
        let saved = store
            .plugin_state
            .get(&self.id)
            .cloned()
            .unwrap_or_default();
        scope
            .push("settings", self.settings.clone())
            .push("state", saved)
            .push("action", button.to_owned())
            .push("language", store.lang.clone())
            .push("date", chrono::Local::now().date_naive().to_string());
        match self.hook.as_str() {
            "article" => {
                let mut fields = 0i64;
                let mut filled = 0i64;
                let mut words = 0i64;
                if let Some(article) = app.article.as_ref() {
                    for part in article.iter() {
                        match part {
                            Piece::Answer(key, _) => {
                                fields += 1;
                                if store.answers.get(key).is_some_and(|s| !s.trim().is_empty()) {
                                    filled += 1;
                                }
                            }
                            Piece::Rich(p) => {
                                for run in &p.runs {
                                    words += run.value.split_whitespace().count() as i64;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                let title = app
                    .book
                    .as_ref()
                    .and_then(|b| b.titles.get(app.index))
                    .cloned()
                    .unwrap_or_default();
                scope
                    .push("title", title)
                    .push("questions", fields)
                    .push("answered", filled)
                    .push("words", words);
            }
            "chapter" => {
                let p = &app.hub.passage;
                scope
                    .push("book", p.name().to_owned())
                    .push("chapter", p.chapter)
                    .push("verses", p.verses.len() as i64);
            }
            _ => {
                scope
                    .push("playlists", store.lists.len() as i64)
                    .push("marks", store.marks.len() as i64);
            }
        }
        let output = self
            .engine
            .eval_ast_with_scope::<String>(&mut scope, &self.ast)
            .map_err(|e| e.to_string())?;
        let state = scope
            .get_value::<String>("state")
            .ok_or("state must be a string")?;
        if state.len() > 2048 || output.len() > 2048 {
            return Err("Plugin output exceeds 2 KiB".into());
        }
        Ok((output, state))
    }
}
