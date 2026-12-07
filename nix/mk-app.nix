{ nixpkgs, rust-overlay }:
{ self
, binary
, artifactName ? "${binary}.nwa"
, features ? "device"
, sharedDeps ? true
, extend ? null
}:
let
  lib = nixpkgs.lib;
  manifest = builtins.fromTOML (builtins.readFile (self + "/Cargo.toml"));
  target = "thumbv7em-none-eabihf";
  systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
  outputs = lib.genAttrs systems (system:
    let
      pkgs = import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; };
      usb = import ./default.nix { inherit pkgs; };
      device = import ./device-build.nix { inherit pkgs; };
      lockFile = self + "/Cargo.lock";
      dependencies = if sharedDeps then device.forLock lockFile else {
        cargoDeps = pkgs.rustPlatform.importCargoLock { inherit lockFile; allowBuiltinFetchGit = true; };
        prePatch = "";
        preBuild = "";
      };
      mkDevicePackage =
        { pname ? manifest.package.name
        , src ? self
        , cargoFeatures ? features
        , checkPhase ? ''
            runHook preCheck
            cargo test --offline --locked --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget} --features ${lib.escapeShellArg cargoFeatures}
            runHook postCheck
          ''
        , postInstall ? ""
        }:
        pkgs.stdenv.mkDerivation {
          inherit pname src checkPhase postInstall;
          inherit (manifest.package) version;
          nativeBuildInputs = [ device.rust pkgs.rustPlatform.cargoSetupHook ];
          inherit (dependencies) cargoDeps prePatch preBuild;
          dontFixup = true;
          buildPhase = ''
            runHook preBuild
            cargo build --verbose --offline --locked --release --target ${target} \
              --no-default-features --features ${lib.escapeShellArg cargoFeatures} --bin ${lib.escapeShellArg binary}
            runHook postBuild
          '';
          doCheck = true;
          installPhase = ''
            runHook preInstall
            mkdir -p "$out"
            cp target/${target}/release/${lib.escapeShellArg binary} "$out"/${lib.escapeShellArg artifactName}
            for doc in README.md LICENSE LICENSE-MIT LICENSE-APACHE; do
              if [[ -f "$doc" ]]; then cp "$doc" "$out/"; fi
            done
            runHook postInstall
          '';
        };
      package = mkDevicePackage { };
      base = {
        packages.default = package;
        apps = {
          install = usb.makeInstall "${self.packages.${system}.default}/${artifactName}";
          inherit (usb) doctor;
        };
        checks.default = package;
        devShells.default = pkgs.mkShell { packages = [ device.rust ]; };
      };
      extra = lib.optionalAttrs (extend != null) (import extend {
        inherit self pkgs system mkDevicePackage usb base;
      });
    in lib.mapAttrs (name: group: group // (extra.${name} or { })) base);
in
lib.genAttrs [ "packages" "apps" "checks" "devShells" ]
  (name: lib.mapAttrs (_: systemOutputs: systemOutputs.${name}) outputs)
  // {
    nixosModules = rec {
      numworks-usb = import ./nixos-usb.nix;
      default = numworks-usb;
    };
  }
