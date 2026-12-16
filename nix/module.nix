# The daemon as a service of the machine: `services.nixmon.enable = true`.
#
# It runs as a user of its own, not root, with the two capabilities the kernel asks of a
# program that loads tracing programs and reads the machine's counters (CAP_BPF and
# CAP_PERFMON), and no other. Those two let it read anything the kernel holds; they do not
# let it write. It listens on a socket in its own folder under /run, which the members of
# its group may connect to: a run asks it to watch through `nixmon-observe`, as the user.
{ self }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.nixmon;
in
{
  options.services.nixmon = {
    enable = lib.mkEnableOption "nixmon, a tracing daemon that observes one process tree for whoever asks";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.nixmon;
      defaultText = lib.literalExpression "nixmon.packages.\${system}.nixmon";
      description = "The nixmon package: `nixmond` and `nixmon-observe`.";
    };
    group = lib.mkOption {
      type = lib.types.str;
      default = "nixmon";
      description = "The group whose members may ask the daemon to watch a process tree of their own.";
    };
    bufferBytes = lib.mkOption {
      type = lib.types.ints.positive;
      default = 64 * 1024 * 1024;
      description = ''
        The size of the buffer the kernel's records wait in, a power of two. It is held only
        while the daemon runs. Records that find it full are dropped, and said to be.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    users.groups.${cfg.group} = { };
    users.users.nixmon = {
      isSystemUser = true;
      group = cfg.group;
      description = "nixmon tracing daemon";
    };

    # `nixmon-observe` is what a run is given as its observer.
    environment.systemPackages = [ cfg.package ];

    systemd.services.nixmon = {
      description = "nixmon tracing daemon";
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        ExecStart = "${cfg.package}/bin/nixmond --socket /run/nixmon/observe.sock --buffer ${toString cfg.bufferBytes}";
        User = "nixmon";
        Group = cfg.group;
        RuntimeDirectory = "nixmon";
        RuntimeDirectoryMode = "0750";
        UMask = "0007";
        Restart = "on-failure";

        AmbientCapabilities = [
          "CAP_BPF"
          "CAP_PERFMON"
        ];
        CapabilityBoundingSet = [
          "CAP_BPF"
          "CAP_PERFMON"
        ];
        NoNewPrivileges = true;

        # It reads and writes nothing of the machine's but its own folder under /run.
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        PrivateNetwork = true;
        RestrictAddressFamilies = [ "AF_UNIX" ];
        ProtectKernelModules = true;
        ProtectKernelLogs = true;
        ProtectControlGroups = true;
        ProtectClock = true;
        ProtectHostname = true;
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [
          "@system-service"
          "bpf"
          "perf_event_open"
        ];
      };
    };
  };
}
