# A machine with the daemon under its own unit, and a user who may ask it. In it a real
# `provable check --observer` runs a small flake's one check (nix/fixture), and the test
# reads what provable recorded of the step and what nixmon wrote.
#
# What it shows, on the kernel it is given:
# - the kernel takes the programs from a daemon that is not root and holds CAP_BPF and
#   CAP_PERFMON alone;
# - provable's own proof of an observer passes: a long path is reported whole;
# - the step's record says what the step opened outside its own folders, with a file
#   looked for and not there among them, and nothing lost;
# - the watch ends when the run's lease closes, and nothing is followed after;
# - a second daemon does not start.
{
  kernel,
  module,
  provable,
}:
{
  name = "nixmon-observed-${kernel.kernel.version}";

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ module ];
      boot.kernelPackages = kernel;
      services.nixmon.enable = true;
      services.nixmon.bufferBytes = 16 * 1024 * 1024;
      users.users.asker = {
        isNormalUser = true;
        extraGroups = [ "nixmon" ];
      };
      users.users.stranger.isNormalUser = true;
      environment.systemPackages = [
        provable
        pkgs.bpftools
        pkgs.btrfs-progs
      ];
      environment.etc."nixmon_fixture".source = ./fixture;
      nix.settings.experimental-features = [
        "nix-command"
        "flakes"
      ];
      boot.supportedFilesystems = [ "btrfs" ];
      virtualisation.memorySize = 2048;
      virtualisation.cores = 2;
      virtualisation.writableStore = true;
    };

  testScript = builtins.readFile ./observed.py;
}
