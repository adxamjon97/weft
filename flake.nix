{
  description = "Weft: a declarative UI language that compiles to small native Rust binaries";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      # Libraries a window opens at run time (winit, softbuffer, wgpu load them with dlopen).
      runtimeLibs = pkgs: with pkgs; lib.optionals stdenv.isLinux [
        wayland
        libxkbcommon
        libx11
        libxcursor
        libxi
        libxrandr
        vulkan-loader
        libGL
      ];

      weft = pkgs: { headless ? false }: pkgs.rustPlatform.buildRustPackage {
        pname = if headless then "weft-headless" else "weft";
        version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
        src = pkgs.lib.cleanSource ./.;
        cargoLock.lockFile = ./Cargo.lock;
        cargoBuildFlags = [ "-p" "weft-ui-cli" ] ++ pkgs.lib.optionals headless [ "--no-default-features" ];
        doCheck = false;
        nativeBuildInputs = [ pkgs.makeWrapper ];
        postFixup = pkgs.lib.optionalString (!headless && pkgs.stdenv.isLinux) ''
          wrapProgram $out/bin/weft --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)}
        '';
        meta = {
          description = "Weft UI language: check, run with hot reload, test, render, docs, MCP server";
          license = with pkgs.lib.licenses; [ mit asl20 zlib ];
          mainProgram = "weft";
        };
      };
    in
    {
      packages = forAll (pkgs: {
        default = weft pkgs { };
        headless = weft pkgs { headless = true; };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer nodejs ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}
