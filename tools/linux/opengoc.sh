#!/bin/sh
# Start OpenGOC from this unpacked package and remember the game folder, so the
# long form with --game-exe and --game-dir is only needed once.
#   ./opengoc.sh                    use the remembered choice (asked on the first run)
#   ./opengoc.sh "/path/to/game"    use this game folder and remember it
#   ./opengoc.sh --game-exe "/path/to/game/game.exe" [--game-dir ...]
#                                   use this executable and remember it
#   ./opengoc.sh --windowed         anything else is passed to ./opengoc unchanged
# The game folder is only read. The choice is kept in
# ${XDG_CONFIG_HOME:-$HOME/.config}/opengoc/game-dir (a folder) or game-exe
# (an executable, and on its second line the --game-dir folder if one was given).
set -u

prog=${0##*/}
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd) || exit 1
game=$here/opengoc
tries=3

if [ -n "${XDG_CONFIG_HOME:-}" ]; then
    conf_dir=$XDG_CONFIG_HOME/opengoc
elif [ -n "${HOME:-}" ]; then
    conf_dir=$HOME/.config/opengoc
else
    printf '%s: set HOME or XDG_CONFIG_HOME first\n' "$prog" >&2
    exit 1
fi
conf_file=$conf_dir/game-dir
conf_exe=$conf_dir/game-exe
conf_save=$conf_dir/save-dir

say() { printf '%s\n' "$*"; }
warn() { printf '%s: %s\n' "$prog" "$*" >&2; }
die() {
    warn "$*"
    exit 1
}
usage() {
    say "usage: $prog [game folder] [options]"
    say ""
    say "Start OpenGOC from this folder. The first run asks for the Windows game"
    say "installation you own (it is only read); later runs use it again."
    say ""
    say "  ./$prog                    start with the remembered game folder"
    say "  ./$prog \"/path/to/game\"    use this game folder and remember it"
    say "  ./$prog --game-exe \"/path/to/game/game.exe\""
    say "                             use this game executable and remember it (for a"
    say "                             folder holding several executables)"
    say "  ./$prog --save-dir DIR     choose an existing save folder and remember it"
    say "  ./$prog --browse-save-dir  choose a folder with Zenity"
    say "  ./$prog --reset-save-dir   use the default save folder again"
    say "  ./$prog --windowed         further arguments go to ./opengoc as they are"
    say ""
    say "The remembered folder is stored in ${conf_file}, a remembered"
    say "executable in ${conf_exe}."
}

case ${1:-} in
-h | --help)
    usage
    exit 0
    ;;
esac

[ -x "$game" ] || die "$game is missing or not executable; unpack the whole package (or build one with tools/package_linux.sh)."

absolute() {
    case $1 in
    /*) printf '%s\n' "$1" ;;
    *) printf '%s/%s\n' "$PWD" "$1" ;;
    esac
}

# The save preference is independent of the install selector. Never fall back to
# another folder when a drive has gone away. Only the preference file is reset.
save= save_changed=
case ${1:-} in
--browse-save-dir)
    command -v zenity >/dev/null 2>&1 || die "install Zenity or use --save-dir DIR"
    save=$(zenity --file-selection --directory --title="Choose a save folder") || exit 0
    save_changed=1
    shift ;;
--reset-save-dir)
    rm -f "$conf_save" || die "could not reset the save folder"
    shift ;;
--save-dir)
    [ -n "${2:-}" ] || die "--save-dir needs a folder"
    save=$(absolute "$2")
    save_changed=1
    shift 2 ;;
esac

start_game() {
    if [ -z "$save_changed" ] && [ -r "$conf_save" ]; then
        IFS= read -r save <"$conf_save" || die "cannot read $conf_save"
    fi
    if [ -n "$save" ]; then
        [ -d "$save" ] || die "save folder unavailable: $save; use --reset-save-dir to reset"
        if [ -z "$save_passed" ]; then set -- "$@" --save-dir "$save"; fi
    fi
    "$game" "$@" || return $?
    if [ -n "$save_changed" ]; then
        mkdir -p "$conf_dir" && printf '%s\n' "$save" >"$conf_save" || warn "could not write $conf_save"
    fi
    return 0
}

# A command line that already selects the game goes through untouched. One that
# names the executable is remembered after a clean exit.
sel_exe= sel_dir= selected= prev= save_passed=
for a in "$@"; do
    case $prev in
    --game-exe) sel_exe=$a ;;
    --game-dir) sel_dir=$a ;;
    --save-dir)
        [ -z "$save_changed" ] && [ -n "$a" ] || die "give one save folder"
        save=$(absolute "$a")
        save_passed=1
        save_changed=1 ;;
    esac
    case $a in
    --game-dir | --game-exe) selected=1 ;;
    esac
    prev=$a
done
[ "$prev" != --save-dir ] || die "--save-dir needs a folder"
if [ -n "$selected" ]; then
    start_game "$@"
    status=$?
    [ -n "$sel_exe" ] || exit "$status"
    if [ "$status" -eq 0 ]; then
        sel_exe=$(absolute "$sel_exe")
        if [ -n "$sel_dir" ]; then sel_dir=$(absolute "$sel_dir"); fi
        if mkdir -p "$conf_dir" 2>/dev/null && { printf '%s\n' "$sel_exe" && if [ -n "$sel_dir" ]; then printf '%s\n' "$sel_dir"; fi; } >"$conf_exe" 2>/dev/null; then
            say "Remembered the game executable in $conf_exe; next time just run ./$prog"
        else
            warn "could not write $conf_exe; give the game executable again next time"
        fi
    fi
    exit "$status"
fi

dir= exe= exe_dir=
if [ $# -gt 0 ]; then
    case $1 in
    -*) ;;
    *)
        dir=$1
        shift
        ;;
    esac
fi

if [ -z "$dir" ] && [ -r "$conf_exe" ]; then
    exe=$(sed -n '1p' "$conf_exe" 2>/dev/null)
    exe_dir=$(sed -n '2p' "$conf_exe" 2>/dev/null)
    if [ -n "$exe" ] && [ -f "$exe" ] && { [ -z "$exe_dir" ] || [ -d "$exe_dir" ]; }; then
        say "Using the remembered game executable: $exe"
        say "Give a game folder with: ./$prog \"/path/to/game\""
    else
        warn "the remembered game executable is gone; using the remembered folder or asking again"
        exe= exe_dir=
    fi
fi

if [ -z "$dir" ] && [ -z "$exe" ] && [ -r "$conf_file" ]; then
    remembered=$(sed -n '1p' "$conf_file" 2>/dev/null)
    if [ -n "$remembered" ] && [ -d "$remembered" ]; then
        dir=$remembered
        say "Using the remembered game folder: $dir"
        say "Give another one with: ./$prog \"/path/to/game\""
    else
        warn "the remembered game folder is gone; asking again"
    fi
fi

n=0
while [ -z "$dir" ] && [ -z "$exe" ]; do
    n=$((n + 1))
    [ "$n" -le "$tries" ] || die "no game folder after $tries tries; run: ./$prog \"/path/to/game\""
    [ -t 0 ] || die "no game folder given and none remembered; run: ./$prog \"/path/to/game\""
    printf 'Game folder (the Windows install you own, holding the game executable): '
    IFS= read -r dir || dir=
    case $dir in
    \"*\") dir=${dir#\"} && dir=${dir%\"} ;;
    esac
    case $dir in
    "~") dir=${HOME:-} ;;
    "~/"*) dir=${HOME:-}/${dir#"~/"} ;;
    esac
    if [ -n "$dir" ] && [ ! -d "$dir" ]; then
        warn "not a folder: $dir; enter the folder containing your original game's files"
        dir=
    fi
done

if [ -z "$exe" ]; then
    dir=$(absolute "$dir")
    while [ "$dir" != / ] && [ "${dir%/}" != "$dir" ]; do dir=${dir%/}; done
    [ -d "$dir" ] || die "no such folder: $dir; run ./$prog \"/path/to/game-install\" with the folder containing your original game's files"
fi

# Let OpenGOC identify the game's 32-bit executable in the folder (with several,
# the one whose data it can read). Do not guess by file size: installs can
# contain several unrelated executables.

if command -v ldd >/dev/null 2>&1; then
    missing=$(ldd "$game" 2>/dev/null | grep 'not found')
    if [ -n "$missing" ]; then
        warn "some runtime libraries are missing; the game may not start:"
        printf '%s\n' "$missing" >&2
        warn "on Ubuntu/Debian: sudo apt-get update && sudo apt-get install -y libxkbcommon-x11-0 libpulse0 fonts-liberation"
    fi
fi

if [ -n "$exe" ]; then
    if [ -n "$exe_dir" ]; then set -- --game-dir "$exe_dir" "$@"; fi
    set -- --game-exe "$exe" "$@"
    say "Starting $game with the game executable $exe."
    start_game "$@"
    exit $?
fi

set -- --game-dir "$dir" "$@"

say "Starting $game with the game folder $dir."
start_game "$@"
status=$?

# A folder chosen now replaces a remembered executable.
if [ "$status" -eq 0 ] && [ -e "$conf_exe" ]; then
    rm -f "$conf_exe" 2>/dev/null || warn "could not remove $conf_exe; it is still used when no folder is given"
fi
if [ "$status" -eq 0 ] && [ "$dir" != "$(sed -n '1p' "$conf_file" 2>/dev/null)" ]; then
    if mkdir -p "$conf_dir" 2>/dev/null && printf '%s\n' "$dir" >"$conf_file" 2>/dev/null; then
        say "Remembered the game folder in $conf_file; next time just run ./$prog"
    else
        warn "could not write $conf_file; give the game folder again next time"
    fi
fi
exit "$status"
