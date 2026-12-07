{ pkgs }:
pkgs.buildNpmPackage {
  pname = "nwlink";
  version = "1.0.0";
  src = ./.;
  npmDepsHash = "sha256-0nrXy+t7DFFZbASbfzB39UmFEESlVSumTQURmlNo2BQ=";
  dontNpmBuild = true;
  npmFlags = [ "--ignore-scripts" ];
  nativeBuildInputs = [ pkgs.makeWrapper ];
  installPhase = ''
    mkdir -p $out/lib/nwlink $out/bin
    cp -r node_modules $out/lib/nwlink/
    makeWrapper ${pkgs.nodejs}/bin/node $out/bin/nwlink \
      --add-flags $out/lib/nwlink/node_modules/nwlink/bin/nwlink \
      --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [ pkgs.udev ])}
  '';
}
