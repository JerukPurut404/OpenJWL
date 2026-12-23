//! NativeActivity bridge. Android supplies the VM and owns the activity reference.
use jni::{
    objects::{JObject, JString, JValue},
    JavaVM,
};
use std::path::{Path, PathBuf};
use winit::platform::android::activity::AndroidApp;

#[no_mangle]
pub fn android_main(app: AndroidApp) {
    let Some(home) = app.internal_data_path() else {
        return;
    };
    let cache = home.join("tmp");
    if std::fs::create_dir_all(&cache).is_err() {
        return;
    }
    std::env::set_var("HOME", &home);
    std::env::set_var("TMPDIR", cache);
    std::env::set_var("XDG_DATA_HOME", &home);
    std::env::set_var("XDG_CONFIG_HOME", home.join("config"));
    if iced_winit::ANDROID_APP.set(app).is_ok() {
        if let Err(e) = crate::main() {
            eprintln!("OpenJWL startup: {e}");
        }
    }
}

fn call(method: &str, value: &str) -> jni::errors::Result<String> {
    let app = iced_winit::ANDROID_APP.get().expect("activity initialized");
    // SAFETY: android-activity provides a valid VM and borrowed global reference
    // throughout android_main. Neither reference is freed by these wrappers.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(8, |env| {
        let arg = env.new_string(value)?;
        let result = env
            .call_method(
                &activity,
                method,
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&arg)],
            )?
            .l()?;
        let result = JString::from(result);
        let value: String = env.get_string(&result)?.into();
        Ok(value)
    });
    if env.exception_check()? {
        env.exception_clear()?;
    }
    result
}

pub fn open(path: &Path) -> Result<(), String> {
    let error = call("viewItem", &path.to_string_lossy()).map_err(|e| e.to_string())?;
    if error.is_empty() {
        Ok(())
    } else {
        Err(error)
    }
}

#[derive(Default)]
pub struct AsyncFileDialog {
    extensions: String,
    filename: String,
}
pub struct File(PathBuf);
impl File {
    pub fn path(&self) -> &Path {
        &self.0
    }
}
impl AsyncFileDialog {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add_filter(mut self, _: &str, extensions: &[&str]) -> Self {
        self.extensions = extensions.join(",");
        self
    }
    pub fn set_file_name(mut self, name: String) -> Self {
        self.filename = name;
        self
    }
    async fn select(self, multiple: bool) -> Option<Vec<File>> {
        smol::unblock(move || {
            let paths = call(
                if multiple { "importMany" } else { "importOne" },
                &self.extensions,
            )
            .ok()?;
            Some(paths.lines().map(|p| File(PathBuf::from(p))).collect())
        })
        .await
    }
    pub async fn pick_file(self) -> Option<File> {
        self.select(false).await?.pop()
    }
    pub async fn pick_files(self) -> Option<Vec<File>> {
        self.select(true).await
    }
    pub async fn pick_folder(self) -> Option<File> {
        iced_winit::ANDROID_APP
            .get()?
            .external_data_path()
            .map(File)
    }
    pub async fn save_file(self) -> Option<File> {
        let name = Path::new(&self.filename).file_name()?;
        let dir = iced_winit::ANDROID_APP
            .get()?
            .external_data_path()?
            .join("Backups");
        std::fs::create_dir_all(&dir).ok()?;
        Some(File(dir.join(name)))
    }
}
