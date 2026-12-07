{ pkgs }:
let
  nwlink = import ./nwlink { inherit pkgs; };
  makeUsbApp = { name, command, runtimeInputs ? [ ] }:
    let script = pkgs.writeShellApplication {
      inherit name;
      runtimeInputs = [ nwlink pkgs.nodejs pkgs.coreutils pkgs.python3 ] ++ runtimeInputs;
      text = ''
        export NUMWORKS_APP_SET=${./app-set.py}
        export NUMWORKS_BASH=${pkgs.bash}/bin/bash
        export NUMWORKS_NWLINK=${nwlink}/lib/nwlink/node_modules
        ${pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
          export LD_LIBRARY_PATH=${pkgs.lib.makeLibraryPath [ pkgs.udev ]}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}
        ''}
        ${builtins.readFile ./usb.sh}
        ${command}
      '';
    };
    in { type = "app"; program = "${script}/bin/${name}"; };
in {
  inherit nwlink makeUsbApp;
  shell = ./usb.sh;
  appSet = ./app-set.py;
  makeInstall = artifact: makeUsbApp {
    name = "numworks-install";
    command = ''
      NUMWORKS_ARTIFACT=${pkgs.lib.escapeShellArg (toString artifact)}
      ${builtins.readFile ./install.sh}
    '';
  };
  doctor = makeUsbApp {
    name = "numworks-doctor";
    command = "numworks_doctor";
  };
}
