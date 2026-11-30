fn main() {
    // The TypeSafe key that names downloaded songs (see jev.rs), taken from the project's git-ignored .env and built
    // into the app, so the phone has it too. Without it the app names songs by its rules alone.
    println!("cargo:rerun-if-changed=../.env");
    if let Ok(env) = std::fs::read_to_string("../.env") {
        for line in env.lines() {
            if let Some(value) = line.trim().strip_prefix("TYPESAFE_API_KEY=") {
                println!("cargo:rustc-env=TYPESAFE_API_KEY={}", value.trim().trim_matches(['"', '\'']));
            }
        }
    }
    tauri_build::build()
}
