# Build fleet reproducibly from the lockfile: `nix-build fleet` (or `nix build -f fleet`).
{ pkgs ? import <nixpkgs> { } }:
pkgs.rustPlatform.buildRustPackage {
  pname = "fleet";
  version = "0.1.0";
  src = pkgs.lib.cleanSourceWith {
    src = ./.;
    filter = path: _type: !(pkgs.lib.hasInfix "/target" path);
  };
  cargoLock.lockFile = ./Cargo.lock;
  meta.mainProgram = "fleet";
}
