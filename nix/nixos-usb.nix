{ pkgs, ... }: {
  services.udev.packages = [ (pkgs.writeTextDir "lib/udev/rules.d/70-numworks.rules" ''
    SUBSYSTEM=="usb", ATTR{idVendor}=="0483", ATTR{idProduct}=="a291", TAG+="uaccess"
  '') ];
}
