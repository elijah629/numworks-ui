{ pkgs }:
let
  target = "thumbv7em-none-eabihf";
  rust = pkgs.rust-bin.stable."1.96.0".minimal.override { targets = [ target ]; };
  seedSrc = pkgs.lib.fileset.toSource {
    root = ./device-deps;
    fileset = ./device-deps;
  };
  seedLock = ./device-deps/Cargo.lock;
  vendor = lockFile: pkgs.rustPlatform.importCargoLock {
    inherit lockFile;
    allowBuiltinFetchGit = true;
  };
  sharedVendor = vendor seedLock;
  externalPackages = lockFile:
    builtins.filter (p: p ? source) (builtins.fromTOML (builtins.readFile lockFile)).package;
  packageIdentity = p: [ p.name p.version p.source (p.checksum or null) ];
  sharedPackages = map packageIdentity (externalPackages seedLock);
  cache = pkgs.stdenv.mkDerivation {
    pname = "numworks-arm-dependencies";
    version = "1";
    src = seedSrc;
    cargoDeps = sharedVendor;
    nativeBuildInputs = [ rust pkgs.rustPlatform.cargoSetupHook ];
    dontFixup = true;
    buildPhase = ''
      runHook preBuild
      cargo build --locked --offline --release --target ${target}
      runHook postBuild
    '';
    installPhase = ''
      mkdir -p "$out"
      cp -a target "$out/"
    '';
  };

  forLock = lockFile:
    let compatible = builtins.all
      (p: builtins.elem (packageIdentity p) sharedPackages)
      (externalPackages lockFile);
    in {
      cargoDeps = vendor lockFile;
      # Nixpkgs freshly copies vendored sources even though their content is
      # immutable. Match the Nix store epoch so Cargo can reuse archived
      # build-script fingerprints. Later patches still get newer mtimes.
      prePatch = pkgs.lib.optionalString compatible ''
        case "$cargoDepsCopy" in
          "$NIX_BUILD_TOP"/*) find "$cargoDepsCopy" -type f -exec touch -d @1 -- {} + ;;
          *) echo "Refusing to normalize source timestamps outside the build tree" >&2; exit 1 ;;
        esac
      '';
      # The shared output is immutable. Cargo writes into a copy and still
      # verifies the compiler, profile, features, and dependency fingerprints.
      preBuild = pkgs.lib.optionalString compatible ''
        mkdir -p target
        cp -a ${cache}/target/. target/
        chmod -R u+w target
        echo 'Seeded Cargo with shared NumWorks ARM dependencies'
      '';
    };
in {
  inherit rust forLock;
}
