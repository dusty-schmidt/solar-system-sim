#!/bin/sh
# Installs or updates the simulator on a Mac or on Linux:
#   curl -fsSL https://raw.githubusercontent.com/dusty-schmidt/solar-system-sim/main/install.sh | sh
# It puts one file, solar-system-sim, into ~/.local/bin and makes sure that typing its name in a terminal finds it.
set -eu

from=${SOLAR_SIM_FROM:-https://github.com/dusty-schmidt/solar-system-sim/releases/latest/download} # tests use another place
folder=$HOME/.local/bin
program=$folder/solar-system-sim

stop() {
  echo "$1" >&2
  exit 1
}

# New terminals read this file when they open. Which one it is depends on the shell.
add_to_path() {
  case ${SHELL:-} in
    */zsh) startup=${ZDOTDIR:-$HOME}/.zshrc ;;
    */bash) if [ "$(uname)" = Darwin ]; then startup=$HOME/.bash_profile; else startup=$HOME/.bashrc; fi ;;
    *) echo "Add $folder to your PATH to start it by name."; return ;;
  esac
  line='export PATH="$HOME/.local/bin:$PATH"'
  grep -qsF "$line" "$startup" || printf '\n# So that programs in ~/.local/bin are found, such as solar-system-sim\n%s\n' "$line" >> "$startup"
  echo "To start it by name, open a new terminal first ($startup now adds $folder to the PATH)."
}

# All of it is in a function, so that nothing happens if the download of this script breaks off halfway.
main() {
  case "$(uname) $(uname -m)" in
    Darwin*) file=solar-system-sim-mac.zip ;;
    "Linux x86_64") file=solar-system-sim-linux.tar.gz ;;
    *) stop "There is no ready-made version for $(uname) on $(uname -m). Build it yourself: https://github.com/dusty-schmidt/solar-system-sim#build-it-yourself" ;;
  esac
  # Someone who builds it from the code has a link here, to a script in the repository.
  [ ! -L "$program" ] || stop "$program belongs to a copy that you build yourself. Update that one with git pull, or delete the link and try again."

  new=$(mktemp -d)
  trap 'rm -rf "$new"' EXIT
  echo "Downloading $file"
  curl -fsSL "$from/$file" -o "$new/$file" || stop "The download failed. Is this computer online?"
  case $file in
    *.zip) unzip -q "$new/$file" -d "$new" ;;
    *) tar -xzf "$new/$file" -C "$new" ;;
  esac
  "$new/solar-system-sim" --help > /dev/null || stop "It does not run on this computer. Linux has to be from about 2022 or newer."

  mkdir -p "$folder"
  mv -f "$new/solar-system-sim" "$program"
  echo "Installed: $program"
  case ":$PATH:" in
    *":$folder:"*) echo "Start it with: solar-system-sim" ;;
    *) add_to_path; echo "Or start it right now with: ~/.local/bin/solar-system-sim" ;;
  esac
}

main
