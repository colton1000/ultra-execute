# Ultra Execute

Ultra Execute is a small Windows file finder and executable launcher written in Rust.

## Use it

Run `target\release\ultra-execute.exe`. On startup it scans available fixed, removable, and RAM drives. It skips folders Windows does not allow it to read, and it does not follow symbolic links. Network and optical drives are not included.

Enter part or all of a file name to search, without regard to letter case. Results are shown 20 at a time. Files ending in `.exe` are marked `[EXE]`.

- Enter a result number to select an executable. Confirm by typing `y` to launch it.
- Enter `n` or `p` to change pages.
- Enter `s` to start another search.
- Enter `q` to quit.

## Build

Install the Rust toolchain, then run `cargo build --release` from this folder. The executable will be at `target\release\ultra-execute.exe`.
