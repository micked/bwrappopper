{
  inputs = {
    nixpkgs.url = "nixpkgs/nixos-unstable";
  };
  outputs = {
    self,
    nixpkgs,
    ...
  } @ inputs: {
    packages.x86_64-linux = let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in {
      default = pkgs.rustPlatform.buildRustPackage rec {
        pname = "bwrappopper";
        version = "0.1.0";

        srcs = [
          ./Cargo.lock
          ./Cargo.toml
          ./src
        ];

        unpackPhase = ''
          runHook preUnpack
          for srcFile in $srcs; do
            cp -r $srcFile $(stripHash $srcFile)
          done
          chmod -R +w ./*
          runHook postUnpack
        '';

        doCheck = false;
        cargoHash = "sha256-jUYlUeHeJtr6ZrXGizMCX8EQLrlFXJlUDEFQiUCQyWQ=";
      };
    };
  };
}
