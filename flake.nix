{
  description = "nixmon: a tracing daemon for Linux, and an observer of what a checked step's processes do";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
    # provable, as its own gate admits it: the channel's flake gives the admitted commit's
    # library and its built command.
    provable.url = "git+https://github.com/breathe/provable?ref=refs/provable/channel/main";
  };

  outputs =
    {
      self,
      nixpkgs,
      provable,
    }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (nixpkgs) lib;
      # What the channel admitted, read from where this machine fetches it.
      provable' = provable.sourceFrom "git+https://github.com/breathe/provable";

      # The programs that run in the kernel are compiled for its virtual machine, by a clang
      # that is not wrapped for this machine's own target, against the kernel's and libbpf's
      # headers. build.rs reads both.
      bpf = {
        NIXMON_BPF_CLANG = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
        NIXMON_BPF_INCLUDE = "${pkgs.libbpf}/include:${pkgs.linuxHeaders}/include";
      };

      # provable's reader is two crates of provable's repository, taken by the commit
      # Cargo.lock names: the hash of that commit's source, for each.
      readerHashes = {
        "provable-records-0.0.0" = "sha256-+jUSBe5hYXzA/W3eeAsIoviTjGnYsEUFXpz1fG8N5HQ=";
        "provable-steps-0.0.0" = "sha256-+jUSBe5hYXzA/W3eeAsIoviTjGnYsEUFXpz1fG8N5HQ=";
      };

      # Everything the crate reads: its key.
      src = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./build.rs
          ./rustfmt.toml
          ./src
          ./bpf
          ./crates
        ];
      };

      nixmon = pkgs.rustPlatform.buildRustPackage {
        pname = "nixmon";
        version = (lib.importTOML ./Cargo.toml).package.version;
        inherit src;
        cargoLock.lockFile = ./Cargo.lock;
        cargoLock.outputHashes = readerHashes;
        env = bpf;
        # The daemon and what asks it: the window is a package of its own.
        cargoBuildFlags = [
          "--package"
          "nixmon"
        ];
        # The tests run as checks of their own.
        doCheck = false;
        meta.mainProgram = "nixmond";
      };

      # What the window opens as it starts, and is not linked with: the ways to a screen and
      # to the machine's graphics.
      opened = [
        pkgs.wayland
        pkgs.libxkbcommon
        pkgs.vulkan-loader
        pkgs.libglvnd
        pkgs.libx11
        pkgs.libxcursor
        pkgs.libxi
        pkgs.libxrandr
      ];

      # The window: `nixmon`.
      window = pkgs.rustPlatform.buildRustPackage {
        pname = "nixmon-window";
        version = (lib.importTOML ./crates/window/Cargo.toml).package.version;
        inherit src;
        cargoLock.lockFile = ./Cargo.lock;
        cargoLock.outputHashes = readerHashes;
        env = bpf;
        cargoBuildFlags = [
          "--package"
          "nixmon-window"
        ];
        nativeBuildInputs = [ pkgs.makeWrapper ];
        doCheck = false;
        postInstall = ''
          wrapProgram $out/bin/nixmon \
            --prefix LD_LIBRARY_PATH : /run/opengl-driver/lib:${lib.makeLibraryPath opened}
        '';
        meta.mainProgram = "nixmon";
      };

      # provable's one Rust for every project: cargo, rustc, clippy and rustfmt. The checks
      # run with it. The packages above do not: the machine tests evaluate them again inside
      # a check, where nothing can be fetched, and this comes from provable's source, which
      # is fetched.
      rust = provable'.lib.rust { inherit self pkgs; };

      # What the checks run with. provable's command is not in it, so a new provable does
      # not make every check run again unless it brings another Rust.
      toolchain = pkgs.mkShell {
        packages = [
          rust
          pkgs.cargo-nextest
        ];
        env = bpf;
      };

      # The daemon under its own unit in a machine of its own, where the test is root: a
      # real run of provable is observed there. One test for each kernel.
      observed =
        kernel:
        pkgs.testers.runNixOSTest (
          import ./nix/observed.nix {
            inherit kernel;
            module = self.nixosModules.default;
            provable = provable'.packages.${system}.provable;
          }
        );
      machines = {
        # The newest kernel, and the one a machine has when it asks for none.
        observed-latest = observed pkgs.linuxPackages_latest;
        observed-default = observed pkgs.linuxPackages;
      };

      # A check that builds a machine and runs the test in it. It is confined as any check
      # is: the command only asks the Nix daemon, which starts the machine, with the
      # processor's help where the host has it. The flake's inputs are in the store by then,
      # since provable has just evaluated this flake to find the check.
      machine =
        name:
        provable'.lib.check {
          inputs = builtins.path {
            path = self;
            name = "nixmon-source";
          };
          command = [
            "${pkgs.nix}/bin/nix"
            "--extra-experimental-features"
            "nix-command flakes"
            "build"
            "--no-link"
            "--print-build-logs"
            "path:.#checks.${system}.${name}"
          ];
          timeout = 3600;
        };
    in
    {
      packages.${system} = {
        default = nixmon;
        inherit nixmon window;
      };

      nixosModules.default = import ./nix/module.nix { inherit self; };

      devShells.${system} = {
        checks = toolchain;
        default = pkgs.mkShell {
          inputsFrom = [ toolchain ];
          packages = [ provable'.packages.${system}.provable ];
          env = bpf;
        };
      };

      checks.${system} = machines;

      provable.checks.${system} =
        provable'.lib.cargo {
          inherit pkgs src;
          shell = toolchain;
          outputHashes = readerHashes;
        }
        // lib.mapAttrs (name: _: machine name) machines;

      provable.homes = [ "CARGO_HOME" ];

      # The project's name, which the channel's record carries: a follower that names it takes
      # no other project's record in its place.
      provable.project = "nixmon";

      provable.targets.main.systems = [ system ];

      # The gate admits each commit that lands on main, with nobody asking.
      provable.targets.main.on.branch = "main";

      # The channel of admitted commits is pushed to where the repository is published. It
      # gives the admitted commit's own outputs (the package, the module), and each of its
      # commits is signed by the gating machine's own two keys, `this-machine` in its routes,
      # which it signs with for every project: whoever follows it names them and takes
      # nothing another key signed. The target offers nothing yet (no `channel`), and the
      # gate publishes no channel for a target that offers nothing: until it does, this
      # says only how one will be signed and where it will go.
      provable.targets.main.channelRemote = "origin";
      provable.targets.main.channelSource = { };
      provable.targets.main.channelAuthority = "this-machine";
      provable.targets.main.channelCosigner = "this-machine-pq";
      provable.targets.main.channelKeys = [
        (lib.removeSuffix "\n" (builtins.readFile ./keys/machine.pub))
        (lib.removeSuffix "\n" (builtins.readFile ./keys/machine_mldsa65.pub))
        # The one before it, until the machine signs with the new one.
        (lib.removeSuffix "\n" (builtins.readFile ./keys/machine_mldsa65_before.pub))
      ];
    };
}
