#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds(pub i32, pub i32, pub u32, pub u32);
#[derive(Default, Clone, Debug)]
pub struct State {
    pub loaded: bool,
    pub paused: bool,
    pub buffering: bool,
    pub seconds: f32,
    pub duration: f32,
    pub ahead: f32,
    pub ended: bool,
    pub error: Option<String>,
    pub dropped: i64,
    pub chapters: Arc<Vec<(String, f32)>>,
    pub has_subs: bool,
    #[cfg(test)]
    pub active_subs: bool,
    #[cfg(test)]
    pub tracks: (bool, bool),
}
pub enum Command {
    Place(Option<Bounds>),
    #[cfg(target_os="linux")]
    Project(Option<crate::presentation::Target>),
    Pause(bool),
    Mini(bool),
    Seek(f32),
    Speed(f32),
    Volume(f32),
    Repeat(bool),
    Captions(bool),
}
pub struct Source {
    pub path: PathBuf,
    pub subtitles: PathBuf,
    pub parent: Option<u32>,
    pub paused: bool,
    pub position: f32,
    pub end: Option<f32>,
    pub speed: f32,
    pub volume: f32,
    pub repeat: bool,
    pub cc: bool,
    pub audio: bool,
    #[cfg(test)]
    pub silent: bool,
}
