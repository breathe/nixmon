{
  description = "A flake with one check, which the machine test has provable run under nixmon";

  outputs =
    { self }:
    {
      provable.checks.x86_64-linux.step = {
        command = [ ./step.sh ];
        inputs = ./words;
      };
    };
}
