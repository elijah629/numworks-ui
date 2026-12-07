{
  description = "NumWorks UI and reusable app build/installer";
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };
  outputs = { nixpkgs, rust-overlay, ... }: {
    lib.mkApp = import ./nix/mk-app.nix { inherit nixpkgs rust-overlay; };
    nixosModules.numworks-usb = import ./nix/nixos-usb.nix;
  };
}
