# OpenJWL project instructions

- Work directly in this project folder. Do not create ZIP files.
- Keep the desktop app native Rust with Iced. Preserve the white theme and left sidebar. Keep memory use low, especially when loading publications and rendering long chapters.
- Ask the user before destructive actions or major design changes.
- For every requested change, inspect the relevant code first, implement the change, then run `cargo fmt --all -- --check`, `cargo test --release --workspace --locked` and `cargo build --release --workspace --locked`. Fix any failures caused by the change and repeat the checks.
- For UI changes, launch the rebuilt desktop app for review when possible. Keep the runnable copy in OpenJWL-native up to date.
- Summarize changes, verification results and any remaining limitations.
- Treat apijw.org.txt as local API reference material. Exclude captured credentials and traffic from builds and documentation.
