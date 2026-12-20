//! Reading and writing JSON files chosen in the desktop's file dialogs.

use std::env;
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

use futures::channel::oneshot::Receiver;
use gpui_kit::{App, AppContext, PathPromptOptions, Task};

/// Asks for a file and returns its text, or `None` if the user cancels.
pub fn open(cx: &App) -> Task<Result<Option<String>, String>> {
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.background_spawn(async move {
        let Some(paths) = chosen(answer).await? else {
            return Ok(None);
        };
        let path = paths
            .first()
            .ok_or("The chosen file is not a local file.")?;
        fs::read_to_string(path)
            .map(Some)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))
    })
}

/// Asks where to save `contents` and writes it there as a `.json` file. Does
/// nothing if the user cancels.
pub fn save(name: &str, contents: String, cx: &App) -> Task<Result<(), String>> {
    let directory = env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let suggested = format!("{}.json", name.replace('/', "-"));
    let answer = cx.prompt_for_new_path(&directory, Some(&suggested));
    cx.background_spawn(async move {
        match chosen(answer).await? {
            Some(path) => write(path, &contents),
            None => Ok(()),
        }
    })
}

async fn chosen<T, E: Display>(
    answer: Receiver<Result<Option<T>, E>>,
) -> Result<Option<T>, String> {
    let error = match answer.await {
        Ok(Ok(choice)) => return Ok(choice),
        Ok(Err(error)) => format!("{error:#}"),
        Err(closed) => closed.to_string(),
    };
    Err(format!("Could not open the file dialog: {error}"))
}

fn write(path: PathBuf, contents: &str) -> Result<(), String> {
    let has_extension = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let (path, file) = if has_extension {
        let file = File::create(&path);
        (path, file)
    } else {
        // The dialog only asked about replacing the name as typed.
        let mut name = path.into_os_string();
        name.push(".json");
        let path = PathBuf::from(name);
        let file = File::create_new(&path);
        (path, file)
    };
    file.and_then(|mut file| file.write_all(contents.as_bytes()))
        .map_err(|error| {
            let reason = match error.kind() {
                io::ErrorKind::AlreadyExists => "the file already exists".to_owned(),
                _ => error.to_string(),
            };
            format!("Could not save {}: {reason}", path.display())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_names_always_end_in_json() {
        let dir = tempfile::tempdir().unwrap();
        for (chosen, written) in [
            ("a.json", "a.json"),
            ("b.JSON", "b.JSON"),
            ("c", "c.json"),
            ("d.v2", "d.v2.json"),
        ] {
            write(dir.path().join(chosen), "{}").unwrap();
            assert_eq!(fs::read_to_string(dir.path().join(written)).unwrap(), "{}");
        }
    }

    #[test]
    fn only_a_confirmed_name_is_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.json");
        fs::write(&path, "old").unwrap();

        let error = write(dir.path().join("a"), "new").unwrap_err();
        assert!(
            error.ends_with("a.json: the file already exists"),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");

        write(path.clone(), "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }
}
