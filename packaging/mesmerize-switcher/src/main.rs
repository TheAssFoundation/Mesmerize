//! Mesmerize's Alt+Tab. It does that and nothing else: hold Alt, press Tab, let go.

mod app;
mod buffers;
mod carousel;
mod gl;
mod icons;
mod ipc;
mod text;

const USAGE: &str = "\
mesmerize-switcher: Alt+Tab for Mesmerize

  mesmerize-switcher next       the next window (Alt+Tab, Super+Tab)
  mesmerize-switcher previous   the one before (with Shift)
  mesmerize-switcher run        what the session starts; it waits for the two above

Hold Alt and press Tab to step through the open windows, let go of Alt to go to
the one in front, Esc to stay where you were.";

fn main() {
    let word = std::env::args().nth(1).unwrap_or_default();
    let result: Result<(), String> = match word.as_str() {
        "run" => match ipc::bind() {
            Ok(Some(listener)) => app::run(listener).map_err(|e| e.to_string()),
            Ok(None) => Ok(eprintln!("mesmerize-switcher: already running")),
            Err(e) => Err(format!("cannot make its socket: {e}")),
        },
        "next" | "previous" => ipc::send(&word).map_err(|e| format!("cannot reach the running switcher: {e}")),
        "--version" => Ok(println!("mesmerize-switcher {}", env!("CARGO_PKG_VERSION"))),
        "-h" | "--help" => Ok(println!("{USAGE}")),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("mesmerize-switcher: {e}");
        std::process::exit(1);
    }
}
