{
  description = "Cambalache — Trueque privado post-cuántico inspirado en AHB";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      forAllSystems = f:
        nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      devShells = forAllSystems (pkgs:
        let
          baseTools = with pkgs; [
            git
            jq
            ripgrep
            pkg-config
          ];

          rustBase = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            rust-analyzer
          ];

          uiBase = with pkgs; [
            nodejs_22
            pnpm
          ];
        in
        {
          # Entorno ligero por defecto: Rust + TypeScript/Node + utilidades base
          default = pkgs.mkShell {
            name = "cambalache-default";
            packages = baseTools ++ rustBase ++ uiBase;
            shellHook = ''
              export RUST_BACKTRACE=1
              echo "Entorno Cambalache listo (default: Rust + Node/pnpm)."
              echo "Otros shells: nix develop .#rust | .#ui | .#contracts"
            '';
          };

          # Shell dedicado a módulos Rust (seguridad, MPC, backend AHB)
          rust = pkgs.mkShell {
            name = "cambalache-rust";
            packages = baseTools ++ rustBase ++ (with pkgs; [
              openssl
              cargo-nextest
              cargo-watch
            ]);
            shellHook = ''
              export RUST_BACKTRACE=1
              echo "Entorno Cambalache listo (rust)."
            '';
          };

          # Shell dedicado a módulos UI en TypeScript
          ui = pkgs.mkShell {
            name = "cambalache-ui";
            packages = baseTools ++ uiBase ++ (with pkgs; [
              typescript
              typescript-language-server
            ]);
            shellHook = ''
              echo "Entorno Cambalache listo (ui: TypeScript + pnpm)."
            '';
          };

          # Shell dedicado a contratos HTLC (EVM + Solana)
          contracts = pkgs.mkShell {
            name = "cambalache-contracts";
            packages = baseTools ++ rustBase ++ (with pkgs; [
              openssl
              foundry
              solc
              solana-cli
              anchor
            ]);
            shellHook = ''
              export RUST_BACKTRACE=1
              echo "Entorno Cambalache listo (contracts: Foundry/Solidity + Solana/Anchor)."
            '';
          };
        }
      );

      # Verificación ligera de invariantes de estructura del repositorio
      checks = forAllSystems (pkgs: {
        repo-invariants = pkgs.runCommand "cambalache-repo-invariants" {
          nativeBuildInputs = [ pkgs.bash pkgs.findutils pkgs.ripgrep pkgs.gnugrep ];
        } ''
          cp -r ${self} src
          chmod -R u+w src
          cd src
          bash ./scripts/check-repo.sh
          touch $out
        '';
      });
    };
}
