//! Validate a player's local MIX directory or install a ZIP in a fresh directory.
//! The launcher supplies the destination. Archive names never become output paths.
use rera21_assets::mix;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::process::ExitCode;
use zip::ZipArchive;

const REQUIRED: [&str; 3] = ["language.mix", "multi.mix", "ra2.mix"];
const LIMIT: u64 = 1 << 30;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn check_mix(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err("invalid MIX type or size".into());
    }
    let mut header = Vec::new();
    File::open(path)?.take(787_000).read_to_end(&mut header)?;
    if mix::parse_index(&header, meta.len() as usize)?.is_empty() {
        return Err("empty MIX index".into());
    }
    Ok(())
}

fn check_directory(dir: &Path) -> Result<()> {
    let mut found = [false; REQUIRED.len()];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(i) = REQUIRED.iter().position(|n| name.eq_ignore_ascii_case(n)) else {
            continue;
        };
        if found[i] {
            return Err("ambiguous MIX names".into());
        }
        check_mix(&entry.path())?;
        found[i] = true;
    }
    if !found.iter().all(|v| *v) {
        return Err("missing MIX files".into());
    }
    Ok(())
}

fn unpack(source: &Path, dest: &Path) -> Result<()> {
    let meta = fs::metadata(source)?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err("invalid archive type or size".into());
    }
    let mut zip = ZipArchive::new(BufReader::new(File::open(source)?))?;
    if zip.len() > 4096 || zip.has_overlapping_files()? {
        return Err("invalid ZIP layout".into());
    }
    let mut parent = None;
    let mut remaining = LIMIT;
    for index in 0..zip.len() {
        let raw = zip.by_index_raw(index)?;
        let name = raw.name();
        if name.starts_with("__MACOSX/") || raw.is_dir() {
            continue;
        }
        let (folder, leaf) = name.rsplit_once('/').unwrap_or(("", name));
        let Some(output) = REQUIRED.iter().find(|n| leaf.eq_ignore_ascii_case(n)) else {
            continue;
        };
        if name.starts_with('/')
            || name.contains(['\\', ':', '\0'])
            || folder.split('/').any(|part| matches!(part, "." | ".."))
            || !raw.is_file()
            || raw.encrypted()
            || parent.as_deref().is_some_and(|p| p != folder)
        {
            return Err("unsafe or ambiguous MIX entry".into());
        }
        parent = Some(folder.to_owned());
        let size = raw.size();
        remaining = remaining
            .checked_sub(size)
            .ok_or("ZIP expands beyond 1 GiB")?;
        drop(raw);
        let mut output = File::create_new(dest.join(output))?;
        // Read one byte beyond the advertised length to check EOF and the ZIP CRC.
        if io::copy(&mut zip.by_index(index)?.take(size + 1), &mut output)? != size {
            return Err("incorrect uncompressed length".into());
        }
    }
    check_directory(dest)
}

fn install(source: &Path, dest: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dest)?;
    if let Err(err) = unpack(source, dest) {
        fs::remove_dir_all(dest)?;
        return Err(err);
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [op, dir] if op == "check" => check_directory(Path::new(dir)),
        [op, src, dest] if op == "install" => install(Path::new(src), Path::new(dest)),
        _ => Err("expected check DIR or install ZIP NEW_DIRECTORY".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Game data: {error}");
            ExitCode::FAILURE
        }
    }
}
