from pathlib import Path
import os
import shutil

out = Path("target/android-build")
registry = Path(os.environ.get("CARGO_HOME", Path.home()/".cargo"))/"registry/src"
src = next(registry.glob("index.crates.io-*/iced_winit-0.13.0"))
iced = out/"iced_winit"
shutil.copytree(src, iced, dirs_exist_ok=True)
program = iced/"src/program.rs"
s = program.read_text()
needle = "let event_loop = EventLoop::with_user_event()"
assert needle in s
program.write_text(s.replace(needle, """use winit::platform::android::EventLoopBuilderExtAndroid;
    let event_loop = EventLoop::with_user_event()
        .with_android_app(crate::ANDROID_APP.get().unwrap().clone())"""))
with (iced/"src/lib.rs").open("a") as f:
    f.write("\n/// Android activity passed to the Winit event loop.\npub static ANDROID_APP: std::sync::OnceLock<winit::platform::android::activity::AndroidApp> = std::sync::OnceLock::new();\n")
desktop = Path("app/openjwl-desktop/Cargo.toml").read_text()
deps = desktop.split("[dependencies]")[1].split("[dev-dependencies]")[0]
deps = "\n".join(line for line in deps.splitlines() if not line.startswith(("libmpv2 ", "x11rb ", "rfd ")))
deps = deps.replace(',"native-certs"', '')
(out/"Cargo.toml").write_text(f'''[workspace]
[package]
name = "openjwl-android"
version = "0.1.0"
edition = "2021"
[lib]
name = "openjwl"
path = "../../app/openjwl-desktop/src/main.rs"
crate-type = ["cdylib"]
[profile.release]
opt-level = 1
strip = true
[patch.crates-io]
iced_winit = {{ path = "iced_winit" }}
[dependencies]
iced_winit = {{ version = "=0.13.0", default-features = false }}
winit = {{ version = "=0.30.13", features = ["android-native-activity"] }}
jni = "0.21"
{deps}
''')
if not (out/"Cargo.lock").exists():
    shutil.copy("Cargo.lock",out/"Cargo.lock")
# Android KeyEvent has the same reduced modifiers API as the web backend.
conversion = iced/"src/conversion.rs"
s = conversion.read_text()
start = s.index("WindowEvent::KeyboardInput { event, .. }")
end = s.index("let winit::event::KeyEvent",start)
conversion.write_text(s[:start]+s[start:end].replace('target_arch = "wasm32"', 'target_os = "android"')+s[end:])
# NativeActivity replaces ANativeWindow after switching apps or picking a file.
# Preserve the Iced model and rebuild only its rendering surface on resume.
s = program.read_text()
needle = "}) = self.boot.take()\n            else {"
assert needle in s
s = s.replace(needle, needle + """
                self.process_event(event_loop, Event::EventLoopAwakened(winit::event::Event::Resumed));""")
needle = "match event {\n                    event::Event::NewEvents("
assert needle in s
program.write_text(s.replace(needle, """match event {
                    event::Event::Resumed => {
                        for (_, window) in window_manager.iter_mut() {
                            let size = window.raw.inner_size();
                            window.surface = compositor.create_surface(
                                window.raw.clone(), size.width.max(1), size.height.max(1));
                            window.raw.request_redraw();
                        }
                    }
                    event::Event::NewEvents("""))

# Android needs explicit keyboard visibility requests for text controls.
s = program.read_text()
needle = "window.raw.set_cursor("
assert needle in s
program.write_text(s.replace(needle, """window.raw.set_ime_allowed(matches!(
                                new_mouse_interaction, core::mouse::Interaction::Text));
                            window.raw.set_cursor("""))
