# Build fleet reproducibly from the lockfile: `nix-build fleet` (or `nix build -f fleet`). The
# compiler is the nightly that rust-toolchain.toml pins, from a pinned rust-overlay, so nix and cargo
# build with the same rustc.
let
  rust-overlay = import (builtins.fetchTarball {
    url = "https://github.com/oxalica/rust-overlay/archive/50e7fb59e4cb12a3371e42eebfb392fe9ffc963d.tar.gz";
    sha256 = "0xqlz4nyfnqk4xq54c1v15q6jqarcz860i0wfs8na9rfqsr00w99";
  });
in
{ pkgs ? import <nixpkgs> { } }:
let
  # Extended here rather than in the default argument, so a caller's own pkgs works too.
  toolchain = (pkgs.extend rust-overlay).rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
  rustPlatform = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
in
rustPlatform.buildRustPackage {
  pname = "fleet";
  version = "0.1.0";
  src = pkgs.lib.cleanSourceWith {
    src = ./.;
    filter = path: _type: !(pkgs.lib.hasInfix "/target" path);
  };
  cargoLock.lockFile = ./Cargo.lock;
  # tests/cli.rs drives a local git remote for the main alarm.
  nativeCheckInputs = [ pkgs.git ];
  meta.mainProgram = "fleet";
}
