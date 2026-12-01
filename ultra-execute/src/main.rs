use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[cfg(windows)]
fn scan_roots() -> Vec<PathBuf> {
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root_path_name: *const u16) -> u32;
    }

    let mut roots = Vec::new();
    let drives = unsafe { GetLogicalDrives() };
    for index in 0..26 {
        if drives & (1 << index) == 0 {
            continue;
        }
        let letter = (b'A' + index as u8) as char;
        let path = format!("{letter}:\\");
        let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let drive_type = unsafe { GetDriveTypeW(wide_path.as_ptr()) };
        if matches!(drive_type, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_RAMDISK) {
            roots.push(PathBuf::from(path));
        }
    }
    roots
}

#[cfg(not(windows))]
fn scan_roots() -> Vec<PathBuf> {
    std::env::current_dir().into_iter().collect()
}

fn scan_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let started = Instant::now();
    let mut files = Vec::new();
    let mut pending = roots.to_vec();
    let mut visited = 0_u64;
    let mut skipped = 0_u64;

    println!("Scanning {} drive(s). This can take a while on large drives.", roots.len());
    while let Some(directory) = pending.pop() {
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            visited += 1;
            if visited % 100_000 == 0 {
                print!("\rChecked {visited} entries; found {} files...", files.len());
                let _ = io::stdout().flush();
            }

            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };

            // Avoid following shortcuts and directory links, which can loop back
            // into already-scanned folders.
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() {
                files.push(path);
            }
        }
    }

    files.sort_unstable_by(|left, right| {
        left.to_string_lossy()
            .to_lowercase()
            .cmp(&right.to_string_lossy().to_lowercase())
    });
    println!(
        "\rFound {} files across {} drive(s) in {:.1}s. Skipped {} inaccessible locations.\n",
        files.len(),
        roots.len(),
        started.elapsed().as_secs_f64(),
        skipped
    );
    files
}

fn is_executable(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("exe"))
}

fn read_line(prompt: &str) -> io::Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_owned())
}

fn run_search(files: &[PathBuf], query: &str) {
    let needle = query.to_lowercase();
    let matches: Vec<usize> = files
        .iter()
        .enumerate()
        .filter_map(|(index, path)| {
            let name = path.file_name()?.to_string_lossy().to_lowercase();
            name.contains(&needle).then_some(index)
        })
        .collect();

    if matches.is_empty() {
        println!("No file names matched \"{query}\".");
        return;
    }

    const PAGE_SIZE: usize = 20;
    let mut page = 0;
    loop {
        let start = page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(matches.len());
        println!("\nMatches {}-{} of {} for \"{}\":", start + 1, end, matches.len(), query);
        for (visible_index, file_index) in matches[start..end].iter().enumerate() {
            let path = &files[*file_index];
            let marker = if is_executable(path) { " [EXE]" } else { "" };
            println!(
                "  {:>3}. {}{}",
                start + visible_index + 1,
                path.display(),
                marker
            );
        }
        println!("\nCommands: number (open an .exe), n (next page), p (previous), s (new search), q (quit)");
        let command = match read_line("> ") {
            Ok(command) => command,
            Err(_) => return,
        };

        match command.to_lowercase().as_str() {
            "n" if end < matches.len() => page += 1,
            "n" => println!("You are on the last page."),
            "p" if page > 0 => page -= 1,
            "p" => println!("You are on the first page."),
            "s" | "q" => return,
            _ => match command.parse::<usize>() {
                Ok(number) if (1..=matches.len()).contains(&number) => {
                    let path = &files[matches[number - 1]];
                    if !is_executable(path) {
                        println!("That file is not an .exe. Choose a result marked [EXE].");
                        continue;
                    }
                    println!("\nSelected: {}", path.display());
                    match read_line("Launch this program? Type y to continue: ") {
                        Ok(answer) if answer.eq_ignore_ascii_case("y") => {
                            match Command::new(path).spawn() {
                                Ok(_) => println!("Program started."),
                                Err(error) => println!("Could not start the program: {error}"),
                            }
                        }
                        Ok(_) => println!("Launch cancelled."),
                        Err(_) => return,
                    }
                }
                _ => println!("Enter a result number or one of the listed commands."),
            },
        }
    }
}

fn main() {
    println!("Ultra Execute — file finder and EXE launcher\n");
    let roots = scan_roots();
    if roots.is_empty() {
        println!("No supported drives were found.");
        return;
    }
    for root in &roots {
        println!("Drive: {}", root.display());
    }
    let files = scan_files(&roots);

    loop {
        let query = match read_line("Search file names (or q to quit): ") {
            Ok(query) => query,
            Err(_) => break,
        };
        if query.eq_ignore_ascii_case("q") {
            break;
        }
        run_search(&files, &query);
    }

    println!("Goodbye.");
}
