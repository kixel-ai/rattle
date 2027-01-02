{
  description = "Rattle and AnTT development tools";

  inputs = {
    quest.url = "github:kixel-ai/quest";
    nixpkgs.follows = "quest/nixpkgs";
    rust-overlay.follows = "quest/rust-overlay";
  };

  outputs =
    {
      self,
      quest,
      nixpkgs,
      rust-overlay,
    }:
    let
      inherit (nixpkgs) lib;
      linux = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      systems = linux ++ [ "aarch64-darwin" ];
      toolchain = (builtins.fromTOML (builtins.readFile ./antt/rust-toolchain.toml)).toolchain;

      tools = lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };
          rust = pkgs.rust-bin.fromRustupToolchain (
            toolchain
            // {
              components = toolchain.components ++ [ "llvm-tools" ];
              targets =
                (toolchain.targets or [ ]) ++ lib.optional (system == "x86_64-linux") "x86_64-unknown-linux-musl";
            }
          );
        in
        {
          inherit pkgs;
          # rust-overlay propagates stdenv.cc even through mkShellNoCC.
          # Expose only the commands so gcc and ld stay host tools outside FHS.
          # Bazelisk also ships a sha256sum incompatible with GNU coreutils.
          common = pkgs.runCommand "rattle-tools" { } ''
            mkdir -p "$out/bin"
            ln -s ${rust}/bin/* ${lib.getExe pkgs.bazelisk} "$out/bin/"
            ln -s bazelisk "$out/bin/bazel"
            # check-static.sh uses BSD stat on macOS, ahead of stdenv's GNU stat.
            ${lib.optionalString pkgs.stdenv.hostPlatform.isDarwin ''ln -s /usr/bin/stat "$out/bin/stat"''}
          '';
        }
      );
    in
    {
      # Keep Quest's systemd-run on the host, with the host C toolchain.
      devShells = lib.genAttrs systems (
        system:
        let
          inherit (tools.${system}) pkgs common;
        in
        {
          default = pkgs.mkShellNoCC {
            packages = [ common ] ++ lib.optional pkgs.stdenv.hostPlatform.isLinux self.packages.${system}.fhs;
            shellHook = quest.lib.mbxShellHook;
          };
        }
      );

      packages = lib.genAttrs linux (
        system:
        let
          inherit (tools.${system}) pkgs common;
        in
        {
          fhs = pkgs.buildFHSEnv {
            name = "rattle-fhs";
            # buildFHSEnv supplies glibc, /bin/bash, coreutils and the GNU text and archive tools.
            targetPkgs =
              p:
              let
                # Match distros that configure GCC with --enable-linker-build-id,
                # pinned to sha1 so rust-lld (invoked by rustc via -fuse-ld=lld)
                # emits the 20-byte SHA-1 note AnTT's cache identity expects.
                gcc = p.gcc.override {
                  extraBuildCommands = ''
                    # Bazel clears the environment that lets the linker find /usr/lib. The shared folder is first, so
                    # that only -static takes libc.a.
                    echo "-L${p.glibc}/lib -L${p.glibc.static}/lib" >> "$out/nix-support/cc-ldflags"
                    printf '*link:\n+ %%{!r:--build-id=sha1}\n' > "$out/nix-support/build-id.specs"
                    cat <<EOF > "$out/nix-support/cc-wrapper-hook"
                    if (( ! dontLink && ! cc1 )) && [[ "\$*" != -v ]]; then
                      extraBefore+=(-specs=$out/nix-support/build-id.specs)
                    fi
                    EOF
                  '';
                };
              in
              [
                common
                gcc
                p.binutils
                p.zlib # Bazel's bundled JVM
                p.util-linux
                p.python313 # Unicode 15.1.0, as antt/tools/invisible-characters/invisible_characters.py requires
                p.git
                p.pkg-config
                p.time # /usr/bin/time in measure.sh
              ];
            extraPreBwrapCmds = ''
              if [[ ''${1-} == -- ]]; then shift; fi
              if (( $# == 0 )); then set -- bash; fi
              if [[ ''${RATTLE_IN_FHS-} == 1 ]]; then exec "$@"; fi
              # Make nested calls work even when entered through nix run.
              export PATH="''${0%/*}:$PATH"
              # NixOS may expose the static file without the /etc symlink.
              bazelrc=/etc/bazel.bazelrc
              if [[ ! -e $bazelrc ]]; then bazelrc=/etc/static/bazel.bazelrc; fi
            '';
            extraBwrapArgs = [ ''--ro-bind-try "$bazelrc" /etc/bazel.bazelrc'' ];
            profile = ''
              export RATTLE_IN_FHS=1
              ${quest.lib.mbxShellHook}
            '';
            runScript = "env --";
          };
        }
      );

      apps = lib.genAttrs linux (system: {
        fhs = {
          type = "app";
          program = lib.getExe self.packages.${system}.fhs;
          meta.description = "Run a command in Rattle's Linux FHS environment";
        };
      });
    };
}
