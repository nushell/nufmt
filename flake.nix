{
  description = "The Nushell Formatter";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
  };

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forEachSystem = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      cargoPackage = (lib.importTOML ./Cargo.toml).package;
    in
    {
      packages = forEachSystem (
        pkgs:
        let
          nufmt = pkgs.rustPlatform.buildRustPackage {
            pname = cargoPackage.name;
            inherit (cargoPackage) version;
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./README.md
                ./src
                ./tests
                ./benches
              ];
            };
            cargoLock.lockFile = ./Cargo.lock;

            meta = {
              inherit (cargoPackage) description;
              homepage = cargoPackage.repository;
              license = lib.getLicenseFromSpdxId cargoPackage.license;
              mainProgram = cargoPackage.name;
            };
          };
        in
        {
          inherit nufmt;
          default = nufmt;
        }
      );

      checks = lib.mapAttrs (_: packages: {
        inherit (packages) nufmt;
      }) self.packages;

      devShells = forEachSystem (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = with pkgs; [
            nushell

            # Not included in the package dependencies, but used for development
            rust-analyzer
            rustfmt
            clippy
          ];
        };
      });

      formatter = forEachSystem (pkgs: pkgs.nixfmt-tree);
    };
}
