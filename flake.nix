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
        ];
      };

      nixmon = pkgs.rustPlatform.buildRustPackage {
        pname = "nixmon";
        version = (lib.importTOML ./Cargo.toml).package.version;
        inherit src;
        cargoLock.lockFile = ./Cargo.lock;
        env = bpf;
        # The tests run as checks of their own.
        doCheck = false;
        meta.mainProgram = "nixmond";
      };

      # What the checks run with. provable is not in it, so a new provable does not make
      # every check run again.
      toolchain = pkgs.mkShell {
        packages = [
          pkgs.cargo
          pkgs.rustc
          pkgs.rustfmt
          pkgs.clippy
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
        inherit nixmon;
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
        }
        // lib.mapAttrs (name: _: machine name) machines;

      provable.homes = [ "CARGO_HOME" ];

      # The project's name, which the channel's record carries: a follower that names it takes
      # no other project's record in its place.
      provable.project = "nixmon";

      # The keys that signed the channel before the machine's own did, until what they signed
      # is replaced: one for the channel's commits, and a post-quantum one that co-signs them.
      # Their public halves are in authorities.lock, from which the target's pins are read.
      provable.authorities = {
        nixmon-channel = {
          holder = "gate";
        };
        nixmon-channel-pq = {
          holder = "gate";
          algorithm = "mldsa65";
        };
      };

      provable.targets.main.checks.${system} = [
        "fmt"
        "clippy"
        "compile"
        "tests"
        "observed-latest"
        "observed-default"
      ];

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
        # The keys before those, until what they signed is replaced.
        (provable'.lib.pin ./authorities.lock "nixmon-channel")
        (provable'.lib.pin ./authorities.lock "nixmon-channel-pq")
      ];
    };
}
