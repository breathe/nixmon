//! `nixmon STATE`: the window of the runs kept in the state folder `STATE`
//! (`<repository>/.provable`). It is named so until provable gives a reader of the machine's
//! status, from which the repositories are listed (docs/status.md).

use nixmon_window::window::Window;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut words = std::env::args_os().skip(1);
    let (Some(state), None) = (words.next(), words.next()) else {
        eprintln!("usage: nixmon STATE\n  STATE: a state folder of provable's, as <repository>/.provable");
        return ExitCode::from(2);
    };
    let state = PathBuf::from(state);
    // The toolkit ends the program with a fault where there is no screen: said here first.
    let screen = ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"];
    if screen.iter().all(|name| std::env::var_os(name).is_none()) {
        eprintln!(
            "nixmon: there is no screen to show a window on (none of {} is set)",
            screen.join(", ")
        );
        return ExitCode::FAILURE;
    }
    let shown = iced::application(move || Window::open(state.clone()), Window::update, Window::view)
        .title("nixmon")
        .run();
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nixmon: the window could not be shown: {error}");
            ExitCode::FAILURE
        }
    }
}
