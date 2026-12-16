use std::{
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use trellis::{Error, Language, TextMode, emit};

fn input_error(s: impl Into<String>) -> Error {
    Error::Input(s.into())
}

fn file_uri(path: &Path) -> Result<String, Error> {
    // Do not canonicalize or collapse '..': that changes lookup across symlinks.
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| input_error(e.to_string()))?
            .join(path)
    };
    let mut uri = String::from("file://");
    for b in absolute.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(b) {
            uri.push(*b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(uri)
}

fn inferred_language(path: &Path) -> Option<Language> {
    match path.extension().and_then(|s| s.to_str()) {
        Some("ts") => Some(Language::TypeScript),
        Some("go") => Some(Language::Go),
        _ => None,
    }
}

fn directory_sources(root: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut directories = vec![root.to_path_buf()];
    let mut sources = Vec::new();
    while let Some(directory) = directories.pop() {
        let entries = std::fs::read_dir(&directory)
            .map_err(|e| input_error(format!("{}: {e}", directory.display())))?;
        for entry in entries {
            let entry = entry.map_err(|e| input_error(format!("{}: {e}", directory.display())))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| input_error(format!("{}: {e}", path.display())))?;
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_file() && inferred_language(&path).is_some() {
                sources.push(path);
            } else if kind.is_symlink() && inferred_language(&path).is_some() {
                let target = std::fs::metadata(&path)
                    .map_err(|e| input_error(format!("{}: {e}", path.display())))?;
                // Follow supported file links using their logical name, but
                // never descend into directory links (including cycles).
                if target.is_file() {
                    sources.push(path);
                }
            }
        }
    }
    sources.sort();
    Ok(sources)
}

fn emit_directory(root: &Path, mode: TextMode) -> Result<(), Error> {
    let mut output = Vec::new();
    let mut warnings = Vec::new();
    for path in directory_sources(root)? {
        let source =
            std::fs::read(&path).map_err(|e| input_error(format!("{}: {e}", path.display())))?;
        let report = emit(
            &source,
            &file_uri(&path)?,
            inferred_language(&path).expect("selected supported extension"),
            mode,
            &mut output,
        )
        .map_err(|error| match error {
            Error::Input(message) => input_error(format!("{}: {message}", path.display())),
            other => other,
        })?;
        warnings.extend(report.warnings);
    }
    // Each document's complete Turtle uses absolute node IRIs. Concatenation
    // forms one RDF graph; prefix rebindings remain scoped to subsequent text.
    // Buffer until every selected document passes strict validation.
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    writer.write_all(&output).map_err(Error::Output)?;
    for warning in warnings {
        eprintln!("trls: warning: {warning}");
    }
    writer.flush().map_err(Error::Output)
}

fn run() -> Result<(), Error> {
    let mut args = std::env::args_os().skip(1);
    let mut language = None;
    let mut document = None;
    let mut mode = TextMode::All;
    let mut text_mode_seen = false;
    let mut input: Option<PathBuf> = None;
    let mut positional = false;
    while let Some(arg) = args.next() {
        let value = |arg: Option<OsString>| -> Result<String, Error> {
            arg.ok_or_else(|| input_error("missing option value"))?
                .into_string()
                .map_err(|_| input_error("option value is not UTF-8"))
        };
        if !positional && arg == "--" {
            positional = true;
            continue;
        }
        if !positional && (arg == "--help" || arg == "-h") {
            // Help is diagnostic text, never RDF on stdout.
            eprintln!(
                "Usage: trls [--language typescript|go] [--document-uri ABSOLUTE_IRI] [--text all|leaves|none] FILE|DIRECTORY|-\nDirectories recursively select .ts/.go files and do not accept --language or --document-uri. Stdin requires --language and --document-uri. Columns are byte columns, not LSP UTF-16."
            );
            return Ok(());
        }
        if !positional && arg == "--language" {
            if language.is_some() {
                return Err(input_error("duplicate --language"));
            }
            language = Some(match value(args.next())?.as_str() {
                "typescript" => Language::TypeScript,
                "go" => Language::Go,
                _ => {
                    return Err(input_error(
                        "unsupported language; expected typescript or go",
                    ));
                }
            });
        } else if !positional && arg == "--document-uri" {
            if document.is_some() {
                return Err(input_error("duplicate --document-uri"));
            }
            document = Some(value(args.next())?);
        } else if !positional && arg == "--text" {
            if text_mode_seen {
                return Err(input_error("duplicate --text"));
            }
            text_mode_seen = true;
            mode = match value(args.next())?.as_str() {
                "all" => TextMode::All,
                "leaves" => TextMode::Leaves,
                "none" => TextMode::None,
                _ => return Err(input_error("unsupported text mode")),
            };
        } else {
            if !positional && arg.to_string_lossy().starts_with('-') && arg != "-" {
                return Err(input_error("unknown option"));
            }
            if input.replace(PathBuf::from(arg)).is_some() {
                return Err(input_error(
                    "exactly one file, directory or stdin is required",
                ));
            }
        }
    }
    let input =
        input.ok_or_else(|| input_error("exactly one file, directory or stdin is required"))?;
    if input != Path::new("-") && input.is_dir() {
        if language.is_some() || document.is_some() {
            return Err(input_error(
                "directory input does not accept --language or --document-uri; each file has its own inferred language and logical URI",
            ));
        }
        return emit_directory(&input, mode);
    }
    if input.extension().is_some_and(|e| e == "tsx") {
        return Err(input_error("TSX is not supported"));
    }
    let stdin = input == Path::new("-");
    let language = if stdin {
        language.ok_or_else(|| input_error("stdin requires --language"))?
    } else {
        language
            .or_else(|| inferred_language(&input))
            .ok_or_else(|| input_error("cannot infer language; use --language"))?
    };
    let document = match document {
        Some(uri) => uri,
        None if stdin => return Err(input_error("stdin requires --document-uri")),
        None => file_uri(&input)?,
    };
    let mut source = Vec::new();
    if stdin {
        std::io::stdin()
            .read_to_end(&mut source)
            .map_err(|e| input_error(e.to_string()))?;
    } else {
        source =
            std::fs::read(&input).map_err(|e| input_error(format!("{}: {e}", input.display())))?;
    }
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    let report = emit(&source, &document, language, mode, &mut writer)?;
    for warning in report.warnings {
        eprintln!("trls: warning: {warning}");
    }
    writer.flush().map_err(Error::Output)
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("trls: {e}");
            std::process::ExitCode::from(match e {
                Error::Input(_) => 2,
                Error::Extraction(_) => 3,
                Error::Output(_) => 4,
            })
        }
    }
}
